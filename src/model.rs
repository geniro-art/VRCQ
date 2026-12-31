//! Data only. A profile cannot start programs, select a host or change application permissions.
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, HashSet};
use std::path::Path;
mod appearance;
mod catalog;
mod manifest;
mod shortcuts;
pub use appearance::*;
pub use catalog::*;
pub use manifest::*;
pub use shortcuts::{DefaultBinding, FocusKey, PoseKey};
pub type Params = BTreeMap<String, Value>;
pub type Res<T> = Result<T, String>;
pub const PREFIX: &str = "/avatar/parameters/";
pub(crate) const MANIFEST_PREFIX: &str = "VRCQ_M1_";
/// Profiles a product adds by itself, independent of the avatar's own manifest.
pub(crate) const PRODUCT_PREFIX: &str = "VRCQ_P1_";
pub(crate) const POSE_PREFIX: &str = "VRCQ_C1_";
pub(crate) const MAX_POSE_PARTS: usize = 32;
pub(crate) const MAX_MANIFEST_PARTS: usize = 8192;
pub const MAX_FILE: u64 = 512 * 1024;
/// The largest motion file, and a message from the window that carries one as Base64.
pub const MAX_MOTION: u64 = 32 * 1024 * 1024;
pub const MAX_MESSAGE: usize = 44 * 1024 * 1024;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Auto,
    Always,
    Off,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    pub mode: Mode,
    pub manifest: Manifest,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CameraPreview {
    pub edge: u16,
    pub fps: u8,
}
impl Default for CameraPreview {
    fn default() -> Self {
        Self { edge: 640, fps: 10 }
    }
}

/// Percentages of the normal speed of each camera handle.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CameraHandles {
    #[serde(rename = "move")]
    pub travel: u8,
    pub aim: u8,
    pub lift: u8,
}
impl Default for CameraHandles {
    fn default() -> Self {
        Self {
            travel: 100,
            aim: 100,
            lift: 100,
        }
    }
}

/// How the pose editor draws the body.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PoseFigure {
    #[default]
    Doll,
    Sticks,
}

fn missing(from: &[LaunchProfile], other: &[LaunchProfile]) -> Vec<u16> {
    from.iter()
        .map(|p| p.id)
        .filter(|id| !other.iter().any(|p| p.id == *id))
        .collect()
}
/// The old and new number when one profile changed nothing but its number.
pub(crate) fn renumbered(before: &[LaunchProfile], after: &[LaunchProfile]) -> Option<(u16, u16)> {
    match (&missing(before, after)[..], &missing(after, before)[..]) {
        ([old], [new]) => Some((*old, *new)),
        _ => None,
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Sidebar {
    pub collapsed: bool,
    pub width: u16,
    /// Branches and panels the user closed. They stay as left when pages change.
    pub folded: Vec<String>,
    // Older settings kept pages open in columns.
    #[serde(rename = "beside", skip_serializing)]
    _legacy_beside: serde::de::IgnoredAny,
    /// Column widths the user dragged. Older settings also name whole pages.
    pub widths: BTreeMap<String, u16>,
}
impl Sidebar {
    /// Two branches of the page list, then the panels of `foldTitle` in ui/sidebar.ts.
    /// `axes`, `body`, `joint`, `poseList` and `poseInspector` are gone, but saved settings can still name them.
    const FOLDS: [&str; 14] = [
        "avatars",
        "settings",
        "body",
        "joint",
        "axes",
        "trackers",
        "hands",
        "voice",
        "chat",
        "emotes",
        "vrcq",
        "custom",
        "poseList",
        "poseInspector",
    ];
    /// Columns inside the pose page. Keep in sync with `PANES` in ui/pose.ts.
    const PANES: [&str; 2] = ["poseList", "poseInspector"];
    /// Keep in sync with `navItems` in ui/sidebar.ts.
    const PAGES: [&str; 16] = [
        "expressions",
        "pose",
        "shapeKeys",
        "objects",
        "deck",
        "wardrobe",
        "vr",
        "parameters",
        "avatar",
        "camera",
        "user",
        "friends",
        "worlds",
        "general",
        "appearance",
        "advanced",
    ];
}
impl Default for Sidebar {
    fn default() -> Self {
        Self {
            collapsed: false,
            width: 168,
            folded: vec![],
            _legacy_beside: serde::de::IgnoredAny,
            widths: BTreeMap::new(),
        }
    }
}

/// Where a page's own window was, in physical pixels, and its size in logical ones.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WindowPlace {
    pub x: i32,
    pub y: i32,
    pub width: u16,
    pub height: u16,
    /// The user chose the size, so it no longer follows the content.
    pub sized: bool,
}
impl WindowPlace {
    fn valid(&self) -> bool {
        [self.x, self.y].iter().all(|n| n.abs() <= 100_000)
            && [self.width, self.height]
                .iter()
                .all(|n| (100..=8000).contains(n))
    }
}

/// A status color and message the user keeps to switch to later.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StatusPreset {
    pub status: String,
    pub message: String,
}
impl StatusPreset {
    pub const COLORS: [&str; 4] = ["join me", "active", "ask me", "busy"];
}

