//! Keep distributed controls immutable. Only the local settings store user edits.
use super::*;

// The window shortcut is independent of avatar-specific OSC bindings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FocusKey {
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    pub code: u16,
}

impl FocusKey {
    pub fn parse(input: &str) -> Res<Option<Self>> {
        if input.is_empty() {
            return Ok(None);
        }
        let ctrl = input.starts_with("Ctrl+");
        let rest = input.strip_prefix("Ctrl+").unwrap_or(input);
        let shift = rest.starts_with("Shift+");
        let rest = rest.strip_prefix("Shift+").unwrap_or(rest);
        let alt = rest.starts_with("Alt+");
        let key = rest.strip_prefix("Alt+").unwrap_or(rest);
        // Reserve ordinary typing for the game and chat. F12 is reserved by Windows.
        let code = key_code(key)
            .filter(|key| matches!(key, 32 | 48..=57 | 65..=90 | 112..=122))
            .filter(|&key| ctrl || alt || key >= 112)
            .filter(|&key| !(alt && key == 115))
            .ok_or("Invalid window shortcut")?;
        Ok(Some(Self {
            ctrl,
            shift,
            alt,
            code,
        }))
    }
}

/// Plays an animation when a key is pressed `taps` times in a row.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct PoseKey {
    /// `b-wave` is built in, `e-3` an emote, and anything else a saved file.
    pub clip: String,
    pub key: String,
    pub taps: u8,
    /// How often it plays. At zero it repeats until the key is pressed again.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub times: u8,
}

fn is_zero(times: &u8) -> bool {
    *times == 0
}

impl PoseKey {
    pub(super) fn check(keys: &[Self]) -> Res<()> {
        let mut used = HashSet::new();
        let mut clips = HashSet::new();
        if keys.len() > 64
            || keys.iter().any(|k| {
                k.clip.is_empty()
                    || k.clip.len() > 300
                    || !(1..=3).contains(&k.taps)
                    || k.times > 99
                    // VRChat does not say how long its own emotes are.
                    || k.times > 0 && k.clip.starts_with("e-")
                    || !chord(&k.key).is_some_and(|code| used.insert((code, k.taps)))
                    || !clips.insert(&k.clip)
            })
        {
            return Err("Invalid animation key".into());
        }
        Ok(())
    }
}

