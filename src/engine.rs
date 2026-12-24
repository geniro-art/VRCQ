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

mod flight;
pub(crate) mod links;
mod menu;
mod remote;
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
    pub fn set_startup(
        &mut self,
        request: &Value,
        register: impl FnOnce(bool, bool) -> Res<()>,
    ) -> Res<Value> {
        let hidden = match request["mode"].as_str() {
            Some("off") => None,
            Some("ui") => Some(false),
            Some("background") => Some(true),
            _ => return Err("Expected a startup mode".into()),
        };
        let (mut game, mut editor) = (self.startup, self.unity_startup);
        let mut config = self.config.clone();
        match request["target"].as_str() {
            Some("unity") => {
                editor = hidden.is_some();
                if let Some(value) = hidden {
                    config.unity_startup_headless = Some(value);
                }
            }
            Some("vrchat") => {
                game = hidden.is_some();
                if let Some(value) = hidden {
                    // Preserve the previous shared setting for Unity on first edit.
                    config.unity_startup_headless = Some(self.unity_startup_headless());
                    config.startup_headless = value;
                }
            }
            _ => return Err("Expected a startup target".into()),
        }
        // A display preference alone must not restart the watcher or stop OSC.
        let changed = config.startup_headless != self.config.startup_headless
            || config.unity_startup_headless != self.config.unity_startup_headless;
        if changed {
            config.save(&self.root)?;
        }
        if (game, editor) != (self.startup, self.unity_startup)
            && let Err(error) = register(game, editor)
        {
            if changed {
                self.config.save(&self.root)?;
            }
            return Err(error);
        }
        self.config = config;
        self.startup = game;
        self.unity_startup = editor;
        Ok(Value::Null)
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
    // Only a camera mode reported by VRChat counts. Spout can stay enabled
    // with the camera closed, and opening the preview needs no input lock.
    fn camera_pauses_gimmicks(&self) -> bool {
        self.config.pause_gimmicks_with_camera
            && self.camera_open
            && self.requested_camera_mode.is_none()
            && self.connected()
    }
    fn release_gimmicks(&mut self) {
        self.release(true);
        for i in 0..self.active.len() {
            let path = &self.active[i].control.address;
            if self.held.contains_key(path) {
                self.release_address(&path.clone());
            }
        }
    }
    fn camera_mode(&mut self, mode: i32) {
        if mode < 0 {
            return;
        }
        if self.flight.is_some()
            && self.access.telemetry.get("/usercamera/Mode") != Some(&json!([mode]))
        {
            self.stop_flight();
        }
        self.access
            .telemetry
            .insert("/usercamera/Mode".into(), json!([mode]));
        let was_paused = self.camera_pauses_gimmicks();
        if self.requested_camera_mode.is_some_and(|(requested, sent)| {
            mode != requested || (!self.camera_open && sent.elapsed() > Duration::from_secs(2))
        }) {
            self.requested_camera_mode = None;
        }
        self.camera_open = mode != 0;
        if !was_paused && self.camera_pauses_gimmicks() {
            self.release_gimmicks();
        }
    }
    // Apply the saved Spout preference once per connection. A later rescan or
    // avatar change must not undo a change made in VRChat.
    fn initialize_stream_output(&mut self) {
        const PATH: &str = "/usercamera/Streaming";
        if self.stream_initialized
            || !self.online
            || !self.wants_osc()
            || self.paused
            || self.studio.playing()
            || self.access.extra.get(PATH) != Some(&Kind::Toggle)
        {
            return;
        }
        let Some(current) = self.access.telemetry.get(PATH).and_then(|v| v[0].as_bool()) else {
            return;
        };
        self.stream_initialized = true;
        if current != self.config.stream_output
            && let Err(error) = self.camera_command(
                "vrc_camera_streaming",
                &json!({"value":self.config.stream_output}),
            )
        {
            self.discovery_error = error;
        }
    }
    fn set_stream_output(&mut self, enabled: bool) -> Res<()> {
        if !enabled {
            self.stop_flight();
        }
        if self.online && self.access.extra.get("/usercamera/Streaming") == Some(&Kind::Toggle) {
            self.camera_command("vrc_camera_streaming", &json!({"value":enabled}))?;
            self.stream_initialized = true;
        }
        if enabled != self.config.stream_output {
            let mut c = self.config.clone();
            c.stream_output = enabled;
            c.save(&self.root)?;
            self.config = c;
        }
        Ok(())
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
    pub fn needs_keys(&self) -> bool {
        self.socket.is_some()
            && self.config.input
            && !self.paused
            && !self.camera_pauses_gimmicks()
            && self.connected()
            && self.active.iter().any(|e| {
                e.armed
                    && (!e.control.key.is_empty()
                        || e.bindings
                            .as_ref()
                            .is_some_and(|b| b.keys().any(|k| k.key_code().is_some())))
            })
    }
    pub fn sample(&mut self, foreground: bool, mut pressed: impl FnMut(u16) -> bool) {
        if !foreground || !self.needs_keys() {
            if !self.keys.previous.is_empty() {
                self.release(true)
            }
            return;
        }
        let mut keys = BTreeMap::new();
        for a in self.active.iter().filter(|a| a.armed) {
            if let Some(bindings) = &a.bindings {
                for key in bindings.keys().filter_map(Binding::key_code) {
                    keys.entry(key).or_insert_with(|| pressed(key));
                }
            }
            if let Some(code) = shortcut_code(&a.control.key) {
                keys.entry(code).or_insert_with(|| pressed(code));
            }
        }
        // Do not send e.g. longrun's Q lean during the window change. Require
        // an up sample before allowing the same physical key to fire again.
        if let Some(key) = self.focus_key()
            && keys.get(&key.code) == Some(&true)
            && pressed(0x11) == key.ctrl
            && pressed(0x10) == key.shift
            && pressed(0x12) == key.alt
        {
            if !self.keys.previous.is_empty() {
                self.release(true);
            }
            return;
        }
        for i in 0..self.active.len() {
            if !self.active[i].armed {
                continue;
            }
            if let Some(bindings) = self.active[i].bindings.as_ref() {
                let edge = |b: &Binding| {
                    let k = b.key_code()?;
                    let down = *keys.get(&k)?;
                    (self.keys.previous.get(&k) == Some(&!down)).then_some(down)
                };
                let modifier = edge(&bindings.modifier);
                let pulse = bindings.pulses.iter().position(|b| edge(b) == Some(true));
                if modifier.is_some() || pulse.is_some() {
                    self.take_over(&self.active[i].control.address.clone());
                    let _ = self.action(i, modifier, pulse, true);
                }
                continue;
            }
            let c = &self.active[i].control;
            if let Some(k) = shortcut_code(&c.key) {
                let down = keys[&k];
                if self.keys.previous.get(&k) == Some(&!down) {
                    let addr = c.address.clone();
                    let kind = c.kind;
                    if kind == Kind::Hold && !down && !self.physical.contains(&addr) {
                        continue;
                    }
                    if kind == Kind::Toggle {
                        if down {
                            let _ = self.operate(i, &Value::Bool(true));
                        }
                        continue;
                    }
                    self.take_over(&addr);
                    if self.operate(i, &json!(down)).is_ok() {
                        if down {
                            self.physical.push(addr)
                        } else {
                            self.physical.retain(|p| p != &addr)
                        }
                    }
                }
            }
        }
        self.step(&mut pressed);
        self.keys.previous = keys;
    }
    // Automatic movement belongs to the foreground keyboard, never to a
    // manifest or the panel. Release our own two outputs on every reset.
    fn send_step(&mut self, out: lean::Output) -> Res<()> {
        if out.axis == 0. && self.lean.sent.axis != 0. {
            self.send(lean::AXIS, vec![Arg::Float(0.)])?;
            self.lean.sent.axis = 0.;
        }
        if out.offset != self.lean.sent.offset {
            self.send(lean::OFFSET, vec![Arg::Float(out.offset)])?;
            self.lean.sent.offset = out.offset;
        }
        if out.axis != self.lean.sent.axis {
            self.send(lean::AXIS, vec![Arg::Float(out.axis)])?;
            self.lean.sent.axis = out.axis;
        }
        Ok(())
    }
    fn stop_step(&mut self) {
        if self.send_step(lean::Output::default()).is_ok() {
            self.lean = Step::default();
        } else {
            self.lean.cancel();
        }
    }
    fn step(&mut self, pressed: &mut impl FnMut(u16) -> bool) {
        let p = &self.params;
        let number = |name: &str| p.get(name).and_then(Value::as_f64);
        let yes = |name: &str| p.get(name).is_some_and(|v| v == true || v == 1);
        // Require the new avatar's OSC output, not a local parameter echo.
        // Older avatars and keyboard-only profiles retain the original lean.
        let upright = number("Upright").unwrap_or_default() as f32;
        let ready = self.longrun_enabled
            && self
                .observed
                .get("LR_LeanOffset")
                .is_some_and(Value::is_f64)
            && !self.held.contains_key(lean::AXIS)
            && yes("LR_Battle")
            && yes("Grounded")
            && number("LR_HP").is_some_and(|h| h > 0.)
            && number("VRMode") == Some(0.)
            && upright > 0.445
            && number("VelocityZ").is_some_and(|z| z.abs() < 0.08);
        let Some(speed) = number("VelocityX").filter(|_| ready) else {
            self.stop_step();
            return;
        };
        let aiming = match p.get("LR_Weapon").and_then(Value::as_i64) {
            Some(1) => matches!(number("LR_Motion"), Some(28. | 30.)),
            Some(2) => matches!(
                number("LR_RifleMotion").or_else(|| number("LR_Motion")),
                Some(28. | 30. | 37.)
            ),
            _ => false,
        };
        let physical = |name: &str| self.physical.iter().any(|a| a == name);
        let direction = if aiming {
            i8::from(physical("/avatar/parameters/LR_LeanRight"))
                - i8::from(physical("/avatar/parameters/LR_LeanLeft"))
        } else {
            0
        };
        // Check movement keys only during a lean. Never take over a manual
        // strafe, jump or panel axis. Do not issue a return on focus loss.
        let manual = (direction != 0 || self.lean.sent != lean::Output::default())
            && [0x41, 0x44, 0x57, 0x53, 0x20, 0x25, 0x26, 0x27, 0x28]
                .into_iter()
                .any(pressed);
        let output = self
            .lean
            .update(Instant::now(), direction, speed as f32, upright, manual);
        if self.send_step(output).is_err() {
            self.stop_step();
        }
    }
    fn action(
        &mut self,
        index: usize,
        modifier: Option<bool>,
        pulse: Option<usize>,
        physical: bool,
    ) -> Res<()> {
        let a = self
            .active
            .get(index)
            .filter(|a| a.armed)
            .ok_or("Control unavailable")?;
        let bindings = a.bindings.as_ref().ok_or("Expected integer shortcuts")?;
        let addr = a.control.address.clone();
        let button = pulse
            .map(|i| bindings.pulses.get(i).ok_or("Unknown shortcut"))
            .transpose()?;
        let state = self.actions.entry(addr.clone()).or_default();
        if let Some(down) = modifier {
            state.modified = down;
        }
        // A pulse outlasts a tap. ADS may change before the pulse ends.
        if state.pulse_end.is_some() {
            return Ok(());
        }
        let value = if let Some(b) = button {
            if state.modified {
                b.modified.unwrap_or(b.value)
            } else {
                b.value
            }
        } else if state.modified {
            bindings.modifier.value
        } else {
            bindings.rest
        };
        self.set_held(&addr, Arg::Int(value), Arg::Int(0), true)?;
        if pulse.is_some() {
            self.actions.get_mut(&addr).unwrap().pulse_end =
                Some(Instant::now() + Duration::from_millis(100));
        }
        if physical && !self.physical.contains(&addr) {
            self.physical.push(addr);
        }
        Ok(())
    }
    fn finish_pulses(&mut self, now: Instant) {
        if self.actions.is_empty() {
            return;
        }
        for i in 0..self.active.len() {
            let Some(state) = self.actions.get_mut(&self.active[i].control.address) else {
                continue;
            };
            if state.pulse_end.is_some_and(|end| now >= end) {
                state.pulse_end = None;
                let _ = self.action(i, None, None, false);
            }
        }
    }
    fn operate(&mut self, index: usize, v: &Value) -> Res<()> {
        let active = self.active.get(index).ok_or("Select a control")?;
        if active.longrun && !self.longrun_enabled {
            return Err("longrun is off".into());
        }
        if active.bindings.is_some() {
            let addr = active.control.address.clone();
            return match v.as_i64() {
                Some(-1) => {
                    self.actions.remove(&addr);
                    self.physical.retain(|p| p != &addr);
                    self.set_held(&addr, Arg::Int(0), Arg::Int(0), false)
                }
                Some(0) => self.action(
                    index,
                    Some(!self.actions.get(&addr).is_some_and(|s| s.modified)),
                    None,
                    false,
                ),
                Some(n @ 1..=8) => self.action(index, None, Some(n as usize - 1), false),
                _ => Err("Unknown shortcut".into()),
            };
        }
        let c = active.control.clone();
        let addr = &c.address;
        let arg = match c.kind {
            Kind::Hold => {
                return self.set_held(
                    addr,
                    Arg::Bool(true),
                    Arg::Bool(false),
                    v.as_bool().ok_or("Expected button")?,
                );
            }
            Kind::Toggle => Arg::Bool(
                !self
                    .params
                    .get(&addr[PREFIX.len()..])
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
            ),
            Kind::Float | Kind::Int => {
                let f = wire::float(v)?.clamp(c.min, c.max);
                if c.kind == Kind::Float {
                    Arg::Float(f)
                } else {
                    Arg::Int(f.round() as i32)
                }
            }
        };
        self.send(addr, vec![arg])
    }
    fn configure(&mut self, c: Config) -> Res<()> {
        if c.port != 0 && c.port == self.receive {
            return Err("Send and receive ports must differ".into());
        }
        c.save(&self.root)?;
        self.release(false);
        if self.config.osc_targets != c.osc_targets {
            self.mirrors.clear();
        }
        if self.config.port != c.port {
            self.stop();
        }
        let reload = self.config.presets != c.presets;
        self.config = c;
        if reload {
            self.sync();
        } else {
            self.choose();
        }
        Ok(())
    }
    pub fn dispatch(&mut self, v: &Value) -> Res<Value> {
        let op = v["op"].as_str().ok_or("Missing operation")?;
        let value = &v["value"];
        let flag = || value.as_bool().ok_or("Expected on/off");
        let index = || {
            v["index"]
                .as_u64()
                .map(|i| i as usize)
                .ok_or("Missing index")
        };
        let name = || v["name"].as_str().ok_or("Missing name");
        match op {
            "state" => {
                self.ui_last = Instant::now();
                let mut state = self.snapshot(v["monitor"] == true);
                if v["camera"] == true {
                    state["camera"] = crate::mcp::Tools::camera_controls(&self.access);
                }
                if v["expressions"] == true {
                    self.expression_state(&mut state, &v["knownExpressionIcons"]);
                }
                return Ok(state);
            }
            "appearance" => {
                // Visual changes must not release held inputs or interrupt a shot.
                let mut config = self.config.clone();
                config
                    .appearance
                    .set(v["key"].as_str().unwrap_or_default(), value)?;
                if config.appearance != self.config.appearance {
                    config.save(&self.root)?;
                    self.config = config;
                }
            }
            "pause" => {
                self.release(false);
                self.paused = flag()?;
            }
            "longrun" => self.set_longrun_enabled(flag()?),
            "streamOutput" => self.set_stream_output(flag()?)?,
            "pauseGimmicksWithCamera" => {
                let enabled = flag()?;
                if enabled != self.config.pause_gimmicks_with_camera {
                    let mut config = self.config.clone();
                    config.pause_gimmicks_with_camera = enabled;
                    config.save(&self.root)?;
                    self.config = config;
                    if self.camera_pauses_gimmicks() {
                        self.release_gimmicks();
                    }
                }
            }
            "cameraPreview" => {
                let preview = serde_json::from_value(value.clone()).map_err(|e| e.to_string())?;
                if self.config.camera_preview != preview {
                    let mut config = self.config.clone();
                    config.camera_preview = preview;
                    config.save(&self.root)?;
                    self.config = config;
                }
            }
            "refresh" => {
                self.sync();
                self.refresh = true;
            }
            "blur" => self.release_ui(),
            "startup" if self.simulation => return self.set_startup(v, |_, _| Ok(())),
            "stopStudio" => self.stop_studio(),
            "camera" => return self.camera_command(name()?, &v["args"]),
            "cameraFlight" => return self.camera_flight(v),
            "photoTimer" => return self.photo_timer(value),
            "clear" => self.log.clear(),
            "expression" => self.expression(v)?,
            "closeExpressions" => self.close_menu(),
            "touch" | "toggle" => {
                if self.camera_pauses_gimmicks() {
                    // A release can arrive after the camera has cleared a panel hold.
                    if op == "touch" && value == false {
                        return Ok(Value::Null);
                    }
                    return Err("Gimmicks are paused while the camera is open".into());
                }
                if v["generation"].as_u64() != Some(self.generation) {
                    return Err("Controls changed".into());
                }
                self.ui_last = Instant::now();
                let i = index()?;
                let active = self.active.get(i).ok_or("Select a control")?;
                let address = active.control.address.clone();
                if op == "toggle" {
                    if !active.armed || active.control.kind != Kind::Toggle {
                        return Err("Toggle unavailable".into());
                    }
                    let target = flag()?;
                    self.take_over(&address);
                    self.send(&address, vec![Arg::Bool(target)])?;
                } else {
                    self.take_over(&address);
                    self.operate(i, value)?;
                }
            }
            "button" => {
                let n = name()?;
                if !BUTTONS.contains(&n) {
                    return Err("Unknown button".into());
                }
                self.panel_button(n, flag()?)?;
            }
            "axis" => {
                let n = name()?;
                if !AXES.contains(&n) {
                    return Err("Unknown axis".into());
                }
                if self.flight_axis(&format!("/input/{n}")) {
                    return Err("Axis is in use by the camera".into());
                }
                self.ui_last = Instant::now();
                let f = wire::float(value)?.clamp(-1., 1.);
                self.take_over(&format!("/input/{n}"));
                if n == "Horizontal" {
                    self.stop_step();
                }
                self.set_held(
                    &format!("/input/{n}"),
                    Arg::Float(f),
                    Arg::Float(0.),
                    f != 0.,
                )?;
            }
            "direct"
                if v.get("generation").is_some()
                    && v["generation"].as_u64() != Some(self.generation) =>
            {
                return Err("Controls changed".into());
            }
            "direct" if !self.longrun_enabled && longrun_address(name()?) => {
                return Err("longrun is off".into());
            }
            "direct" => self.send(
                name()?,
                wire::direct(name()?, value.as_array().ok_or("Expected arguments")?)?,
            )?,
            "typing" => {
                self.take_over("/chatbox/typing");
                self.set_held(
                    "/chatbox/typing",
                    Arg::Bool(true),
                    Arg::Bool(false),
                    flag()?,
                )?;
            }
            "chat" => {
                let s = value.as_str().ok_or("Expected text")?;
                if s.trim().is_empty() || s.encode_utf16().count() > 144 || s.contains('\0') {
                    return Err("Use 1–144 characters".into());
                }
                if self
                    .chat_last
                    .is_some_and(|t| t.elapsed() < Duration::from_millis(1500))
                {
                    return Err("Please wait 1.5s".into());
                }
                self.send(
                    "/chatbox/input",
                    vec![
                        Arg::String(s.to_owned()),
                        Arg::Bool(v["immediate"] == true),
                        Arg::Bool(v["sound"] == true),
                    ],
                )?;
                self.chat_last = Some(Instant::now());
            }
            "shortcuts" => {
                return Ok(json!(self.config.shortcuts(&self.unity, &self.catalog)));
            }
            "setShortcuts" => {
                let mut next = self.config.clone();
                next.set_shortcuts(value, &self.unity, &self.catalog)?;
                if self.config.key_overrides != next.key_overrides {
                    self.configure(next)?;
                }
            }
            "import" | "mode" | "delete" | "settings" => {
                let mut c = self.config.clone();
                match op {
                    "import" => {
                        let m: Manifest =
                            serde_json::from_value(value.clone()).map_err(|e| e.to_string())?;
                        m.check()?;
                        let entry = Entry {
                            manifest: m,
                            mode: Mode::Auto,
                        };
                        if let Some(i) = v["index"].as_u64() {
                            let item = c.library.get_mut(i as usize).ok_or("Missing entry")?;
                            item.manifest = entry.manifest;
                        } else {
                            if c.library.iter().any(|e| e.manifest == entry.manifest) {
                                return Err("Already registered".into());
                            }
                            c.library.push(entry);
                        }
                    }
                    "mode" => {
                        c.library.get_mut(index()?).ok_or("Missing entry")?.mode =
                            serde_json::from_value(value.clone()).map_err(|e| e.to_string())?
                    }
                    "delete" => {
                        let i = index()?;
                        if i >= c.library.len() {
                            return Err("Missing entry".into());
                        }
                        c.library.remove(i);
                    }
                    _ => {
                        if let Some(profiles) = v.get("launchProfiles") {
                            c.launch_profiles = serde_json::from_value(profiles.clone())
                                .map_err(|e| e.to_string())?;
                            c.osc_targets
                                .retain(|id| c.launch_profiles.iter().any(|p| p.id == *id));
                            if c.osc_targets.is_empty()
                                && v.get("oscTargets").is_none()
                                && let Some(first) = c.launch_profiles.first()
                            {
                                c.osc_targets.push(first.id);
                                c.osc = false;
                            }
                        }
                        if let Some(ids) = v.get("oscTargets") {
                            c.osc_targets =
                                serde_json::from_value(ids.clone()).map_err(|e| e.to_string())?;
                        }
                        if let Some(b) = v["osc"].as_bool() {
                            c.osc = b
                        }
                        if let Some(b) = v["hotReload"].as_bool() {
                            c.hot_reload = b
                        }
                        if let Some(b) = v["mcp"].as_bool() {
                            c.mcp = b
                        }
                        if !v["mcpPort"].is_null() {
                            c.mcp_port = v["mcpPort"]
                                .as_u64()
                                .and_then(|i| u16::try_from(i).ok())
                                .ok_or("Invalid MCP port")?
                        }
                        if let Some(b) = v["input"].as_bool() {
                            c.input = b
                        }
                        if let Some(key) = v.get("focusKey") {
                            c.focus_key = key.as_str().ok_or("Invalid window shortcut")?.to_owned();
                        }
                        if let Some(b) = v["presets"].as_bool() {
                            c.presets = b
                        }
                        if let Some(b) = v["startupHeadless"].as_bool() {
                            c.startup_headless = b
                        }
                        if let Some(s) = v["locale"].as_str() {
                            c.locale = s.into()
                        }
                        if !v["port"].is_null() {
                            c.port = v["port"]
                                .as_u64()
                                .and_then(|i| u16::try_from(i).ok())
                                .ok_or("Invalid port")?
                        }
                    }
                }
                self.configure(c)?;
            }
            "export" => {
                let m = &self
                    .config
                    .library
                    .get(index()?)
                    .ok_or("Missing entry")?
                    .manifest;
                let dest = self.root.join("Exports");
                let file = format!(
                    "VRCQ-{}.vrcq.json",
                    std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap_or_default()
                        .as_millis()
                );
                write_json(&dest, &file, m, MAX_FILE)?;
                return Ok(json!(dest.join(file)));
            }
            _ => return Err("Unknown operation".into()),
        }
        Ok(Value::Null)
    }
    fn snapshot(&self, monitor: bool) -> Value {
        let height = |path: &str| self.access.telemetry.get(path)?.get(0)?.as_f64();
        // Built-in states reported by the avatar; null until VRChat sends them.
        let reported = |name: &str| {
            self.observed
                .get(name)
                .filter(|_| !self.access.unknown.contains(name))
                .and_then(Value::as_bool)
        };
        let default_height = self
            .observed
            .get("EyeHeightAsMeters")
            .and_then(Value::as_f64)
            .zip(self.observed.get("ScaleFactor").and_then(Value::as_f64))
            .map(|(metres, scale)| metres / scale)
            .filter(|h| (0.1..=100.).contains(h));
        let scaling_allowed = self
            .access
            .telemetry
            .get("/avatar/eyeheightscalingallowed")
            .and_then(|t| t.get(0))
            .and_then(Value::as_bool)
            != Some(false);
        let mode = |enabled: bool, hidden: bool| match (enabled, hidden) {
            (false, _) => "off",
            (true, false) => "ui",
            (true, true) => "background",
        };
        json!({
            "config":self.config,"avatar":self.avatar,"active":self.active,
            "timeline":self.studio.status(),
            "longrunEnabled":self.longrun_enabled,
            "cameraOpen":self.camera_open,
            "gimmicksPausedByCamera":self.camera_pauses_gimmicks(),
            "micMuted":reported("MuteSelf"),"afk":reported("AFK"),
            "floats":self.params.iter().filter(|(_,v)|v.is_f64()).map(|(p,_)|p).collect::<Vec<_>>(),
            "conflicts":self.conflicts,"params":self.params,"generation":self.generation,
            "startup":self.startup,"unityStartup":self.unity_startup,"simulation":self.simulation,
            "startupModes":{
                "unity":mode(self.unity_startup,self.unity_startup_headless()),
                "vrchat":mode(self.startup,self.startup_headless())
            },
            "connected":self.connected(),"sourceProfile":self.source,
            "remote":self.port(),"receive":self.receive,"rx":self.rx,"tx":self.tx,
            "errors":[&self.discovery_error,&self.bundle_error,&self.catalog.errors.join(" · ")],
            "presets":self.catalog.presets.iter().enumerate().map(|(index,m)|json!({
                "name":m.name,"active":self.active.iter().any(|a|a.preset_index == Some(index))
            })).collect::<Vec<_>>(),
            "hasExpressions": self.has_menu(),
            "unity":self.unity.iter().map(|m|&m.name).collect::<Vec<_>>(),
            "log":monitor.then_some(&self.log),"held":self.held.keys().collect::<Vec<_>>(),
            "buttons":BUTTONS,"axes":AXES,"paused":self.paused,
            "eyeHeight":{
                "metres":height("/avatar/eyeheight"),
                "adjustable": self.access.eye_height_writable && scaling_allowed,
                "defaultMetres":default_height,
                "min":height("/avatar/eyeheightmin"),
                "max":height("/avatar/eyeheightmax")
            },
            "eyes":wire::EYES,"trackers":wire::TRACKERS
        })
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