/// Local launch preferences only. Neither names nor imported manifests can
/// supply an executable, arguments or a network address.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct LaunchProfile {
    pub id: u16,
    pub name: String,
    pub desktop: bool,
}

impl LaunchProfile {
    pub const MAX_ID: u16 = (u16::MAX - 9001) / 2;

    pub fn ports(id: u16) -> (u16, u16) {
        let input = 9000 + id * 2;
        (input, input + 1)
    }

    pub fn arguments(&self) -> Vec<String> {
        let (input, output) = Self::ports(self.id);
        let mut args = vec![
            format!("--profile={}", self.id),
            format!("--osc={input}:127.0.0.1:{output}"),
        ];
        if self.desktop {
            args.push("--no-vr".into());
        }
        args
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Config {
    pub library: Vec<Entry>,
    #[serde(rename = "keyOverrides", skip_serializing_if = "BTreeMap::is_empty")]
    pub key_overrides: BTreeMap<String, String>,
    pub osc: bool,
    #[serde(rename = "launchProfiles")]
    pub launch_profiles: Vec<LaunchProfile>,
    /// A window controls one VRChat client at a time.
    #[serde(rename = "activeProfile")]
    pub active_profile: u16,
    /// Settings of the other profiles. The fields here belong to the active one.
    #[serde(rename = "profileSettings", skip_serializing_if = "BTreeMap::is_empty")]
    profile_settings: BTreeMap<u16, serde_json::Map<String, Value>>,
    // Older settings could control several clients at once.
    #[serde(rename = "oscTargets", skip_serializing)]
    legacy_targets: Option<Vec<u16>>,
    #[serde(rename = "streamOutput")]
    pub stream_output: bool,
    #[serde(rename = "pauseGimmicksWithCamera")]
    pub pause_gimmicks_with_camera: bool,
    #[serde(rename = "cameraPreview")]
    pub camera_preview: CameraPreview,
    #[serde(rename = "cameraHandles")]
    pub camera_handles: CameraHandles,
    #[serde(rename = "poseFigure")]
    pub pose_figure: PoseFigure,
    /// Parts of the 3D view on the pose page that the user turned off.
    #[serde(rename = "poseHidden")]
    pub pose_hidden: Vec<String>,
    // Older settings kept the height of the 3D view on the pose page.
    #[serde(rename = "poseSplit", skip_serializing)]
    _legacy_pose_split: serde::de::IgnoredAny,
    /// Keys that play an animation in the game.
    #[serde(rename = "poseKeys")]
    pub pose_keys: Vec<PoseKey>,
    pub sidebar: Sidebar,
    /// Pages open in small windows of their own.
    #[serde(rename = "pageWindows")]
    pub page_windows: Vec<String>,
    #[serde(rename = "windowPlaces")]
    pub window_places: BTreeMap<String, WindowPlace>,
    // Older settings chose pages to show beside the open one.
    #[serde(rename = "panels", skip_serializing)]
    _legacy_panels: serde::de::IgnoredAny,
    #[serde(rename = "statusPresets")]
    pub status_presets: Vec<StatusPreset>,
    #[serde(rename = "hotReload")]
    pub hot_reload: bool,
    pub mcp: bool,
    #[serde(rename = "mcpPort")]
    pub mcp_port: u16,
    // Old settings may enable multicast. Accept the field on read only.
    #[serde(rename = "mdns", skip_serializing)]
    _legacy_mdns: bool,
    pub input: bool,
    #[serde(rename = "focusKey")]
    pub focus_key: String,
    pub presets: bool,
    // Older settings had a separate switch for avatar-specific exports.
    #[serde(rename = "unity", skip_serializing)]
    _legacy_unity: bool,
    #[serde(rename = "startupHeadless")]
    pub startup_headless: bool,
    // Older settings used startupHeadless for both launch sources.
    #[serde(
        rename = "unityStartupHeadless",
        skip_serializing_if = "Option::is_none"
    )]
    pub unity_startup_headless: Option<bool>,
    pub locale: String,
    #[serde(rename = "dark", skip_serializing)]
    legacy_dark: Option<bool>,
    pub appearance: Appearance,
    pub port: u16,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            library: vec![],
            key_overrides: BTreeMap::new(),
            osc: true,
            launch_profiles: vec![LaunchProfile::default()],
            active_profile: 0,
            profile_settings: BTreeMap::new(),
            legacy_targets: None,
            stream_output: true,
            pause_gimmicks_with_camera: true,
            camera_preview: CameraPreview::default(),
            camera_handles: CameraHandles::default(),
            pose_figure: PoseFigure::default(),
            pose_hidden: vec![],
            _legacy_pose_split: serde::de::IgnoredAny,
            pose_keys: vec![],
            sidebar: Sidebar::default(),
            page_windows: vec![],
            window_places: BTreeMap::new(),
            _legacy_panels: serde::de::IgnoredAny,
            status_presets: vec![],
            hot_reload: false,
            mcp: false,
            mcp_port: 9231,
            _legacy_mdns: false,
            input: true,
            focus_key: "Ctrl+Shift+Q".into(),
            presets: true,
            _legacy_unity: false,
            startup_headless: false,
            unity_startup_headless: None,
            locale: String::new(),
            legacy_dark: None,
            appearance: Appearance::default(),
            port: 0,
        }
    }
}
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Active {
    pub source: String,
    #[serde(skip)]
    pub preset_index: Option<usize>,
    pub control: Control,
    pub bindings: Option<Bindings>,
    pub armed: bool,
    pub profile: String,
    /// The profile's own conditions for physical input are met.
    #[serde(skip)]
    pub open: bool,
    #[serde(skip)]
    pub sidestep: Option<Sidestep>,
}
impl Config {
    /// Keep in sync with `overlays` in ui/pose.ts.
    const POSE_OVERLAYS: [&str; 6] = ["joints", "eyes", "held", "view", "walk", "grid"];
    /// Keep in sync with `Locale` in ui/types.d.ts.
    pub const LANGUAGES: [&str; 6] = ["ja", "en", "ko", "zh", "es", "pt"];