impl Config {
    /// Each animation has one key. A key taken from another animation moves
    /// here, and an empty one only clears.
    pub(crate) fn bind_pose(&mut self, new: PoseKey) -> Res<()> {
        let code = chord(&new.key);
        self.pose_keys
            .retain(|k| k.clip != new.clip && (chord(&k.key) != code || k.taps != new.taps));
        if !new.key.is_empty() {
            self.pose_keys.push(new);
        }
        PoseKey::check(&self.pose_keys)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(untagged)]
pub enum DefaultBinding {
    Key(String),
    Integer(Bindings),
}

impl Manifest {
    pub(super) fn check_bindings(&self) -> Res<()> {
        for c in &self.controls {
            if c.optional && !matches!(c.kind, Kind::Toggle | Kind::Hold) {
                return Err("Only boolean controls can be optional".into());
            }
        }
        for (name, binding) in &self.bindings {
            let c = self
                .controls
                .iter()
                .find(|c| c.parameter() == name)
                .ok_or_else(|| format!("Unknown binding target: {name}"))?;
            match binding {
                DefaultBinding::Key(k)
                    if matches!(c.kind, Kind::Hold | Kind::Toggle)
                        && c.key.is_empty()
                        && key_code(k).is_some() => {}
                DefaultBinding::Integer(b) => b.validate(self, c)?,
                _ => return Err(format!("Invalid or duplicate key for {name}")),
            }
        }
        Ok(())
    }
}

#[derive(Serialize)]
pub(crate) struct Shortcut {
    id: String,
    profile: String,
    #[serde(skip)]
    avatar: String,
    parameter: String,
    label: String,
    default: String,
    key: String,
    changed: bool,
    integer: bool,
}

impl Config {
    // Labels and array positions may change on update. Address the operation
    // by its OSC endpoint and, for a pulse, the integer sent on press.
    pub(super) fn resolve(
        &self,
        m: &Manifest,
        c: &Control,
        sidecar: Option<&Bindings>,
        mut visit: impl FnMut(Shortcut),
    ) -> (Control, Option<Bindings>) {
        let parameter = c.parameter();
        let mut control = c.clone();
        let mut bindings = match m.bindings.get(parameter) {
            Some(DefaultBinding::Key(k)) => {
                control.key.clone_from(k);
                None
            }
            Some(DefaultBinding::Integer(b)) => Some(b.clone()),
            None => sidecar.cloned(),
        };
        let shortcut = |key: &str, label: &str, action: &str| {
            let id = serde_json::to_string(&(&m.name, &m.avatar, parameter, action)).unwrap();
            let custom = self.key_overrides.get(&id);
            Shortcut {
                id,
                profile: m.name.clone(),
                avatar: m.avatar.clone(),
                parameter: parameter.into(),
                label: label.into(),
                default: key.into(),
                key: custom.map_or(key, String::as_str).into(),
                changed: custom.is_some(),
                integer: c.kind == Kind::Int,
            }
        };
        if let Some(b) = &mut bindings {
            let rows: Vec<_> = b
                .keys()
                .enumerate()
                .map(|(i, button)| {
                    let action = if i == 0 {
                        "modifier".into()
                    } else {
                        format!("pulse/{}", button.value)
                    };
                    shortcut(&button.key, &button.label, &action)
                })
                .collect();
            // A new default can collide with an existing customization.
            // Reserve the user's key and show the same result in the editor.
            let used: HashSet<_> = rows
                .iter()
                .filter(|r| r.changed)
                .filter_map(|r| chord(&r.key))
                .collect();
            for (button, mut row) in std::iter::once(&mut b.modifier)
                .chain(&mut b.pulses)
                .zip(rows)
            {
                if !row.changed && chord(&row.key).is_some_and(|k| used.contains(&k)) {
                    row.key.clear();
                }
                button.key.clone_from(&row.key);
                visit(row);
            }
        } else if matches!(c.kind, Kind::Hold | Kind::Toggle) {
            let row = shortcut(&control.key, &c.label, "key");
            control.key.clone_from(&row.key);
            visit(row);
        }
        (control, bindings)
    }

    // Include profiles before an avatar connects. The editor never needs to
    // arm a shortcut or start listening for physical input to display it.
    pub(crate) fn shortcuts(&self, unity: &[Manifest], catalog: &Catalog) -> Vec<Shortcut> {
        let mut seen = HashSet::new();
        let mut rows = Vec::new();
        let mut collect = |m: &Manifest, sidecar: Option<&Bindings>| {
            for c in &m.controls {
                self.resolve(m, c, sidecar, |row| {
                    if seen.insert(row.id.clone()) {
                        rows.push(row);
                    }
                });
            }
        };
        // Match the source priority used by select when an updated Unity
        // export and a bundled copy refer to the same operation.
        for m in unity {
            let preset = catalog.presets.iter().position(|p| p == m);
            collect(m, preset.and_then(|i| catalog.bindings.get(&i)));
        }
        for e in self.library.iter().rev() {
            collect(&e.manifest, None);
        }
        for (index, preset) in catalog.presets.iter().enumerate() {
            collect(preset, catalog.bindings.get(&index));
        }
        rows
    }

    pub(crate) fn set_shortcuts(
        &mut self,
        value: &Value,
        unity: &[Manifest],
        catalog: &Catalog,
    ) -> Res<()> {
        let edits = value.as_object().ok_or("Expected shortcut changes")?;
        let rows = self.shortcuts(unity, catalog);
        let mut left = edits.len();
        let mut used = HashSet::new();
        for row in rows {
            let mut key = row.key.as_str();
            if let Some(edit) = edits.get(&row.id) {
                left -= 1;
                key = if edit.is_null() {
                    &row.default
                } else {
                    edit.as_str().ok_or("Invalid shortcut")?
                };
                if !key.is_empty() && chord(key).is_none() {
                    return Err("Unsupported shortcut".into());
                }
                if key == row.default {
                    self.key_overrides.remove(&row.id);
                } else {
                    self.key_overrides.insert(row.id, key.into());
                }
            }
            if row.integer
                && let Some(code) = chord(key)
                && !used.insert((row.profile, row.avatar, row.parameter, code))
            {
                return Err("Choose a different key for each integer action".into());
            }
        }
        if left != 0 {
            return Err("This shortcut is no longer available".into());
        }
        Ok(())
    }
}
