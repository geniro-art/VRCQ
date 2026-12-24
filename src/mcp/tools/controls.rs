//! Avatar tools: the active profile controls and unbound writable parameters.
use super::*;
use std::hash::{DefaultHasher, Hash, Hasher};

// Never use a panel index as a public name. A cached tool must not suddenly
// mean a different parameter or binding after changing avatars or profiles.
fn dynamic_name(avatar: &str, label: &str, identity: impl Hash) -> String {
    let mut hash = DefaultHasher::new();
    (avatar, label, identity).hash(&mut hash);
    let mut name = slug(label);
    if name.is_empty() {
        name.push_str("control");
    }
    name.truncate(30);
    format!(
        "av_{}_{:012x}",
        name.trim_end_matches('_'),
        hash.finish() & 0xffffffffffff
    )
}

impl Tools {
    pub(super) fn add_controls(&mut self, avatar: &str, active: &[Active]) {
        for (index, a) in active.iter().enumerate().filter(|(_, a)| a.armed) {
            let c = &a.control;
            let profile = a.source.split_once(" · ").map_or(&a.source[..], |(_, p)| p);
            let name = |label: &str, slot: usize| {
                let title = if profile == label {
                    label.to_owned()
                } else {
                    format!("{profile} {label}")
                };
                dynamic_name(
                    avatar,
                    &title,
                    (
                        &c.address,
                        c.kind as u8,
                        c.min.to_bits(),
                        c.max.to_bits(),
                        slot,
                        serde_json::to_string(&a.bindings).unwrap(),
                    ),
                )
            };
            if let Some(bindings) = &a.bindings {
                for (slot, binding) in bindings.keys().enumerate() {
                    let verb = if slot == 0 { "Hold" } else { "Trigger once" };
                    let desc = format!("{verb} {} · {} ({})", profile, binding.label, c.address);
                    let args = if slot == 0 {
                        json!({"duration_ms": duration()})
                    } else {
                        json!({})
                    };
                    self.add(
                        name(&binding.label, slot),
                        &desc,
                        args,
                        Action::Shortcut(index, slot),
                    );
                }
                continue;
            }
            let desc = format!("{} · {} ({})", profile, c.label, c.address);
            let (args, action) = match c.kind {
                Kind::Hold => (
                    json!({"duration_ms":duration()}),
                    Action::Hold(c.address.clone(), Arg::Bool(true), Arg::Bool(false)),
                ),
                Kind::Toggle => (
                    json!({"value":{"type":"boolean","description":"Set on or off."}}),
                    Action::Control(index),
                ),
                Kind::Int | Kind::Float => (
                    json!({"value":numeric(c.kind,c.min.into(),c.max.into())}),
                    Action::Control(index),
                ),
            };
            self.add(name(&c.label, 0), &desc, args, action);
        }
    }

    pub(super) fn add_parameters<'a>(
        &mut self,
        avatar: &str,
        writable: impl Iterator<Item = (String, &'a Value)>,
    ) {
        for (path, value) in writable {
            let (kind, schema) = if value.is_boolean() {
                (Kind::Toggle, json!({"type":"boolean"}))
            } else if value.is_i64() {
                (
                    Kind::Int,
                    numeric(Kind::Int, i32::MIN.into(), i32::MAX.into()),
                )
            } else {
                (Kind::Float, json!({"type":"number"}))
            };
            let name = dynamic_name(avatar, &path[PREFIX.len()..], (&path, kind as u8));
            self.add(
                name,
                &format!("Set writable VRChat parameter {path}"),
                json!({"value":schema}),
                Action::Parameter(path, kind),
            );
        }
    }
}