    // A different release can have additional or legacy fields. Preserve them
    // when the standalone installer changes only the display language.
    pub fn set_language(root: &Path, language: &str) -> Res<()> {
        if !Self::LANGUAGES.contains(&language) {
            return Err("Unknown language".into());
        }
        let path = root.join("settings.json");
        let mut settings: serde_json::Map<String, Value> =
            if path.try_exists().map_err(|e| e.to_string())? {
                read(&path, MAX_FILE * 4)?
            } else {
                Default::default()
            };
        if settings.get("locale").and_then(Value::as_str) == Some(language) {
            return Ok(());
        }
        settings.insert("locale".into(), language.into());
        write_json(root, "settings.json", &settings, MAX_FILE * 4)
    }

    pub fn load(root: &Path) -> Res<Self> {
        let path = root.join("settings.json");
        if !path.try_exists().map_err(|e| e.to_string())? {
            return Ok(Self::default());
        }
        let mut s: Self = read(&path, MAX_FILE * 4)?;
        if let Some(dark) = s.legacy_dark.take() {
            s.appearance.theme = if dark {
                ThemeMode::Dark
            } else {
                ThemeMode::Light
            };
        }
        if let Some(first) = s.legacy_targets.take().and_then(|ids| ids.first().copied()) {
            s.active_profile = first;
        }
        // The connection was a page before it became a panel.
        s.sidebar.widths.remove("vrchat");
        s.check()?;
        Ok(s)
    }
    fn check(&self) -> Res<()> {
        FocusKey::parse(&self.focus_key)?;
        PoseKey::check(&self.pose_keys)?;
        let mut ids = HashSet::new();
        if self.launch_profiles.is_empty()
            || self.launch_profiles.len() > 32
            || self.launch_profiles.iter().any(|p| {
                p.id > LaunchProfile::MAX_ID
                    || !ids.insert(p.id)
                    || p.name.chars().count() > 40
                    || p.name.chars().any(char::is_control)
            })
        {
            return Err("Invalid or duplicate VRChat profile".into());
        }
        if !ids.contains(&self.active_profile) {
            return Err("Unknown VRChat profile".into());
        }
        if self.port != 0
            && self.launch_profiles.iter().any(|p| {
                let (tx, rx) = LaunchProfile::ports(p.id);
                p.id != 0 && (self.port == rx || self.port == tx)
            })
        {
            return Err("This port is assigned to another VRChat profile".into());
        }
        if !matches!(self.camera_preview.edge, 640 | 960 | 1280 | 1920)
            || !matches!(self.camera_preview.fps, 5 | 10 | 15 | 30)
        {
            return Err("Unsupported preview size or frame rate".into());
        }
        let CameraHandles { travel, aim, lift } = self.camera_handles;
        if ![travel, aim, lift].iter().all(|v| (10..=200).contains(v)) {
            return Err("Use a camera sensitivity of 10–200%".into());
        }
        let known = |page: &String| Sidebar::PAGES.contains(&page.as_str());
        let mut open = HashSet::new();
        if !(self.page_windows.iter()).all(|page| known(page) && open.insert(page))
            || !self.window_places.keys().all(known)
            || !self.window_places.values().all(WindowPlace::valid)
        {
            return Err("Invalid page window".into());
        }
        if !(140..=320).contains(&self.sidebar.width)
            || self.sidebar.widths.iter().any(|(page, width)| {
                !(Sidebar::PAGES.iter().chain(&Sidebar::PANES)).any(|name| name == page)
                    || !(40..=8000).contains(width)
            })
            || self.sidebar.folded.len() > Sidebar::FOLDS.len()
            || self
                .sidebar
                .folded
                .iter()
                .any(|name| !Sidebar::FOLDS.contains(&name.as_str()))
        {
            return Err("Unsupported sidebar layout".into());
        }
        let mut hidden = HashSet::new();
        if (self.pose_hidden.iter())
            .any(|name| !Self::POSE_OVERLAYS.contains(&name.as_str()) || !hidden.insert(name))
        {
            return Err("Unknown part of the pose view".into());
        }
        if self.status_presets.len() > 24
            || self.status_presets.iter().any(|preset| {
                !StatusPreset::COLORS.contains(&preset.status.as_str())
                    || preset.message.chars().count() > 32
            })
        {
            return Err("Invalid status preset".into());
        }
        let accent = &self.appearance.accent;
        let valid_hex = accent
            .strip_prefix('#')
            .is_some_and(|rgb| rgb.len() == 6 && rgb.bytes().all(|c| c.is_ascii_hexdigit()));
        if !accent.is_empty() && accent != "gaming" && !valid_hex {
            return Err("Expected #RRGGBB, gaming or an empty accent color".into());
        }
        if self
            .key_overrides
            .iter()
            .any(|(id, key)| id.is_empty() || (!key.is_empty() && chord(key).is_none()))
        {
            return Err("Invalid local shortcut".into());
        }
        if self.library.len() > 64 {
            return Err("Library limit reached".into());
        }
        for e in &self.library {
            e.manifest.check()?;
        }
        if !self.locale.is_empty() && !Self::LANGUAGES.contains(&self.locale.as_str()) {
            return Err("Unknown language".into());
        }
        if self.port != 0 && self.port < 1024 {
            return Err("Use port 1024–65535, or 0 for Auto".into());
        }
        if self.mcp_port < 1024 {
            return Err("Use MCP port 1024–65535".into());
        }
        Ok(())
    }
    /// Everything a profile keeps for itself. The rest exists once per window:
    /// language, sidebar, ports, MCP, the window shortcut and automatic startup.
    const OWN: [&str; 12] = [
        "library",
        "keyOverrides",
        "poseKeys",
        "streamOutput",
        "pauseGimmicksWithCamera",
        "cameraPreview",
        "cameraHandles",
        "statusPresets",
        "hotReload",
        "input",
        "presets",
        "appearance",
    ];

