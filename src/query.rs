//! Read VRChat's OSCQuery tree on loopback. This client never advertises a service.
use crate::model::{
    Kind, MANIFEST_PREFIX, MAX_MANIFEST_PARTS, MAX_POSE_PARTS, POSE_PREFIX, PREFIX, Params,
    avatar_id, metadata, param,
};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering::Relaxed},
        mpsc::{Receiver, SyncSender, sync_channel},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

const SEARCH: Duration = Duration::from_secs(5);
const LOADING: Duration = Duration::from_secs(2);
const IDLE_CHECK: Duration = Duration::from_secs(15);
const RESYNC: Duration = Duration::from_secs(60);
// Every fragment appears twice in the tree, as a key and in its full path.
const MAX_TREE: u64 = 16 * 1024 * 1024;
const TREE_TIMEOUT: Duration = Duration::from_secs(5);
const HOST_TIMEOUT: Duration = Duration::from_millis(900);

#[derive(Debug, Default, PartialEq)]
pub struct Access {
    /// Optional /avatar/name. Keep it separate from writable parameters.
    pub avatar_name: Option<Box<str>>,
    /// Metadata belongs to one complete OSCQuery snapshot. Never treat these as controls.
    pub manifest: BTreeSet<String>,
    pub products: BTreeSet<String>,
    pub calibration: BTreeSet<String>,
    pub dolly_import: bool,
    pub writable: BTreeSet<String>,
    pub unknown: BTreeSet<String>,
    pub extra: BTreeMap<String, Kind>,
    pub change_avatar: bool,
    pub eye_height_writable: bool,
    pub telemetry: Params,
}

impl Access {
    /// The first value VRChat reported at a path, such as a camera setting.
    pub(crate) fn signal(&self, path: &str) -> Option<&Value> {
        self.telemetry.get(path)?.get(0)
    }

    pub(crate) fn signal_bool(&self, path: &str) -> Option<bool> {
        self.signal(path)?.as_bool()
    }

    pub(crate) fn is_telemetry(&self, path: &str) -> bool {
        self.extra.contains_key(path)
            || matches!(
                path,
                "/tracking/vrsystem/head/pose"
                    | "/tracking/vrsystem/leftwrist/pose"
                    | "/tracking/vrsystem/rightwrist/pose"
                    | "/usercamera/Pose"
                    | "/avatar/eyeheight"
                    | "/avatar/eyeheightmin"
                    | "/avatar/eyeheightmax"
                    | "/avatar/avatarfullfacetracking"
                    | "/avatar/eyeheightscalingallowed"
            )
    }
}

#[derive(Debug)]
pub enum Update {
    Connected {
        port: u16,
        avatar: Option<String>,
        params: Params,
        access: Box<Access>,
    },
    /// The game answers, but its avatar has not finished loading.
    Loading,
    Disconnected,
    Warning(String),
}

#[derive(Debug)]
enum Failure {
    Loading,
    Other(String),
}
impl From<String> for Failure {
    fn from(message: String) -> Self {
        Self::Other(message)
    }
}
impl From<&str> for Failure {
    fn from(message: &str) -> Self {
        Self::Other(message.into())
    }
}

#[derive(Default)]
struct Control {
    stop: AtomicBool,
    revision: AtomicU64,
    received: AtomicBool,
    requests: AtomicU64,
    trees: AtomicU64,
}

pub struct Query {
    control: Arc<Control>,
    updates: Receiver<(u64, Update)>,
    worker: Option<JoinHandle<()>>,
}

impl Query {
    pub fn start(
        osc_port: u16,
        locate: impl Fn() -> Option<u16> + Send + 'static,
    ) -> Result<Self, String> {
        if osc_port == 0 {
            return Err("Missing OSC listener port".into());
        }
        let (tx, updates) = sync_channel(4);
        let control = Arc::new(Control::default());
        let shared = control.clone();
        let worker = thread::Builder::new()
            .name("oscquery-client".into())
            .spawn(move || discover(osc_port, &shared, tx, locate))
            .map_err(|e| e.to_string())?;
        Ok(Self {
            control,
            updates,
            worker: Some(worker),
        })
    }

    pub fn received_osc(&self) {
        self.control.received.store(true, Relaxed);
    }

    pub fn counts(&self) -> (u64, u64) {
        (
            self.control.requests.load(Relaxed),
            self.control.trees.load(Relaxed),
        )
    }

