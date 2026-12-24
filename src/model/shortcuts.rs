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
        let code = shortcut_code(key)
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
                .find(|c| &c.address[PREFIX.len()..] == name)
                .ok_or_else(|| format!("Unknown binding target: {name}"))?;
            match binding {
                DefaultBinding::Key(k)
                    if matches!(c.kind, Kind::Hold | Kind::Toggle)
                        && c.key.is_empty()
                        && (key_code(k).is_some()
                            || matches!(
                                (name.as_str(), k.as_str()),
                                ("LR_ZeroDown", "H") | ("LR_ZeroUp", "J")
                            )) => {}
                DefaultBinding::Integer(b) => b.validate(self, c)?,
                _ => return Err(format!("Invalid or duplicate key for {name}")),
            }
        }
        Ok(())
    }
}

// Extra letter and number keys can only be selected locally. A downloaded
// profile still has to pass the original, narrower list of allowed defaults.
pub(crate) fn shortcut_code(key: &str) -> Option<u16> {
    match key.as_bytes() {
        [c @ b'A'..=b'Z'] => Some(u16::from(*c)),
        [b'D', b'i', b'g', b'i', b't', c @ b'0'..=b'9'] => Some(u16::from(*c)),
        _ => key_code(key),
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
        let parameter = &c.address[PREFIX.len()..];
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
                .map(|r| r.key.clone())
                .collect();
            for (button, mut row) in std::iter::once(&mut b.modifier)
                .chain(&mut b.pulses)
                .zip(rows)
            {
                if !row.changed && used.contains(&row.key) {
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
                if !key.is_empty() && shortcut_code(key).is_none() {
                    return Err("Unsupported shortcut".into());
                }
                if key == row.default {
                    self.key_overrides.remove(&row.id);
                } else {
                    self.key_overrides.insert(row.id, key.into());
                }
            }
            if row.integer
                && !key.is_empty()
                && !used.insert((row.profile, row.avatar, row.parameter, key.to_owned()))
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