    /// Stores the settings of the profile in use and brings back those of `id`.
    /// A profile used for the first time starts from the current settings.
    pub fn activate(&mut self, id: u16) -> Res<()> {
        if id == self.active_profile {
            return Ok(());
        }
        let mut others = std::mem::take(&mut self.profile_settings);
        let Value::Object(mut all) = serde_json::to_value(&*self).map_err(|e| e.to_string())?
        else {
            return Err("Invalid settings".into());
        };
        let own = Self::OWN
            .iter()
            .filter_map(|key| Some(((*key).to_owned(), all.get(*key)?.clone())))
            .collect();
        others.insert(self.active_profile, own);
        if let Some(saved) = others.remove(&id) {
            // A field missing here had its default value.
            for key in Self::OWN {
                all.remove(key);
            }
            all.extend(saved);
        }
        *self = serde_json::from_value(Value::Object(all)).map_err(|e| e.to_string())?;
        self.active_profile = id;
        self.profile_settings = others;
        Ok(())
    }

    /// Replaces the launch profiles. One that only changed its number keeps its
    /// settings, and those of a removed one are dropped.
    pub fn set_profiles(&mut self, next: Vec<LaunchProfile>) -> Res<()> {
        let removed = missing(&self.launch_profiles, &next);
        let moved = renumbered(&self.launch_profiles, &next);
        self.launch_profiles = next;
        if let Some((old, new)) = moved {
            if self.active_profile == old {
                self.active_profile = new;
            } else if let Some(own) = self.profile_settings.remove(&old) {
                self.profile_settings.insert(new, own);
            }
        } else if removed.contains(&self.active_profile)
            && let Some(first) = self.launch_profiles.first().map(|p| p.id)
        {
            self.activate(first)?;
            self.osc = false;
        }
        self.profile_settings.retain(|id, _| !removed.contains(id));
        Ok(())
    }