    /// An avatar change invalidates any in-flight snapshot of the old avatar.
    pub fn refresh(&self) {
        self.control.revision.fetch_add(1, Relaxed);
        if let Some(worker) = &self.worker {
            worker.thread().unpark();
        }
    }

    pub fn poll(&self) -> Option<Update> {
        let revision = self.control.revision.load(Relaxed);
        self.updates
            .try_iter()
            .find(|(r, _)| *r == revision)
            .map(|(_, u)| u)
    }
}

impl Drop for Query {
    fn drop(&mut self) {
        self.control.stop.store(true, Relaxed);
        if let Some(worker) = self.worker.take() {
            worker.thread().unpark();
            let _ = worker.join();
        }
    }
}

fn discover(
    osc_port: u16,
    control: &Control,
    updates: SyncSender<(u64, Update)>,
    locate: impl Fn() -> Option<u16>,
) {
    let client = http_client();
    let mut revision = 0;
    let mut next = Instant::now();
    let mut connected = false;
    let mut loading = false;
    let mut full_at = next;
    let mut previous = None;
    let mut failures = 0usize;
    while !control.stop.load(Relaxed) {
        let latest = control.revision.load(Relaxed);
        if latest != revision {
            revision = latest;
            next = Instant::now();
            full_at = next;
        }
        let remaining = next.saturating_duration_since(Instant::now());
        if !remaining.is_zero() {
            thread::park_timeout(remaining);
            continue;
        }
        // Incoming OSC already proves liveness. No HTTP or process
        // enumeration is needed until the periodic safety resync.
        let traffic = control.received.swap(false, Relaxed);
        let full = !connected || failures > 0 || Instant::now() >= full_at;
        if !full && traffic {
            next = (Instant::now() + IDLE_CHECK).min(full_at);
            continue;
        }
        // The local port can change owners when the game restarts.
        let Some(port) = locate() else {
            if connected || loading {
                let _ = updates.try_send((revision, Update::Disconnected));
                connected = false;
                loading = false;
            }
            failures = 0;
            next = Instant::now() + SEARCH;
            continue;
        };
        let known = if full { None } else { previous };
        let result = snapshot(&client, port, osc_port, known, control);
        match result {
            Ok(Some(update)) => {
                if let Update::Connected { port: osc, .. } = &update {
                    previous = Some((port, *osc));
                }
                full_at = Instant::now() + RESYNC;
                next = Instant::now() + IDLE_CHECK;
                connected = true;
                loading = false;
                failures = 0;
                let _ = updates.try_send((revision, update));
            }
            Ok(None) => next = (Instant::now() + IDLE_CHECK).min(full_at),
            Err(Failure::Loading) => {
                if connected && failures > 0 {
                    let _ = updates.try_send((revision, Update::Disconnected));
                    connected = false;
                }
                failures = failures.saturating_add(1);
                loading = true;
                next = Instant::now() + LOADING;
                let _ = updates.try_send((revision, Update::Loading));
            }
            Err(Failure::Other(message)) => {
                failures = failures.saturating_add(1);
                if failures == 1 {
                    next = Instant::now() + Duration::from_millis(600);
                    let _ = updates.try_send((revision, Update::Warning(message)));
                } else {
                    next = Instant::now() + SEARCH;
                    if connected || loading {
                        let _ = updates.try_send((revision, Update::Disconnected));
                        connected = false;
                        loading = false;
                    }
                }
            }
        }
    }
}

fn http_client() -> ureq::Agent {
    ureq::Agent::config_builder()
        .proxy(None)
        .max_redirects(0)
        .timeout_global(Some(HOST_TIMEOUT))
        .build()
        .into()
}

fn get(
    client: &ureq::Agent,
    port: u16,
    path: &str,
    limit: u64,
    timeout: Duration,
) -> Result<Value, String> {
    let mut response = client
        .get(format!("http://127.0.0.1:{port}{path}"))
        .config()
        .timeout_global(Some(timeout))
        .build()
        .call()
        .map_err(|e| e.to_string())?;
    if !response.status().is_success() {
        return Err(format!("OSCQuery HTTP {}", response.status()));
    }
    let body = response
        .body_mut()
        .with_config()
        .limit(limit)
        .read_to_vec()
        .map_err(|e| e.to_string())?;
    serde_json::from_slice(&body).map_err(|e| e.to_string())
}

