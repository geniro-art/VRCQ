use crate::{
    lean::{self, Step},
    model::*,
    query::Access,
    wire::{self, AXES, BUTTONS, as_json},
};
use rosc::{OscMessage, OscType as Arg};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, HashSet, VecDeque},
    net::UdpSocket,
    path::PathBuf,
    time::{Duration, Instant},
};

mod camera;
mod command;
mod flight;
mod input;
pub(crate) mod links;
mod menu;
mod remote;
mod snapshot;
mod studio;

/// A press is armed only after an up sample in the same foreground window.
#[derive(Default)]
struct Keys {
    previous: BTreeMap<u16, bool>,
}

#[derive(Default)]
struct ActionState {
    modified: bool,
    pulse_end: Option<Instant>,
}

struct PanelPress {
    until: Instant,
    released: bool,
}

pub struct Engine {
    flight: Option<flight::Flight>,
    viewer: menu::Viewer,
    studio: studio::Studio,
    root: PathBuf,
    config: Config,
    socket: Option<UdpSocket>,
    rx_buffer: Vec<u8>,
    receive: u16,
    target: u16,
    source: u16,
    mirrors: Vec<u16>,
    avatar: String,
    avatar_epoch: u64,
    avatar_since: Instant,
    query_avatar_known: bool,
    // Only incoming OSC and OSCQuery can establish compatibility. The panel
    // also displays local echoes for controls with no return channel.
    observed: Params,
    access: Access,
    tree_revision: u64,
    params: Params,
    preset_dir: PathBuf,
    catalog: Catalog,
    unity: Vec<Manifest>,
    active: Vec<Active>,
    conflicts: Vec<String>,
    generation: u64,
    keys: Keys,
    lean: Step,
    actions: BTreeMap<String, ActionState>,
    held: BTreeMap<String, Arg>,
    panel_presses: BTreeMap<String, PanelPress>,
    timed: BTreeMap<String, Instant>,
    physical: Vec<String>,
    ui_last: Instant,
    rescanned: Instant,
    last_rx: Option<Instant>,
    chat_last: Option<Instant>,
    online: bool,
    camera_open: bool,
    requested_camera_mode: Option<(i32, Instant)>,
    stream_initialized: bool,
    pub refresh: bool,
    rx: u64,
    tx: u64,
    log: VecDeque<Value>,
    pub discovery_error: String,
    bundle_error: String,
    pub startup: bool,
    pub unity_startup: bool,
    pub simulation: bool,
    paused: bool,
    longrun_enabled: bool,
}
impl Engine {
    pub fn new(root: PathBuf, simulation: bool) -> Res<Self> {
        let config = Config::load(&root)?;
        let preset_dir = if simulation {
            root.join("Manifests")
        } else {
            std::env::current_exe()
                .map_err(|e| e.to_string())?
                .with_file_name("Manifests")
        };
        let receive = 0;
        let socket = None;
        let mut engine = Engine {
            flight: None,
            viewer: menu::Viewer::default(),
            studio: studio::Studio::default(),
            root,
            config,
            socket,
            rx_buffer: Vec::new(),
            receive,
            target: 9000,
            source: 0,
            mirrors: Vec::new(),
            avatar: String::new(),
            avatar_epoch: 0,
            avatar_since: Instant::now(),
            query_avatar_known: false,
            observed: Params::new(),
            access: Access::default(),
            tree_revision: 0,
            params: Params::new(),
            preset_dir,
            catalog: Catalog::default(),
            unity: vec![],
            active: vec![],
            conflicts: vec![],
            generation: 0,
            keys: Keys::default(),
            lean: Step::default(),
            actions: BTreeMap::new(),
            held: BTreeMap::new(),
            panel_presses: BTreeMap::new(),
            timed: BTreeMap::new(),
            physical: vec![],
            ui_last: Instant::now(),
            rescanned: Instant::now(),
            last_rx: None,
            chat_last: None,
            online: false,
            camera_open: false,
            requested_camera_mode: None,
            stream_initialized: false,
            refresh: false,
            rx: 0,
            tx: 0,
            log: VecDeque::new(),
            discovery_error: String::new(),
            bundle_error: String::new(),
            startup: false,
            unity_startup: false,
            simulation,
            paused: false,
            longrun_enabled: true,
        };
        engine.sync();
        Ok(engine)
    }
    pub fn wants_osc(&self) -> bool {
        self.config.osc
    }
    pub fn launch_profiles(&self) -> &[LaunchProfile] {
        &self.config.launch_profiles
    }
    pub fn destinations(&self) -> &[u16] {
        if self.config.osc {
            &self.config.osc_targets
        } else {
            &[]
        }
    }
    pub fn source_profile(&self) -> u16 {
        self.source
    }
    pub fn focus_key(&self) -> Option<FocusKey> {
        FocusKey::parse(&self.config.focus_key).ok().flatten()
    }
    pub fn startup_headless(&self) -> bool {
        self.config.startup_headless
    }
    pub fn unity_startup_headless(&self) -> bool {
        self.config
            .unity_startup_headless
            .unwrap_or(self.config.startup_headless)
    }
    pub fn appearance(&self) -> Appearance {
        self.config.appearance.clone()
    }
    pub fn connect(&mut self) -> Res<()> {
        if self.socket.is_some() {
            return Ok(());
        }
        let id = self.config.osc_targets[0];
        self.attach(id, self.listen_for(id)?)
    }
    fn listen_for(&self, id: u16) -> Res<UdpSocket> {
        let port = LaunchProfile::ports(id).1;
        wire::listen(if self.simulation || self.config.port == port {
            0
        } else {
            port
        })
    }
    fn attach(&mut self, id: u16, s: UdpSocket) -> Res<()> {
        self.source = id;
        self.target = LaunchProfile::ports(id).0;
        self.receive = s.local_addr().map_err(|e| e.to_string())?.port();
        self.rx_buffer = vec![0; 65536];
        self.socket = Some(s);
        Ok(())
    }
    pub fn stop(&mut self) {
        self.disconnected();
        self.mirrors.clear();
        self.socket = None;
        self.rx_buffer = Vec::new();
        self.receive = 0;
        self.refresh = false;
        self.discovery_error.clear();
    }
    pub fn receive_port(&self) -> u16 {
        self.receive
    }
    pub fn automatic_port(&self) -> bool {
        self.source != 0 || self.config.port == 0
    }
    pub fn received_count(&self) -> u64 {
        self.rx
    }
    fn port(&self) -> u16 {
        if !self.automatic_port() {
            self.config.port
        } else {
            self.target
        }
    }
    fn record(&mut self, dir: &str, addr: &str, args: &[Arg]) {
        if self.log.len() == 60 {
            self.log.pop_back();
        }
        let values = if addr.starts_with("/chatbox/")
            || matches!(addr, "/avatar/change" | "/dolly/Import")
        {
            json!(["…"])
        } else {
            json!(args.iter().take(8).map(as_json).collect::<Vec<_>>())
        };
        self.log.push_front(json!([dir, addr, values]));
    }
    fn send(&mut self, addr: &str, args: Vec<Arg>) -> Res<()> {
        if self.paused {
            return Err("Paused".into());
        }
        let port = self.port();
        if port == self.receive {
            return Err("Send and receive ports must differ".into());
        }
        let socket = self.socket.as_ref().ok_or("OSC is off")?;
        wire::transmit(socket, port, addr, args.clone())?;
        self.tx += 1;
        // Avatar reloads identify the primary avatar explicitly. Never change
        // another profile's avatar just because the controls are linked.
        if addr != "/avatar/change" {
            for &other in &self.mirrors {
                if wire::transmit(socket, other, addr, args.clone()).is_ok() {
                    self.tx += 1;
                }
            }
        }
        self.record("TX", addr, &args);
        // VRChat can echo a mode selected over OSC even with the in-game
        // camera UI closed. Don't let that echo take over the user's keys.
        if !self.simulation
            && addr == "/usercamera/Mode"
            && let [Arg::Int(mode)] = args.as_slice()
            && *mode > 0
            && (!self.camera_open || self.requested_camera_mode.is_some())
        {
            self.requested_camera_mode = Some((*mode, Instant::now()));
        }
        if self.simulation && (self.access.extra.contains_key(addr) || addr == "/avatar/eyeheight")
        {
            self.access.telemetry.insert(
                addr.to_owned(),
                json!(args.iter().map(as_json).collect::<Vec<_>>()),
            );
            match (addr, args.as_slice()) {
                ("/usercamera/Mode", [Arg::Int(mode)]) => self.camera_mode(*mode),
                ("/usercamera/Close", [Arg::Bool(true)]) => self.camera_mode(0),
                _ => {}
            }
        }
        if let Some(p) = addr.strip_prefix(PREFIX) {
            // Echo for unsynced avatar parameters. An OSC value supersedes it.
            if let Some(a) = args.first() {
                self.params.insert(p.to_owned(), as_json(a));
            }
        }
        Ok(())
    }
    fn set_held(&mut self, addr: &str, value: Arg, release: Arg, down: bool) -> Res<()> {
        if down {
            self.send(addr, vec![value])?;
            self.held.insert(addr.to_string(), release);
        } else if let Some(zero) = self.held.remove(addr) {
            self.send(addr, vec![zero])?;
        }
        Ok(())
    }
    fn panel_button(&mut self, name: &str, down: bool) -> Res<()> {
        let path = format!("/input/{name}");
        self.ui_last = Instant::now();
        self.take_over(&path);
        // VRChat can miss a down/up pair processed in one frame. Count from
        // the actual send, not the WebView event. Blur and pause still release now.
        if matches!(
            name,
            "Voice" | "ToggleSitStand" | "AFKToggle" | "PanicButton"
        ) {
            if down {
                self.set_held(&path, Arg::Int(1), Arg::Int(0), true)?;
                self.panel_presses.insert(
                    path,
                    PanelPress {
                        until: Instant::now() + Duration::from_millis(100),
                        released: false,
                    },
                );
                return Ok(());
            }
            if let Some(press) = self.panel_presses.get_mut(&path) {
                if Instant::now() < press.until {
                    press.released = true;
                    return Ok(());
                }
                self.panel_presses.remove(&path);
            }
        }
        self.set_held(&path, Arg::Int(1), Arg::Int(0), down)
    }
    fn release_address(&mut self, path: &str) {
        self.panel_presses.remove(path);
        self.timed.remove(path);
        self.actions.remove(path);
        if let Some(zero) = self.held.remove(path) {
            let _ = self.send(path, vec![zero]);
        }
    }
    fn release(&mut self, physical_only: bool) {
        if !physical_only {
            self.stop_flight();
            self.close_menu();
            self.stop_studio();
        }
        self.stop_step();
        let paths: Vec<_> = if physical_only {
            std::mem::take(&mut self.physical)
        } else {
            self.physical.clear();
            self.held.keys().cloned().collect()
        };
        for path in paths {
            self.release_address(&path);
        }
        self.keys.previous.clear();
    }
    pub fn release_ui(&mut self) {
        self.stop_flight();
        self.release_menu_inputs();
        let paths: Vec<_> = self
            .held
            .keys()
            .filter(|p| !self.physical.contains(p) && !self.timed.contains_key(*p))
            .cloned()
            .collect();
        for path in paths {
            self.release_address(&path);
        }
    }
    // Both Expressions and MCP must respect controls already owned by a
    // profile, including disabled bindings and longrun's master switch.
    fn reserved_addresses(&self) -> impl Iterator<Item = &str> {
        self.active
            .iter()
            .map(|a| &a.control)
            .chain(
                self.config
                    .library
                    .iter()
                    .filter(|e| e.mode == Mode::Off)
                    .flat_map(|e| &e.manifest.controls),
            )
            .map(|c| c.address.as_str())
    }
    fn unbound_parameters(&self) -> impl Iterator<Item = (&str, &Value)> {
        let reserved: HashSet<_> = self.reserved_addresses().collect();
        self.access.writable.iter().filter_map(move |name| {
            let path = format!("{PREFIX}{name}");
            if longrun_address(&path) || reserved.contains(path.as_str()) {
                return None;
            }
            self.observed.get(name).map(|v| (name.as_str(), v))
        })
    }

