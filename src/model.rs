//! Data only. A profile cannot start programs, select a host or change application permissions.
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, HashSet};
use std::path::Path;
mod shortcuts;
pub(crate) use shortcuts::shortcut_code;
pub use shortcuts::{DefaultBinding, FocusKey};
pub type Params = BTreeMap<String, Value>;
pub type Res<T> = Result<T, String>;
pub const PREFIX: &str = "/avatar/parameters/";
pub(crate) const MANIFEST_PREFIX: &str = "VRCQ_M1_";
pub(crate) const MAX_MANIFEST_PARTS: usize = 256;
pub const MAX_FILE: u64 = 512 * 1024;

pub fn avatar_id(s: &str) -> bool {
    let Some(s) = s.strip_prefix("avtr_") else {
        return false;
    };
    s.len() == 36
        && s.bytes().enumerate().all(|(i, b)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                b == b'-'
            } else {
                b.is_ascii_hexdigit()
            }
        })
}
pub fn param(s: &str) -> bool {
    !s.trim().is_empty()
        && s.len() <= 240
        && !s.starts_with(MANIFEST_PREFIX)
        && !s.starts_with('/')
        && !s.chars().any(|c| c.is_control() || "*?[]{}#,".contains(c))
}
pub fn key_code(key: &str) -> Option<u16> {
    match key {
        "MouseLeft" => Some(1),
        "MouseRight" => Some(2),
        "MouseMiddle" => Some(4),
        "Mouse4" => Some(5),
        "Mouse5" => Some(6),
        "Alt" => Some(0x12),
        "Space" => Some(32),
        "Q" | "E" => Some(u16::from(key.as_bytes()[0])),
        "Digit1" | "Digit2" | "Digit3" => Some(u16::from(key.as_bytes()[5])),
        s => s
            .strip_prefix('F')?
            .parse::<u16>()
            .ok()
            .filter(|i| (1..=12).contains(i) && s == format!("F{i}"))
            .map(|i| 111 + i),
    }
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Hold,
    Toggle,
    Int,
    Float,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Control {
    pub label: String,
    pub kind: Kind,
    pub address: String,
    #[serde(default)]
    pub key: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub optional: bool,
    #[serde(default)]
    pub min: f32,
    #[serde(default = "one")]
    pub max: f32,
}
fn one() -> f32 {
    1.
}
// Keep the same desktop-only gate for unified and legacy profiles.
pub fn longrun_address(address: &str) -> bool {
    matches!(
        address.strip_prefix(PREFIX),
        Some(
            "LR_Desktop"
                | "LR_SelectRifle"
                | "LR_SelectRevolver"
                | "LR_Holster"
                | "LR_LeanLeft"
                | "LR_LeanRight"
                | "LR_LeanOffset"
                | "LR_ScopeZoom"
                | "LR_ZeroDown"
                | "LR_ZeroUp"
        )
    )
}
impl Control {
    pub(crate) fn accepts(&self, value: &Value) -> bool {
        match self.kind {
            Kind::Hold | Kind::Toggle => value.is_boolean(),
            Kind::Int => value.is_i64(),
            Kind::Float => value.is_f64(),
        }
    }

    pub fn check(&self) -> Res<()> {
        if self.label.trim().is_empty() || self.label.chars().count() > 64 {
            return Err("Invalid control label".into());
        }
        if !self.address.strip_prefix(PREFIX).is_some_and(param) {
            return Err("Expected a single /avatar/parameters/… address".into());
        }
        if !self.key.is_empty()
            && (key_code(&self.key).is_none() || !matches!(self.kind, Kind::Hold | Kind::Toggle))
        {
            return Err("Unsupported key or type".into());
        }
        if matches!(self.kind, Kind::Int | Kind::Float)
            && !(self.min.is_finite()
                && self.max.is_finite()
                && self.min < self.max
                && self.min >= -1e6
                && self.max <= 1e6
                && (self.kind != Kind::Int || (self.max.fract() == 0. && self.min.fract() == 0.)))
        {
            return Err("Invalid slider range".into());
        }
        Ok(())
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub version: u32,
    pub name: String,
    #[serde(default)]
    pub avatar: String,
    #[serde(default)]
    pub requires: Vec<String>,
    pub controls: Vec<Control>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub bindings: BTreeMap<String, DefaultBinding>,
}
impl Manifest {
    pub fn check(&self) -> Res<()> {
        if self.version != 1 {
            return Err("Expected VRCQ version 1".into());
        }
        if self.name.trim().is_empty() || self.name.chars().count() > 64 {
            return Err("Invalid manifest name".into());
        }
        if !self.avatar.is_empty() && !avatar_id(&self.avatar) {
            return Err("Invalid avatar ID".into());
        }
        if self.requires.len() > 64 || !self.requires.iter().all(|x| param(x)) {
            return Err("Invalid parameter list".into());
        }
        if !(1..=64).contains(&self.controls.len()) {
            return Err("Use 1–64 controls per manifest".into());
        }
        let mut addresses = HashSet::new();
        for c in &self.controls {
            c.check()?;
            if !addresses.insert(&c.address) {
                return Err(format!("Duplicate address: {}", c.address));
            }
        }
        self.check_bindings()
    }
    pub fn matches(&self, avatar: &str, params: &Params) -> bool {
        if !self.avatar.is_empty() {
            return self.avatar == avatar;
        }
        self.requires.iter().all(|x| params.contains_key(x))
    }
    // Panel entries can be pinned or selected by avatar ID alone. Physical
    // shortcuts must satisfy every declared condition of this profile.
    pub(crate) fn matches_input(&self, avatar: &str, params: &Params) -> bool {
        (self.avatar.is_empty() || self.avatar == avatar)
            && self.requires.iter().all(|p| params.contains_key(p))
    }
    // A bundled profile must positively identify the avatar. Check control
    // types when the client advertises them, including write-only controls.
    fn preset_matches(&self, avatar: &str, params: &Params) -> bool {
        self.matches_input(avatar, params)
            && self.controls.iter().all(|c| {
                c.optional
                    || params
                        .get(&c.address[PREFIX.len()..])
                        .is_none_or(|v| c.accepts(v))
            })
    }
}

/// A modifier or a single pulse on an integer parameter.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Binding {
    pub label: String,
    pub key: String,
    pub value: i32,
    pub modified: Option<i32>,
}
impl Binding {
    pub fn key_code(&self) -> Option<u16> {
        shortcut_code(&self.key)
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Bindings {
    pub when: String,
    pub enabled: Vec<i32>,
    pub rest: i32,
    pub modifier: Binding,
    pub pulses: Vec<Binding>,
}
impl Bindings {
    pub fn keys(&self) -> impl Iterator<Item = &Binding> {
        std::iter::once(&self.modifier).chain(&self.pulses)
    }
    fn validate(&self, manifest: &Manifest, control: &Control) -> Res<()> {
        let in_range = |value: i32| (control.min..=control.max).contains(&(value as f32));
        let mut seen = HashSet::new();
        let mut pulses = HashSet::new();
        if control.kind != Kind::Int
            || self.pulses.iter().any(|b| !pulses.insert(b.value))
            || !manifest.requires.contains(&self.when)
            || self.when == control.address[PREFIX.len()..]
            || !(1..=32).contains(&self.enabled.len())
            || !(1..=8).contains(&self.pulses.len())
            || !in_range(0)
            || !in_range(self.rest)
            || self.modifier.modified.is_some()
            || self.keys().any(|b| {
                b.label.trim().is_empty()
                    || b.label.chars().count() > 64
                    || (b.key != "T" && key_code(&b.key).is_none())
                    || !seen.insert(&b.key)
                    || !in_range(b.value)
                    || b.modified.is_some_and(|v| !in_range(v))
            })
        {
            return Err("Invalid integer shortcuts".into());
        }
        Ok(())
    }
    pub fn available(&self, params: &Params) -> bool {
        params
            .get(&self.when)
            .and_then(Value::as_i64)
            .is_some_and(|v| self.enabled.iter().any(|&n| i64::from(n) == v))
            && params.get("VRMode").is_none_or(|v| v == 0)
    }
}

/// Read only the portable catalog distributed alongside the executable.
/// A broken profile must not prevent unrelated profiles from working.
#[derive(Default)]
pub struct Catalog {
    pub presets: Vec<Manifest>,
    pub bindings: BTreeMap<usize, Bindings>,
    pub errors: Vec<String>,
}
impl Catalog {
    pub fn load(dir: &Path) -> Self {
        let mut catalog = Self::default();
        if let Err(e) = catalog.scan(dir) {
            catalog.errors.push(format!("Manifests: {e}"));
        }
        catalog
    }
    // Updating a ZIP in place can leave the former companion files beside
    // the combined profile. Old Unity exports can contain those controls too.
    // Do not rewrite the user's files or suppress a different custom profile.
    pub(crate) fn prefer_unified_longrun(&mut self, unity: &mut Vec<Manifest>) {
        let Some(full) = unity
            .iter()
            .chain(&self.presets)
            .find(|m| {
                m.name == "longrun"
                    && m.avatar.is_empty()
                    && matches!(
                        m.bindings.get("LR_Desktop"),
                        Some(DefaultBinding::Integer(_))
                    )
            })
            .cloned()
        else {
            return;
        };
        let superseded = |m: &Manifest| {
            m.avatar.is_empty()
                && m.bindings.is_empty()
                && matches!(
                    m.name.as_str(),
                    "longrun controls" | "longrun scope" | "longrun"
                )
                && m.controls.iter().all(|c| {
                    longrun_address(&c.address)
                        && full
                            .controls
                            .iter()
                            .any(|new| new.address == c.address && new.kind == c.kind)
                        && match full.bindings.get(&c.address[PREFIX.len()..]) {
                            Some(DefaultBinding::Key(k)) => k == &c.key,
                            Some(DefaultBinding::Integer(_)) => m.name == "longrun",
                            None => false,
                        }
                })
        };
        unity.retain(|m| !superseded(m));
        let mut sidecars = std::mem::take(&mut self.bindings);
        for (index, m) in std::mem::take(&mut self.presets).into_iter().enumerate() {
            if !superseded(&m) {
                if let Some(b) = sidecars.remove(&index) {
                    self.bindings.insert(self.presets.len(), b);
                }
                self.presets.push(m);
            }
        }
    }

    fn scan(&mut self, dir: &Path) -> std::io::Result<()> {
        if !dir.try_exists()? || dir.is_symlink() {
            return Ok(());
        }
        let mut paths = vec![];
        for entry in std::fs::read_dir(dir)? {
            let entry = entry?;
            if entry.file_type()?.is_file()
                && entry.file_name().to_string_lossy().ends_with(".vrcq.json")
            {
                paths.push(entry.path());
            }
        }
        paths.sort();
        if paths.len() > 64 {
            self.errors.push("Manifests: 64 profiles maximum".into());
        }
        for path in paths.into_iter().take(64) {
            let profile = read::<Manifest>(&path, MAX_FILE).and_then(|m| {
                m.check()?;
                if m.avatar.is_empty() && m.requires.is_empty() {
                    return Err("Missing requires or avatar".into());
                }
                Ok(m)
            });
            match profile {
                Ok(m) => {
                    let file = path.with_extension("").with_extension("bindings.json");
                    // Inline defaults supersede a sidecar left behind by an upgrade.
                    if m.bindings.is_empty() && file.is_file() && !file.is_symlink() {
                        match read::<Bindings>(&file, MAX_FILE).and_then(|b| {
                            if m.controls.len() != 1 {
                                return Err("Expected one integer control for a sidecar".into());
                            }
                            b.validate(&m, &m.controls[0])?;
                            Ok(b)
                        }) {
                            Ok(b) => {
                                self.bindings.insert(self.presets.len(), b);
                            }
                            Err(e) => {
                                self.errors.push(format!("{}: {e}", m.name));
                                continue;
                            }
                        }
                    }
                    self.presets.push(m)
                }
                Err(e) => self.errors.push(format!(
                    "{}: {e}",
                    path.file_name().unwrap().to_string_lossy()
                )),
            }
        }
        Ok(())
    }
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Bundle {
    version: u32,
    avatar: String,
    manifests: Vec<Manifest>,
}
pub fn load_bundle(root: &Path, id: &str) -> Res<Vec<Manifest>> {
    if !avatar_id(id) {
        return Ok(vec![]);
    }
    let path = root.join("Avatars").join(format!("{id}.json"));
    if !path.try_exists().map_err(|e| e.to_string())? {
        return Ok(vec![]);
    }
    let bundle: Bundle = read(&path, MAX_FILE)?;
    if bundle.version != 1 || bundle.avatar != id {
        return Err("Invalid Unity bundle".into());
    }
    check_manifests(&bundle.manifests, id)?;
    Ok(bundle.manifests)
}

pub(crate) fn check_manifests(manifests: &[Manifest], id: &str) -> Res<()> {
    if manifests.len() > 64 {
        return Err("Too many avatar manifests".into());
    }
    for m in manifests {
        m.check()?;
        if !m.avatar.is_empty() && m.avatar != id {
            return Err("Avatar mismatch".into());
        }
    }
    Ok(())
}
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

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeMode {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Palette {
    #[default]
    Vrcq,
    Neon,
    Classic,
    Catppuccin,
    Everforest,
    Gruvbox,
    Kanagawa,
    RosePine,
    Solarized,
    TokyoNight,
    Mono,
    HighContrast,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Style {
    #[default]
    Default,
    Sharp,
    Round,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Effect {
    None,
    #[default]
    LiquidGlass,
    Glass,
    Mica,
    Transparent,
    Wave,
    Crt,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Appearance {
    pub theme: ThemeMode,
    /// Saved as `colors` by earlier versions.
    #[serde(alias = "colors")]
    pub palette: Palette,
    /// `#rrggbb`, or `gaming` to cycle through the hues. An empty value follows
    /// the selected palette in both light and dark modes.
    pub accent: String,
    pub style: Style,
    pub effects: Effect,
}

impl Appearance {
    pub fn set(&mut self, key: &str, value: &Value) -> Res<()> {
        match key {
            "theme" => {
                self.theme = serde_json::from_value(value.clone()).map_err(|_| "Unknown theme")?
            }
            "palette" => {
                self.palette =
                    serde_json::from_value(value.clone()).map_err(|_| "Unknown palette")?
            }
            "accent" => {
                self.accent = value
                    .as_str()
                    .ok_or("Expected a color")?
                    .to_ascii_lowercase()
            }
            "style" => {
                self.style = serde_json::from_value(value.clone()).map_err(|_| "Unknown style")?
            }
            "effects" => {
                self.effects =
                    serde_json::from_value(value.clone()).map_err(|_| "Unknown effect")?
            }
            _ => return Err("Unknown appearance setting".into()),
        }
        Ok(())
    }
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
    pub longrun: bool,
}
impl Config {
    // A different release can have additional or legacy fields. Preserve them
    // when the standalone installer changes only the display language.
    pub fn set_language(root: &Path, language: &str) -> Res<()> {
        if !matches!(language, "ja" | "en") {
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
        if !matches!(self.locale.as_str(), "" | "en" | "ja") {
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
                let armed = bindings.as_ref().is_none_or(|b| {
                    matches_input
                        && b.available(params)
                        && params
                            .get(&c.address[PREFIX.len()..])
                            .is_some_and(Value::is_i64)
                });
                if !control.key.is_empty()
                    && (!matches_input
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
                    longrun: longrun_address(&c.address),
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