fn snapshot(
    client: &ureq::Agent,
    port: u16,
    local_osc: u16,
    known: Option<(u16, u16)>,
    control: &Control,
) -> Result<Option<Update>, Failure> {
    control.requests.fetch_add(1, Relaxed);
    let host = get(client, port, "/?HOST_INFO", 64 * 1024, HOST_TIMEOUT)?;
    if !host["NAME"]
        .as_str()
        .is_some_and(|s| s.starts_with("VRChat-Client-"))
    {
        return Err("Unexpected VRChat OSCQuery service".into());
    }
    let osc = osc_target(&host, local_osc)?;
    if known == Some((port, osc)) {
        return Ok(None);
    }
    control.requests.fetch_add(1, Relaxed);
    control.trees.fetch_add(1, Relaxed);
    let root = get(client, port, "/", MAX_TREE, TREE_TIMEOUT)?;
    let avatar_node = &root["CONTENTS"]["avatar"]["CONTENTS"];
    if !avatar_node.is_object() {
        return Err(Failure::Loading);
    }
    let avatar = avatar_node["change"]["VALUE"][0]
        .as_str()
        .filter(|id| avatar_id(id))
        .map(str::to_owned);
    let mut params = Params::new();
    let mut access = Access::default();
    read_params(&avatar_node["parameters"], &mut params, &mut access);
    read_extras(&root, &mut access);
    Ok(Some(Update::Connected {
        port: osc,
        avatar,
        params,
        access: Box::new(access),
    }))
}

// Restrict discovery outside avatar parameters to the game's own control
// namespaces. Never forward an arbitrary path, filesystem argument or blob.
fn read_extras(root: &Value, access: &mut Access) {
    let tree = &root["CONTENTS"];
    let name = &tree["avatar"]["CONTENTS"]["name"];
    if name["FULL_PATH"] == "/avatar/name"
        && name["TYPE"] == "s"
        && matches!(name["ACCESS"].as_u64(), Some(1 | 3))
    {
        access.avatar_name = name["VALUE"][0]
            .as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty() && s.len() <= 512 && !s.contains(char::is_control))
            .map(Box::from);
    }
    let change = &tree["avatar"]["CONTENTS"]["change"];
    let height = &tree["avatar"]["CONTENTS"]["eyeheight"];
    access.eye_height_writable =
        height["FULL_PATH"] == "/avatar/eyeheight" && height["TYPE"] == "f" && writable(height);
    let import = &tree["dolly"]["CONTENTS"]["Import"];
    access.dolly_import =
        import["FULL_PATH"] == "/dolly/Import" && import["TYPE"] == "s" && writable(import);
    access.change_avatar = change["TYPE"] == "s" && writable(change);
    for group in ["input", "usercamera", "dolly", "avatar", "tracking"] {
        let Some(nodes) = tree[group]["CONTENTS"].as_object() else {
            continue;
        };
        for (name, node) in nodes {
            if group == "tracking" && name == "vrsystem" {
                for part in ["head", "leftwrist", "rightwrist"] {
                    let pose = &node["CONTENTS"][part]["CONTENTS"]["pose"];
                    read_signal(pose, access);
                }
            }
            let path = format!("/{group}/{name}");
            if node["FULL_PATH"] != path
                || name.len() > 40
                || !name.bytes().all(|b| b.is_ascii_alphanumeric())
            {
                continue;
            }
            let permitted = match group {
                "input" => name
                    .strip_prefix("ShowDebugInfo")
                    .is_some_and(|n| n.len() == 1 && n.as_bytes()[0].is_ascii_digit()),
                "usercamera" => name != "Pose",
                "dolly" => matches!(name.as_str(), "Play" | "PlayDelayed"),
                _ => false,
            };
            if permitted && access.extra.len() < 64 && writable(node) {
                let kind = match node["TYPE"].as_str() {
                    Some("T" | "F") if node["ACCESS"] == 2 => Kind::Hold,
                    Some("T" | "F") => Kind::Toggle,
                    Some("i") => Kind::Int,
                    Some("f") => Kind::Float,
                    _ => continue,
                };
                access.extra.insert(path, kind);
            }
            read_signal(node, access);
        }
    }
}