    fn expressions(&self) -> impl Iterator<Item = (&str, &Value)> {
        self.unbound_parameters()
            .filter(|(name, value)| self.params.get(*name).is_some_and(|v| same_type(v, value)))
    }

    fn selected_controls(&mut self) -> Vec<Active> {
        let (mut active, conflicts) =
            self.config
                .select(&self.avatar, &self.observed, &self.unity, &self.catalog);
        // The optional longrun number and lean controls are desktop inputs.
        // Older profiles may not advertise a Battle switch.
        let longrun_input = self.observed.get("VRMode").is_none_or(|v| v == 0)
            && self
                .observed
                .get("LR_Battle")
                .is_none_or(|v| v == true || v == 1);
        for a in &mut active {
            if a.longrun {
                a.armed &= self.longrun_enabled && (a.bindings.is_none() || longrun_input);
                if matches!(
                    a.control.address.as_str(),
                    "/avatar/parameters/LR_ZeroDown" | "/avatar/parameters/LR_ZeroUp"
                ) {
                    a.armed &=
                        longrun_input && self.observed.get("LR_Weapon").is_some_and(|v| v == 2);
                }
                if !a.armed || !longrun_input {
                    a.control.key.clear();
                }
            }
        }
        let claimed: Vec<_> = active
            .iter()
            .filter(|a| a.armed)
            .filter_map(|a| a.bindings.as_ref())
            .flat_map(Bindings::keys)
            .filter(|key| !key.key.is_empty())
            .map(|key| key.key.clone())
            .collect();
        // An equipped item owns its buttons. Other controls (e.g. a mouse
        // hold on the same avatar) remain available from the panel.
        for a in &mut active {
            if claimed.contains(&a.control.key) {
                a.control.key.clear();
            }
        }
        self.conflicts = conflicts;
        active
    }
    fn choose(&mut self) {
        let active = self.selected_controls();
        if self.active != active {
            self.release(false);
            self.generation += 1;
            self.active = active;
        }
    }
    fn set_longrun_enabled(&mut self, enabled: bool) {
        if self.longrun_enabled == enabled {
            return;
        }
        self.stop_step();
        self.longrun_enabled = enabled;
        // Only key ownership and availability can change. Preserve unrelated
        // holds, including panel presses on a control that loses a shortcut.
        let active = self.selected_controls();
        for (old, new) in std::mem::take(&mut self.active).into_iter().zip(&active) {
            let path = old.control.address;
            let lost_key = !old.control.key.is_empty() && new.control.key.is_empty();
            if old.longrun || (lost_key && self.physical.contains(&path)) {
                self.physical.retain(|p| p != &path);
                self.release_address(&path);
            }
        }
        self.active = active;
        self.generation += 1;
    }
    fn sync(&mut self) {
        self.rescanned = Instant::now();
        self.bundle_error.clear();
        self.catalog = if self.config.presets {
            Catalog::load(&self.preset_dir)
        } else {
            Catalog::default()
        };
        self.unity = if !self.config.presets {
            vec![]
        } else if let Some(manifests) = &self.viewer.embedded {
            manifests.clone()
        } else {
            load_bundle(&self.root, &self.avatar).unwrap_or_else(|err| {
                self.bundle_error = err;
                vec![]
            })
        };
        self.sync_menu();
        self.catalog.prefer_unified_longrun(&mut self.unity);
        self.choose();
    }
    fn change_avatar(&mut self, id: &str) {
        self.viewer = menu::Viewer::default();
        self.forget_avatar_values();
        self.avatar_epoch += 1;
        self.avatar_since = Instant::now();
        self.query_avatar_known = false;
        self.release(false);
        self.params.clear();
        self.observed.clear();
        self.access = Access::default();
        self.avatar = if avatar_id(id) {
            id.to_owned()
        } else {
            String::new()
        };
        self.generation += 1;
        self.sync();
    }
    pub fn discovered(&mut self, port: u16, avatar: Option<String>, params: Params) {
        self.discovered_tree(port, avatar, params, Access::default())
    }
    pub fn discovered_tree(
        &mut self,
        port: u16,
        avatar: Option<String>,
        params: Params,
        mut access: Access,
    ) {
        if port == self.receive || port < 1024 {
            return;
        }
        if self.target != port {
            self.release(false);
            self.target = port;
            self.camera_open = false;
            self.requested_camera_mode = None;
            self.stream_initialized = false;
        }
        self.online = true;
        self.discovery_error.clear();
        if let Some(id) = avatar.filter(|id| avatar_id(id)) {
            if id != self.avatar {
                self.change_avatar(&id)
            }
            self.query_avatar_known = true;
        } else {
            self.query_avatar_known = false;
            access.manifest.clear();
        }
        let manifest_changed = self.access.manifest != access.manifest;
        if manifest_changed {
            self.replace_manifest(&access.manifest);
        }
        // Re-uploading can remove or retype parameters without changing the ID.
        // Treat each complete tree as a fresh set of supported names.
        self.tree_revision += 1;
        if self.access.extra != access.extra
            || self.access.dolly_import != access.dolly_import
            || self.access.change_avatar != access.change_avatar
            || self.access.eye_height_writable != access.eye_height_writable
            || self.access.writable != access.writable
            || access.writable.iter().any(|p| {
                self.observed
                    .get(p)
                    .zip(params.get(p))
                    .is_some_and(|(old, new)| !same_type(old, new))
            })
        {
            self.generation += 1;
        }
        self.access = access;
        if let Some(mode) = self
            .access
            .telemetry
            .get("/usercamera/Mode")
            .and_then(|v| v[0].as_i64())
            .and_then(|n| i32::try_from(n).ok())
        {
            self.camera_mode(mode);
        }
        self.observed = params
            .into_iter()
            .filter(|(k, v)| param(k) && (v.is_boolean() || v.is_number()))
            .take(2048)
            .collect();
        // Releasing a held control can produce a final local echo. Remove
        // obsolete echoes after releasing, before presenting the new tree.
        if manifest_changed {
            self.sync();
        } else {
            self.choose();
        }
        self.params
            .retain(|k, v| self.observed.get(k).is_some_and(|new| same_type(new, v)));
        for (k, v) in &self.observed {
            self.params.entry(k.clone()).or_insert_with(|| v.clone());
        }
        // A full read can recover missed OSC changes. Keep local echoes for
        // bound controls and write-only parameters, which may be unsynced.
        let changes: Vec<_> = self
            .expressions()
            .filter(|(name, _)| !self.access.unknown.contains(*name))
            .filter(|(name, value)| self.params.get(*name) != Some(*value))
            .map(|(name, value)| (name.to_owned(), value.clone()))
            .collect();
        self.params.extend(changes);
        self.initialize_stream_output();
    }
    pub fn disconnected(&mut self) {
        self.online = false;
        self.camera_open = false;
        self.requested_camera_mode = None;
        self.stream_initialized = false;
        self.last_rx = None;
        self.change_avatar("");
        self.target = LaunchProfile::ports(self.source).0;
    }
    fn inbound(&mut self, m: OscMessage) -> bool {
        self.last_rx = Some(Instant::now());
        self.rx += 1;
        if m.addr
            .strip_prefix(PREFIX)
            .is_some_and(|p| p.starts_with(MANIFEST_PREFIX))
        {
            return false;
        }
        self.record("RX", &m.addr, &m.args);
        if m.addr == "/avatar/change" {
            if let Some(Arg::String(id)) = m.args.first() {
                self.change_avatar(id);
                self.refresh = true;
            }
        } else if let Some(p) = m.addr.strip_prefix(PREFIX)
            && param(p)
            && let Some(a @ (Arg::Float(_) | Arg::Int(_) | Arg::Bool(_))) = m.args.first()
            && (self.params.len() < 2048 || self.params.contains_key(p))
        {
            let value = as_json(a);
            if value.is_null() {
                return false;
            }
            self.params.insert(p.into(), value.clone());
            let gate = matches!(p, "VRMode" | "LR_Battle")
                || self
                    .active
                    .iter()
                    .any(|a| a.bindings.as_ref().is_some_and(|b| b.when == p));
            let old = self.observed.get(p);
            let retyped = old.is_none_or(|v| !same_type(v, &value));
            let changed = retyped || (gate && old != Some(&value));
            if retyped && self.access.writable.remove(p) {
                self.generation += 1;
            }
            self.access.unknown.remove(p);
            self.observed.insert(p.into(), value);
            return changed;
        } else if m.addr == "/usercamera/Mode" {
            if let [Arg::Int(mode)] = m.args.as_slice() {
                self.camera_mode(*mode);
            }
        } else if self.access.is_telemetry(&m.addr)
            && (1..=6).contains(&m.args.len())
            && m.args.iter().all(|a| {
                matches!(a, Arg::Float(f) if f.is_finite())
                    || matches!(a, Arg::Int(_) | Arg::Bool(_))
            })
        {
            self.access.telemetry.insert(
                m.addr,
                json!(m.args.iter().map(as_json).collect::<Vec<_>>()),
            );
        }
        false
    }
    pub fn tick(&mut self) {
        if self.socket.is_none() {
            return;
        }
        let mut dirty = false;
        for _ in 0..128 {
            let Ok((n, from)) = self.socket.as_ref().unwrap().recv_from(&mut self.rx_buffer) else {
                break;
            };
            if from.ip().is_loopback()
                && let Some(ms) = wire::decode(&self.rx_buffer[..n])
            {
                for m in ms {
                    dirty |= self.inbound(m);
                }
            }
        }
        if self.rescanned.elapsed() >= Duration::from_secs(2) {
            self.sync()
        } else if dirty {
            self.choose()
        }
        // A manually configured OSC connection can go quiet without a
        // disconnect event. Release physical holds before polling stops.
        if !self.keys.previous.is_empty() && !self.connected() {
            self.release(true);
        }
        let now = Instant::now();
        self.initialize_stream_output();
        self.tick_flight(now);
        self.tick_menu(now);
        while let Some(path) = self
            .panel_presses
            .iter()
            .find(|(_, press)| press.released && now >= press.until)
            .map(|(path, _)| path.clone())
        {
            self.release_address(&path);
        }
        self.expire_remote(now);
        self.finish_pulses(now);
        if self.ui_last.elapsed() > Duration::from_millis(1500)
            && self.held.len() > self.physical.len()
        {
            self.release_ui()
        }
    }
    fn connected(&self) -> bool {
        self.online || self.last_rx.is_some_and(|t| t.elapsed().as_secs() < 8)
    }
    pub(crate) fn hot_reload_enabled(&self) -> bool {
        self.config.hot_reload
    }
    #[cfg(windows)]
    pub(crate) fn profile_dir(&self) -> &std::path::Path {
        &self.root
    }
    pub(crate) fn reload_target(&self) -> Option<(&str, u64)> {
        (self.wants_osc() && !self.paused && self.connected() && !self.avatar.is_empty())
            .then_some((&self.avatar, self.avatar_epoch))
    }
    pub(crate) fn avatar_tree(&self) -> Option<(u64, bool)> {
        self.online
            .then_some((self.tree_revision, self.query_avatar_known))
    }
    pub(crate) fn avatar_since(&self) -> Instant {
        self.avatar_since
    }
    pub(crate) fn reload_avatar(&mut self, expected: &str) -> Res<()> {
        if self.reload_target().is_none_or(|(id, _)| id != expected) {
            return Err("Current avatar unavailable or changed".into());
        }
        self.release(false);
        self.send("/avatar/change", vec![Arg::String(self.avatar.clone())])?;
        self.avatar_since = Instant::now();
        self.refresh = true;
        Ok(())
    }
}
fn same_type(a: &Value, b: &Value) -> bool {
    a.is_boolean() == b.is_boolean() && a.is_f64() == b.is_f64()
}
impl Drop for Engine {
    fn drop(&mut self) {
        self.release(false);
    }
}
