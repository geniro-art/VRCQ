//! The portable `.vrcq.json` format: controls, conditions and shortcuts.
use super::*;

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
/// Names that carry profiles. They are never controls.
pub(crate) fn metadata(s: &str) -> bool {
    s.starts_with(MANIFEST_PREFIX) || s.starts_with(PRODUCT_PREFIX) || s.starts_with(POSE_PREFIX)
}
pub fn param(s: &str) -> bool {
    !s.trim().is_empty()
        && s.len() <= 240
        && !metadata(s)
        && !s.starts_with('/')
        && !s.chars().any(|c| c.is_control() || "*?[]{}#,".contains(c))
}
/// The index in the 16 x 16 table is the Windows virtual-key code. Manifests
/// can also use VK_XX for any key, including OEM codes with no portable name.
pub fn key_code(key: &str) -> Option<u16> {
    static NAMES: std::sync::LazyLock<BTreeMap<&str, u16>> = std::sync::LazyLock::new(|| {
        include_str!("virtual-keys.txt")
            .split_ascii_whitespace()
            .enumerate()
            .filter(|(_, name)| *name != "-")
            .map(|(code, name)| (name, code as u16))
            .collect()
    });
    if let Some(hex) = key.strip_prefix("VK_") {
        if hex.len() != 2 || !hex.bytes().all(|b| matches!(b, b'0'..=b'9' | b'A'..=b'F')) {
            return None;
        }
        return u16::from_str_radix(hex, 16)
            .ok()
            .filter(|c| (1..=254).contains(c));
    }
    NAMES.get(key).copied()
}
/// A key with optional modifiers, such as `Ctrl+Shift+F`. The modifiers are
/// bits above the 16-bit key code. Only local settings can hold one.
pub fn chord(input: &str) -> Option<u32> {
    let mut rest = input;
    let mut modifiers = 0;
    for (bit, name) in ["Ctrl+", "Shift+", "Alt+"].into_iter().enumerate() {
        if let Some(next) = rest.strip_prefix(name) {
            rest = next;
            modifiers |= 1 << (16 + bit);
        }
    }
    let code = key_code(rest)?;
    let modifier = matches!(code, 0x10..=0x12 | 0xA0..=0xA5);
    (modifiers == 0 || !modifier).then_some(modifiers | u32::from(code))
}
/// Accepted values of a reported parameter. A bool counts as 0 or 1.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(untagged)]
pub enum Condition {
    Values(Vec<i32>),
    Range(Limits),
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Limits {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max: Option<i32>,
}
pub type Conditions = BTreeMap<String, Condition>;

impl Condition {
    fn accepts(&self, value: &Value) -> bool {
        let Some(n) = value
            .as_f64()
            .or_else(|| value.as_bool().map(|b| f64::from(u8::from(b))))
        else {
            return false;
        };
        match self {
            Self::Values(values) => values.iter().any(|&v| f64::from(v) == n),
            Self::Range(r) => {
                r.min.is_none_or(|v| n >= f64::from(v)) && r.max.is_none_or(|v| n <= f64::from(v))
            }
        }
    }
}
/// A parameter the avatar has not reported never meets a condition.
pub(crate) fn met(conditions: &Conditions, params: &Params) -> bool {
    conditions
        .iter()
        .all(|(name, c)| params.get(name).is_some_and(|v| c.accepts(v)))
}
fn check_conditions(conditions: &Conditions) -> Res<()> {
    let valid = |c: &Condition| match c {
        Condition::Values(v) => (1..=32).contains(&v.len()),
        Condition::Range(r) => match (r.min, r.max) {
            (None, None) => false,
            (Some(min), Some(max)) => min <= max,
            _ => true,
        },
    };
    if conditions.len() > 16 || !conditions.iter().all(|(p, c)| param(p) && valid(c)) {
        return Err("Invalid conditions".into());
    }
    Ok(())
}

/// A short, bounded step to the side while a hold is down. The avatar uses the
/// offset, a fraction of `range`, to keep its feet planted.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Sidestep {
    pub left: String,
    pub right: String,
    pub offset: String,
    /// Metres represented by an offset of 1.
    pub range: f32,
    /// Distance by stance, from the lowest Upright value to the highest.
    pub reach: Vec<Reach>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub when: Conditions,
    /// At least one of these sets must be met.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub any: Vec<Conditions>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Reach {
    pub upright: f32,
    pub metres: f32,
}
impl Sidestep {
    fn check(&self, manifest: &Manifest) -> Res<()> {
        let hold = |name: &str| {
            manifest
                .controls
                .iter()
                .any(|c| c.kind == Kind::Hold && c.parameter() == name)
        };
        if !manifest.desktop
            || self.left == self.right
            || !hold(&self.left)
            || !hold(&self.right)
            || !param(&self.offset)
            || manifest
                .controls
                .iter()
                .any(|c| c.parameter() == self.offset)
            || !(0.05..=0.3).contains(&self.range)
            || !(1..=4).contains(&self.reach.len())
            || !self
                .reach
                .iter()
                .all(|r| (0. ..=1.).contains(&r.upright) && (0.02..=self.range).contains(&r.metres))
            || !self.reach.is_sorted_by(|a, b| a.upright < b.upright)
            || self.any.len() > 8
        {
            return Err("Invalid sidestep".into());
        }
        check_conditions(&self.when)?;
        self.any.iter().try_for_each(check_conditions)
    }
    pub(crate) fn ready(&self, params: &Params) -> bool {
        met(&self.when, params) && (self.any.is_empty() || self.any.iter().any(|c| met(c, params)))
    }
    pub(crate) fn metres(&self, upright: f32) -> Option<f32> {
        self.reach
            .iter()
            .rev()
            .find(|r| upright > r.upright)
            .map(|r| r.metres)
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
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub when: Conditions,
}
fn one() -> f32 {
    1.
}
impl Control {
    /// The parameter's name, without the OSC prefix.
    pub(crate) fn parameter(&self) -> &str {
        &self.address[PREFIX.len()..]
    }
    pub(crate) fn accepts(&self, value: &Value) -> bool {
        match self.kind {
            Kind::Hold | Kind::Toggle => value.is_boolean(),
            Kind::Int => value.is_i64(),
            Kind::Float => value.is_f64(),
        }
    }

