use crate::{
    lean::{self, Step},
    model::*,
    query::Access,
    wire::{self, AXES, BUTTONS, as_json},
};
use rosc::{OscMessage, OscType as Arg};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet, HashSet, VecDeque},
    net::UdpSocket,
    path::PathBuf,
    time::{Duration, Instant},
};

mod camera;
mod command;
mod connection;
mod flight;
mod gaze;
mod holds;
mod input;
pub(crate) mod links;
mod menu;
mod pose;
mod remote;
mod selection;
mod snapshot;
mod studio;
mod viewpoint;

/// A press is armed only after an up sample in the same foreground window.
#[derive(Default)]
struct Keys {
    previous: BTreeMap<u32, bool>,
    /// The key being tapped, how often so far, and when last.
    taps: Option<(u32, u8, Instant)>,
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
    posing: pose::Posing,
    flight: Option<flight::Flight>,
    viewpoint: viewpoint::Viewpoint,
    viewer: menu::Viewer,
    studio: studio::Studio,
    root: PathBuf,
    config: Config,
    socket: Option<UdpSocket>,
    rx_buffer: Vec<u8>,
    receive: u16,
    target: u16,
    source: u16,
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
    // Numbers as they were when the avatar loaded, for the reset buttons.
    initial: Params,
    preset_dir: PathBuf,
    catalog: Catalog,
    unity: Vec<Manifest>,
    products: Vec<Manifest>,
    product_error: String,
    active: Vec<Active>,
    conflicts: Vec<String>,
    generation: u64,
    keys: Keys,
    lean: Step,
    lean_offset: String,
    actions: BTreeMap<String, ActionState>,
    held: BTreeMap<String, Arg>,
    gaze: gaze::Gaze,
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
    // Switched off in the panel for this session, by profile name.
    disabled: BTreeSet<String>,
    gates: BTreeSet<String>,
    // The pose being made, while its page moves between two windows.
    pose_draft: Value,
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
        let mut engine = Engine {
            posing: pose::Posing::default(),
            pose_draft: Value::Null,
            flight: None,
            viewpoint: viewpoint::Viewpoint::default(),
            viewer: menu::Viewer::default(),
            studio: studio::Studio::default(),
            root,
            config,
            socket: None,
            rx_buffer: Vec::new(),
            receive: 0,
            target: 9000,
            source: 0,
            avatar: String::new(),
            avatar_epoch: 0,
            avatar_since: Instant::now(),
            query_avatar_known: false,
            observed: Params::new(),
            access: Access::default(),
            tree_revision: 0,
            params: Params::new(),
            initial: Params::new(),
            preset_dir,
            catalog: Catalog::default(),
            unity: vec![],
            products: vec![],
            product_error: String::new(),
            active: vec![],
            conflicts: vec![],
            generation: 0,
            keys: Keys::default(),
            lean: Step::default(),
            lean_offset: String::new(),
            actions: BTreeMap::new(),
            held: BTreeMap::new(),
            gaze: gaze::Gaze::default(),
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
            disabled: BTreeSet::new(),
            gates: BTreeSet::new(),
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
    /// The one VRChat profile this window controls, connected or not.
    pub fn active_profile(&self) -> u16 {
        self.config.active_profile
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

    /// The pages open in windows of their own, and where each was last.
    pub fn page_windows(&self) -> Vec<(String, Option<WindowPlace>)> {
        let places = &self.config.window_places;
        (self.config.page_windows.iter())
            .map(|page| (page.clone(), places.get(page).copied()))
            .collect()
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
        self.tick_viewpoint(now);
        self.tick_menu(now);
        self.tick_gaze(now);
        self.tick_pose(now);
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
        if self.ui_last.elapsed() > Duration::from_millis(1500) && !self.momentary().is_empty() {
            self.release_ui()
        }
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
    /// VRChat confirms the change with its own message, or ignores an avatar
    /// that is neither yours, a favorite nor recently used.
    pub(crate) fn wear(&mut self, id: &str) -> Res<()> {
        if !crate::model::avatar_id(id) || self.reload_target().is_none() {
            return Err("VRChat is not connected".into());
        }
        if self.avatar != id {
            self.release(false);
            self.send("/avatar/change", vec![Arg::String(id.into())])?;
        }
        Ok(())
    }
    pub(crate) fn reload_avatar(&mut self, expected: &str) -> Res<()> {
        if self.reload_target().is_none_or(|(id, _)| id != expected) {
            return Err("Current avatar unavailable or changed".into());
        }
        self.release(false);
        self.send("/avatar/change", vec![Arg::String(self.avatar.clone())])?;
        // Only a change reported by the game establishes a new wear time.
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
