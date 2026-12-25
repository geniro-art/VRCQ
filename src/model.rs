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
pub(crate) use shortcuts::shortcut_code;
pub use shortcuts::{DefaultBinding, FocusKey};
pub type Params = BTreeMap<String, Value>;
pub type Res<T> = Result<T, String>;
pub const PREFIX: &str = "/avatar/parameters/";
pub(crate) const MANIFEST_PREFIX: &str = "VRCQ_M1_";
/// Profiles a product adds by itself, independent of the avatar's own manifest.
pub(crate) const PRODUCT_PREFIX: &str = "VRCQ_P1_";
pub(crate) const MAX_MANIFEST_PARTS: usize = 256;
pub const MAX_FILE: u64 = 512 * 1024;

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
    #[serde(rename = "oscTargets")]
    pub osc_targets: Vec<u16>,
    #[serde(rename = "streamOutput")]
    pub stream_output: bool,
    #[serde(rename = "pauseGimmicksWithCamera")]
    pub pause_gimmicks_with_camera: bool,
    #[serde(rename = "cameraPreview")]
    pub camera_preview: CameraPreview,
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
            osc_targets: vec![0],
            stream_output: true,
            pause_gimmicks_with_camera: true,
            camera_preview: CameraPreview::default(),
            hot_reload: false,
            mcp: false,
            mcp_port: 9231,
            _legacy_mdns: false,
            input: false,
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
        s.check()?;
        Ok(s)
    }
    fn check(&self) -> Res<()> {
        FocusKey::parse(&self.focus_key)?;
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
        if self.osc_targets.is_empty() || self.osc_targets.iter().any(|id| !ids.remove(id)) {
            return Err("Unknown or duplicate VRChat destination".into());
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
            .any(|(id, key)| id.is_empty() || (!key.is_empty() && shortcut_code(key).is_none()))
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
                if c.optional
                    && !params
                        .get(&c.address[PREFIX.len()..])
                        .is_some_and(Value::is_boolean)
                {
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
                        open && b.available(params)
                            && params
                                .get(&c.address[PREFIX.len()..])
                                .is_some_and(Value::is_i64)
                    });
                if !control.key.is_empty()
                    && (!open
                        || !ready
                        || !params
                            .get(&c.address[PREFIX.len()..])
                            .is_some_and(Value::is_boolean))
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
                    sidestep: m
                        .sidestep
                        .clone()
                        .filter(|s| s.left == c.address[PREFIX.len()..]),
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
    use std::fs;
    let bytes = serde_json::to_vec_pretty(v).map_err(|e| e.to_string())?;
    if bytes.len() as u64 > limit {
        return Err("File too large".into());
    }
    fs::create_dir_all(root).map_err(|e| e.to_string())?;
    let tmp = root.join(format!("{name}.tmp"));
    fs::write(&tmp, bytes)
        .and_then(|_| fs::rename(tmp, root.join(name)))
        .map_err(|e| e.to_string())
}