    pub fn check(&self) -> Res<()> {
        check_conditions(&self.when)?;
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
    /// Read physical shortcuts only outside VR.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub desktop: bool,
    /// Read physical shortcuts only while the avatar reports these values.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub when: Conditions,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sidestep: Option<Sidestep>,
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
        check_conditions(&self.when)?;
        if let Some(step) = &self.sidestep {
            step.check(self)?;
        }
        self.check_bindings()
    }
    pub(crate) fn accepts_input(&self, params: &Params) -> bool {
        (!self.desktop || params.get("VRMode").is_none_or(|v| v == 0)) && met(&self.when, params)
    }
    /// Parameters whose value, not only their type, selects the controls.
    pub(crate) fn gates(&self) -> impl Iterator<Item = &String> {
        self.when
            .keys()
            .chain(self.controls.iter().flat_map(|c| c.when.keys()))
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
    pub(super) fn preset_matches(&self, avatar: &str, params: &Params) -> bool {
        self.matches_input(avatar, params)
            && self
                .controls
                .iter()
                .all(|c| c.optional || params.get(c.parameter()).is_none_or(|v| c.accepts(v)))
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
    pub fn chord(&self) -> Option<u32> {
        chord(&self.key)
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
    pub(super) fn validate(&self, manifest: &Manifest, control: &Control) -> Res<()> {
        let in_range = |value: i32| (control.min..=control.max).contains(&(value as f32));
        let mut seen = HashSet::new();
        let mut pulses = HashSet::new();
        if control.kind != Kind::Int
            || self.pulses.iter().any(|b| !pulses.insert(b.value))
            || !manifest.requires.contains(&self.when)
            || self.when == control.parameter()
            || !(1..=32).contains(&self.enabled.len())
            || !(1..=8).contains(&self.pulses.len())
            || !in_range(0)
            || !in_range(self.rest)
            || self.modifier.modified.is_some()
            || self.keys().any(|b| {
                b.label.trim().is_empty()
                    || b.label.chars().count() > 64
                    || !key_code(&b.key).is_some_and(|code| seen.insert(code))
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