    pub fn save(&self, root: &Path) -> Res<()> {
        self.check()?;
        write_json(root, "settings.json", self, MAX_FILE * 4)
    }
    /// Manual overrides win per address. Other modules keep working.
    pub fn select(
        &self,
        avatar: &str,
        params: &Params,
        unity: &[Manifest],
        catalog: &Catalog,
    ) -> (Vec<Active>, Vec<String>) {
        let presets = &catalog.presets;
        let mut out = Vec::new();
        let mut seen = HashSet::new();
        let mut conflicts = vec![];
        let mut include = |m: &Manifest, source: &str, preset_index: Option<usize>| {
            let matches_input = m.matches_input(avatar, params);
            let open = matches_input && m.accepts_input(params);
            let sidecar = preset_index.and_then(|i| catalog.bindings.get(&i));
            for c in &m.controls {
                let value = params.get(c.parameter());
                if c.optional && !value.is_some_and(Value::is_boolean) {
                    continue;
                }
                if !seen.insert(c.address.clone()) {
                    conflicts.push(c.address.clone());
                    continue;
                }
                if out.len() == 256 {
                    conflicts.push("256 controls maximum".into());
                    break;
                }
                // A profile match alone does not prove the current avatar
                // has this particular hold/toggle parameter. Keep the panel.
                let (mut control, bindings) = self.resolve(m, c, sidecar, |_| {});
                let ready = met(&c.when, params);
                let armed = ready
                    && bindings.as_ref().is_none_or(|b| {
                        open && b.available(params) && value.is_some_and(Value::is_i64)
                    });
                if !control.key.is_empty()
                    && (!open || !ready || !value.is_some_and(Value::is_boolean))
                {
                    control.key.clear();
                }
                out.push(Active {
                    source: format!("{source} · {}", m.name),
                    preset_index,
                    control,
                    bindings,
                    armed,
                    profile: m.name.clone(),
                    open,
                    sidestep: m.sidestep.clone().filter(|s| s.left == c.parameter()),
                });
            }
        };
        for e in self.library.iter().rev().filter(|x| x.mode == Mode::Always) {
            include(&e.manifest, "Manual", None)
        }
        if self.presets {
            for m in unity {
                let preset = presets.iter().position(|p| p == m);
                include(m, "Unity", preset)
            }
        }
        for by_id in [true, false] {
            for e in self
                .library
                .iter()
                .rev()
                .filter(|e| e.mode == Mode::Auto && e.manifest.avatar.is_empty() != by_id)
            {
                if e.manifest.matches(avatar, params) {
                    include(&e.manifest, "Auto", None)
                }
            }
        }
        if self.presets {
            for by_id in [true, false] {
                for (index, m) in presets.iter().enumerate() {
                    if m.avatar.is_empty() != by_id
                        && m.preset_matches(avatar, params)
                        && !unity.contains(m)
                        && !self.library.iter().any(|entry| &entry.manifest == m)
                    {
                        include(m, "Preset", Some(index))
                    }
                }
            }
        }
        (out, conflicts)
    }
}
fn read<T: serde::de::DeserializeOwned>(path: &Path, limit: u64) -> Res<T> {
    use std::io::Read;
    let mut data = Vec::new();
    std::fs::File::open(path)
        .and_then(|f| f.take(limit + 1).read_to_end(&mut data))
        .map_err(|e| e.to_string())?;
    if data.len() as u64 > limit {
        return Err("File too large".into());
    }
    serde_json::from_slice(data.strip_prefix(&[239, 187, 191]).unwrap_or(&data))
        .map_err(|e| e.to_string())
}
pub fn write_json(root: &Path, name: &str, v: &impl Serialize, limit: u64) -> Res<()> {
    let bytes = serde_json::to_vec_pretty(v).map_err(|e| e.to_string())?;
    if bytes.len() as u64 > limit {
        return Err("File too large".into());
    }
    write_file(root, name, &bytes)
}

/// Replaces a file only once all of it is written.
pub fn write_file(root: &Path, name: &str, bytes: &[u8]) -> Res<()> {
    use std::fs;
    fs::create_dir_all(root).map_err(|e| e.to_string())?;
    let tmp = root.join(format!("{name}.tmp"));
    fs::write(&tmp, bytes)
        .and_then(|_| fs::rename(tmp, root.join(name)))
        .map_err(|e| e.to_string())
}