/// OSCQuery access: 1 is read, 2 is write, 3 is both.
fn writable(node: &Value) -> bool {
    matches!(node["ACCESS"].as_u64(), Some(2 | 3))
}

fn read_signal(node: &Value, access: &mut Access) {
    if let Some(path) = node["FULL_PATH"].as_str()
        && access.is_telemetry(path)
        && matches!(node["ACCESS"].as_u64(), Some(1 | 3))
        && let Some(values) = node["VALUE"].as_array()
        && (1..=6).contains(&values.len())
        && values.iter().all(|v| v.is_number() || v.is_boolean())
    {
        access.telemetry.insert(path.into(), node["VALUE"].clone());
    }
}

fn osc_target(host: &Value, local_osc: u16) -> Result<u16, String> {
    let osc = host["OSC_PORT"]
        .as_u64()
        .and_then(|n| u16::try_from(n).ok())
        .filter(|&p| p >= 1024 && p != local_osc)
        .ok_or("Invalid VRChat OSC port")?;
    if host["OSC_IP"]
        .as_str()
        .is_some_and(|ip| !matches!(ip, "127.0.0.1" | "localhost" | "0.0.0.0" | ""))
    {
        return Err("VRChat OSC must be local".into());
    }
    if host["OSC_TRANSPORT"]
        .as_str()
        .is_some_and(|s| !s.eq_ignore_ascii_case("UDP"))
    {
        return Err("VRChat OSC transport must be UDP".into());
    }
    Ok(osc)
}

fn read_params(node: &Value, params: &mut Params, access: &mut Access) {
    if let Some(children) = node["CONTENTS"].as_object() {
        for child in children.values() {
            read_params(child, params, access);
        }
    }
    let Some(name) = node["FULL_PATH"]
        .as_str()
        .and_then(|s| s.strip_prefix(PREFIX))
    else {
        return;
    };
    if metadata(name) {
        let (parts, max) = if name.starts_with(MANIFEST_PREFIX) {
            (&mut access.manifest, MAX_MANIFEST_PARTS)
        } else if name.starts_with(POSE_PREFIX) {
            (&mut access.calibration, MAX_POSE_PARTS)
        } else {
            (&mut access.products, MAX_MANIFEST_PARTS)
        };
        // Retain one excess fragment to distinguish overflow from a complete set.
        if parts.len() <= max {
            parts.insert(if name.len() <= 240 {
                name.into()
            } else {
                String::new()
            });
        }
        return;
    }
    if params.len() >= 2048 || !param(name) {
        return;
    }
    // VRChat can encode a false bool with TYPE "T". VALUE is authoritative.
    // For a write-only parameter, preserve its declared type for the control picker.
    let raw = &node["VALUE"][0];
    let (value, known) = match node["TYPE"].as_str() {
        Some("T" | "F") => (json!(raw.as_bool().unwrap_or(false)), raw.is_boolean()),
        Some("i") => (json!(raw.as_i64().unwrap_or_default()), raw.is_i64()),
        Some("f") => (json!(raw.as_f64().unwrap_or_default()), raw.is_number()),
        _ => return,
    };
    if !known || node["ACCESS"] == 2 {
        access.unknown.insert(name.to_owned());
    }
    if writable(node) {
        access.writable.insert(name.to_owned());
    }
    params.insert(name.to_owned(), value);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wire::LOCAL;
    use tiny_http::{Response, Server};

    #[test]
    fn avatar_manifest_is_metadata_even_when_the_parameter_list_is_full() {
        let mut access = Access::default();
        let mut params: Params = (0..2048).map(|i| (i.to_string(), json!(false))).collect();
        let product = "VRCQ_P1_0123abcd_0000_0001_H4sI";
        let part = "VRCQ_M1_0000_0001_H4sI";
        read_params(
            &json!({"FULL_PATH":format!("{PREFIX}{part}"),"ACCESS":3,"TYPE":"F","VALUE":[false]}),
            &mut params,
            &mut access,
        );
        assert_eq!(access.manifest, [part.to_owned()].into());
        assert!(access.writable.is_empty());
        assert!(!param(part));
        read_params(
            &json!({"FULL_PATH":format!("{PREFIX}{product}"),"ACCESS":3,"TYPE":"F","VALUE":[false]}),
            &mut params,
            &mut access,
        );
        assert_eq!(access.products, [product.to_owned()].into());
        assert_eq!(access.manifest.len(), 1);
        assert!(!params.contains_key(product) && !param(product));
        assert!(!params.contains_key(part));
        let calibration = "VRCQ_C1_0000_0001_H4sI";
        read_params(
            &json!({"FULL_PATH":format!("{PREFIX}{calibration}"),"ACCESS":3,"TYPE":"F","VALUE":[false]}),
            &mut params,
            &mut access,
        );
        assert_eq!(access.calibration, [calibration.to_owned()].into());
        assert!(access.writable.is_empty());
        assert!(!params.contains_key(calibration) && !param(calibration));
    }

    #[test]
    fn avatar_name_is_bounded_read_only_metadata() {
        for (name, access, expected) in [
            ("  試着用 👋  ", 1, Some("試着用 👋")),
            ("test", 2, None),
            ("a\nb", 1, None),
            ("", 3, None),
        ] {
            let node =
                json!({"FULL_PATH":"/avatar/name","ACCESS":access,"TYPE":"s","VALUE":[name]});
            let mut info = Access::default();
            read_extras(
                &json!({"CONTENTS":{"avatar":{"CONTENTS":{"name":node}}}}),
                &mut info,
            );
            assert_eq!(info.avatar_name.as_deref(), expected);
            assert!(info.telemetry.is_empty() && info.extra.is_empty());
        }
    }

    #[test]
    #[ignore = "needs loopback TCP sockets"]
    fn read_a_tree_filled_to_the_parameter_limit() {
        let mock = Server::http((LOCAL, 0)).unwrap();
        let port = mock.server_addr().to_ip().unwrap().port();
        let names: Vec<_> = (0..MAX_MANIFEST_PARTS)
            .map(|i| {
                format!(
                    "{MANIFEST_PREFIX}{i:04}_{MAX_MANIFEST_PARTS:04}_{}",
                    "a".repeat(208)
                )
            })
            .collect();
        let nodes: serde_json::Map<_, _> = names
            .iter()
            .map(|n| {
                let node = json!({"FULL_PATH":format!("{PREFIX}{n}"),"ACCESS":3,"TYPE":"T",
                    "DESCRIPTION":"", "VALUE":[false]});
                (n.clone(), node)
            })
            .collect();
        let responder = thread::spawn(move || {
            for body in [
                json!({"NAME":"VRChat-Client-123","OSC_PORT":19000}),
                json!({"CONTENTS":{"avatar":{"CONTENTS":{"parameters":{"CONTENTS":nodes}}}}}),
            ] {
                let request = mock.recv_timeout(Duration::from_secs(3)).unwrap().unwrap();
                // A busy game may take longer than the short service check.
                if request.url() == "/" {
                    thread::sleep(Duration::from_millis(1200));
                }
                request
                    .respond(Response::from_string(body.to_string()))
                    .unwrap();
            }
        });
        let update = snapshot(&http_client(), port, 19001, None, &Control::default());
        let Ok(Some(Update::Connected { access, params, .. })) = update else {
            panic!("the full tree was not read");
        };
        assert!(params.is_empty());
        assert_eq!(access.manifest, names.into_iter().collect());
        responder.join().unwrap();
    }

    #[test]
    fn only_discover_game_controls_and_numeric_telemetry() {
        let mut access = Access::default();
        read_extras(
            &json!({"CONTENTS":{
                "avatar":{"CONTENTS":{"change":{"TYPE":"s","ACCESS":3},
                    "eyeheight":{"FULL_PATH":"/avatar/eyeheight","TYPE":"f","ACCESS":3,"VALUE":[1.6]}}},
                "usercamera":{"CONTENTS":{
                    "Pose":{"FULL_PATH":"/usercamera/Pose","ACCESS":1,"TYPE":"ffffff","VALUE":[0,1,2,3,4,5]},
                    "Zoom":{"FULL_PATH":"/usercamera/Zoom","ACCESS":3,"TYPE":"f","VALUE":[55.0]},
                    "Capture":{"FULL_PATH":"/usercamera/Capture","ACCESS":2,"TYPE":"T","VALUE":[false]},
                    "Name":{"FULL_PATH":"/usercamera/Name","ACCESS":3,"TYPE":"s","VALUE":["private"]},
                    "Lock":{"FULL_PATH":"/chatbox/input","ACCESS":3,"TYPE":"T"}
                }},
                "input":{"CONTENTS":{"ShowDebugInfo2":{"FULL_PATH":"/input/ShowDebugInfo2","ACCESS":2,"TYPE":"T"}}},
                "dolly":{"CONTENTS":{"Export":{"FULL_PATH":"/dolly/Export","ACCESS":2,"TYPE":"s"},
                    "Import":{"FULL_PATH":"/dolly/Import","ACCESS":2,"TYPE":"s"}}}
            }}),
            &mut access,
        );
        assert!(access.change_avatar);
        assert!(access.eye_height_writable);
        assert!(access.dolly_import);
        assert_eq!(access.extra.len(), 3);
        assert_eq!(access.extra["/usercamera/Zoom"], Kind::Float);
        assert_eq!(access.extra["/usercamera/Capture"], Kind::Hold);
        assert_eq!(access.telemetry.len(), 3);
        assert_eq!(access.telemetry["/usercamera/Pose"][3], 3);
    }

    #[test]
    fn nested_params_keep_slashes_boolean_values_and_declared_types() {
        let mut params = Params::new();
        let mut access = Access::default();
        read_params(
            &json!({"CONTENTS":{
                "Coat":{"FULL_PATH":"/avatar/parameters/Coat","TYPE":"T","VALUE":[false],
                    "CONTENTS":{"Size":{"FULL_PATH":"/avatar/parameters/Coat/Size","TYPE":"f","VALUE":[1]}}},
                "Count":{"FULL_PATH":"/avatar/parameters/Count","TYPE":"i","VALUE":[42]},
                "Hidden":{"FULL_PATH":"/avatar/parameters/Hidden","TYPE":"f","ACCESS":2},
                "Chat":{"FULL_PATH":"/chatbox/input","TYPE":"s","VALUE":["foo"]},
                "Wildcard":{"FULL_PATH":"/avatar/parameters/*","TYPE":"T","VALUE":[true]}
            }}),
            &mut params,
            &mut access,
        );
        assert_eq!(access.unknown, BTreeSet::from(["Hidden".into()]));
        assert_eq!(access.writable, access.unknown);
        assert_eq!(params.len(), 4);
        assert_eq!(params["Coat"], false);
        assert_eq!(params["Count"], 42);
        assert_eq!(params["Coat/Size"].as_f64(), Some(1.0));
        assert!(params["Coat/Size"].is_f64() && params["Hidden"].is_f64());
    }

    #[test]
    fn accepts_only_a_different_local_udp_port() {
        let host = json!({"OSC_PORT":19000,"OSC_IP":"127.0.0.1","OSC_TRANSPORT":"UDP"});
        assert_eq!(osc_target(&host, 19001), Ok(19000));
        assert!(osc_target(&host, 19000).is_err());
        for wrong in [
            json!({"OSC_PORT":0}),
            json!({"OSC_PORT":65536}),
            json!({}),
            json!({"OSC_PORT":19000,"OSC_IP":"192.0.2.1"}),
            json!({"OSC_PORT":19000,"OSC_TRANSPORT":"TCP"}),
        ] {
            assert!(osc_target(&wrong, 19001).is_err());
        }
    }

    #[test]
    #[ignore = "needs loopback TCP sockets"]
    fn quiet_check_only_reads_host_info_and_refreshes_when_the_port_changes() {
        let mock = Server::http((LOCAL, 0)).unwrap();
        let port = mock.server_addr().to_ip().unwrap().port();
        let responder = thread::spawn(move || {
            for (path, body) in [
                (
                    "/?HOST_INFO",
                    json!({"NAME":"VRChat-Client-123","OSC_PORT":19000}),
                ),
                (
                    "/?HOST_INFO",
                    json!({"NAME":"VRChat-Client-123","OSC_PORT":19002}),
                ),
                ("/", json!({"CONTENTS":{"avatar":{"CONTENTS":{}}}})),
            ] {
                let request = mock.recv_timeout(Duration::from_secs(3)).unwrap().unwrap();
                assert_eq!(request.url(), path);
                request
                    .respond(Response::from_string(body.to_string()))
                    .unwrap();
            }
        });
        let control = Control::default();
        let client = http_client();
        let check = || snapshot(&client, port, 19001, Some((port, 19000)), &control).unwrap();
        assert!(check().is_none());
        assert_eq!(control.trees.load(Relaxed), 0);
        assert!(matches!(
            check(),
            Some(Update::Connected { port: 19002, .. })
        ));
        assert_eq!(control.trees.load(Relaxed), 1);
        assert_eq!(control.requests.load(Relaxed), 3);
        responder.join().unwrap();
    }

    #[test]
    #[ignore = "needs loopback TCP sockets"]
    fn late_start_validates_and_rechecks_local_service_without_listeners() {
        let mock = Server::http((LOCAL, 0)).unwrap();
        let port = mock.server_addr().to_ip().unwrap().port();
        let running = Arc::new(AtomicBool::new(true));
        let game = running.clone();
        let query = Query::start(19001, move || game.load(Relaxed).then_some(port)).unwrap();
        let wait = Duration::from_secs(5);
        let reply = |path: &str, body: Value| {
            let request = mock.recv_timeout(wait).unwrap().unwrap();
            assert_eq!(request.url(), path);
            request
                .respond(Response::from_string(body.to_string()))
                .unwrap();
        };
        let update = || query.updates.recv_timeout(wait).unwrap().1;
        reply("/?HOST_INFO", json!({"NAME":"Other","OSC_PORT":19000}));
        assert!(matches!(update(), Update::Warning(_)));
        let host = json!({"NAME":"VRChat-Client-123","OSC_PORT":19000});
        reply("/?HOST_INFO", host.clone());
        reply("/", json!({"CONTENTS":{"input":{"CONTENTS":{}}}}));
        assert!(matches!(update(), Update::Loading));
        reply("/?HOST_INFO", host);
        reply(
            "/",
            json!({"CONTENTS":{"avatar":{"CONTENTS":{"parameters":{"CONTENTS":{
                "Basic/Hold":{"FULL_PATH":"/avatar/parameters/Basic/Hold","TYPE":"T","VALUE":[false]}
            }}}}}}),
        );
        assert!(
            matches!(update(), Update::Connected { params, .. } if params["Basic/Hold"] == false)
        );
        running.store(false, Relaxed);
        query.refresh();
        assert!(matches!(update(), Update::Disconnected));
    }

    #[test]
    #[ignore = "needs loopback TCP sockets"]
    fn local_discovery_refresh_and_disconnect() {
        let mock = Server::http((LOCAL, 0)).unwrap();
        let port = mock.server_addr().to_ip().unwrap().port();
        let query = Query::start(19001, move || Some(port)).unwrap();
        let id = "avtr_00000000-0000-4000-8000-000000000003";
        let wait = Duration::from_secs(5);
        for index in [1, 2] {
            if index == 2 {
                query.refresh();
            }
            let host_request = mock
                .recv_timeout(wait)
                .unwrap()
                .expect("missing HOST_INFO query");
            assert_eq!(host_request.url(), "/?HOST_INFO");
            host_request
                .respond(Response::from_string(
                    r#"{"NAME":"VRChat-Client-Test","OSC_PORT":19000}"#,
                ))
                .unwrap();
            let root_request = mock
                .recv_timeout(wait)
                .unwrap()
                .expect("missing tree query");
            assert_eq!(root_request.url(), "/");
            let tree = json!({"CONTENTS":{"avatar":{"CONTENTS":{
                "change":{"VALUE":[id]}, "parameters":{"CONTENTS":{"Test":{
                    "FULL_PATH":"/avatar/parameters/Test","TYPE":"i","VALUE":[index]
                }}}
            }}}});
            root_request
                .respond(Response::from_string(tree.to_string()))
                .unwrap();
            let (_, update) = query.updates.recv_timeout(wait).unwrap();
            let Update::Connected {
                port,
                avatar,
                params,
                ..
            } = update
            else {
                panic!("{update:?}")
            };
            assert_eq!(port, 19000);
            assert_eq!(avatar.as_deref(), Some(id));
            assert_eq!(params["Test"], index);
        }
        drop(mock);
        query.refresh();
        assert!(matches!(
            query.updates.recv_timeout(wait).unwrap().1,
            Update::Warning(_)
        ));
        assert!(matches!(
            query.updates.recv_timeout(wait).unwrap().1,
            Update::Disconnected
        ));
        let start = Instant::now();
        drop(query);
        assert!(start.elapsed() < Duration::from_secs(2));
    }
}
