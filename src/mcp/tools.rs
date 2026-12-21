//! Keep the public schema and the only operation it can invoke together.
use crate::{
    model::{Active, Kind, PREFIX, Res},
    query::Access,
    wire::{AXES, BUTTONS, EYES, TRACKERS},
};
use rosc::OscType as Arg;
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    hash::{DefaultHasher, Hash, Hasher},
};

mod studio;

#[derive(Clone)]
pub(crate) enum Action {
    Studio(&'static str),
    State,
    Stop,
    Hold(String, Arg, Arg),
    Control(usize),
    Shortcut(usize, usize),
    Parameter(String, Kind),
    Vector(String, &'static [&'static str]),
    Chat(bool),
    ChangeAvatar,
}

pub(crate) struct Tools(BTreeMap<String, (Value, Action)>);

fn slug(text: &str) -> String {
    let mut s = String::new();
    let mut lower = false;
    let mut space = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if !c.is_ascii_alphanumeric() {
            space = true;
            continue;
        }
        let word =
            c.is_ascii_uppercase() && (lower || chars.peek().is_some_and(char::is_ascii_lowercase));
        if !s.is_empty() && (space || word) {
            s.push('_');
        }
        s.push(c.to_ascii_lowercase());
        lower = c.is_ascii_lowercase();
        space = false;
    }
    s
}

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

fn duration() -> Value {
    json!({"type":"integer","minimum":0,"maximum":5000,"default":200,
        "description":"Hold in milliseconds, then release automatically. 0 releases now."})
}

fn numeric(kind: Kind, min: f64, max: f64) -> Value {
    json!({"type":if kind == Kind::Int {"integer"} else {"number"}, "minimum":min, "maximum":max})
}

// The panel polls these fields frequently. Only MCP needs the full tool descriptions.
fn extra_fields(path: &str, kind: Kind) -> Option<(&str, String, Value)> {
    let (group, n) = path.strip_prefix('/')?.split_once('/')?;
    let group = if group == "usercamera" {
        "camera"
    } else {
        group
    };
    let schema = match n {
        _ if kind == Kind::Hold => Value::Null,
        "Mode" => numeric(kind, 0., 6.),
        "Zoom" => numeric(kind, 20., 150.),
        "Exposure" => numeric(kind, -10., 4.),
        "FocalDistance" => numeric(kind, 0., 10.),
        "Aperture" => numeric(kind, 1.4, 32.),
        "Hue" => numeric(kind, 0., 360.),
        "Saturation" => numeric(kind, 0., 100.),
        "Lightness" => numeric(kind, 0., 50.),
        "LookAtMeXOffset" | "LookAtMeYOffset" => numeric(kind, -25., 25.),
        "FlySpeed" => numeric(kind, 0.1, 15.),
        "TurnSpeed" => numeric(kind, 0.1, 5.),
        "SmoothingStrength" => numeric(kind, 0.1, 10.),
        "PhotoRate" => numeric(kind, 0.1, 2.),
        "Duration" => numeric(kind, 0.1, 60.),
        "PlayDelayed" => numeric(kind, 0., i32::MAX.into()),
        _ if kind == Kind::Toggle => json!({"type":"boolean"}),
        _ => return None,
    };
    Some((n, format!("vrc_{group}_{}", slug(n)), schema))
}

impl Tools {
    pub(crate) fn new<'a>(
        avatar: &str,
        active: &[Active],
        writable: impl Iterator<Item = (String, &'a Value)>,
        access: &Access,
    ) -> Self {
        let mut tools = Self(BTreeMap::new());
        tools.add_studio();
        tools.add("vrc_state", "Read VRChat connection, avatar, received parameters and poses. Optional parameter name prefix.",
            json!({"prefix":{"type":"string","maxLength":240,"default":""}}), Action::State);
        tools.add(
            "vrc_stop",
            "Cancel the current timeline, stop its Dolly playback and release all timed MCP inputs.",
            json!({}),
            Action::Stop,
        );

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
                    tools.add(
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
            tools.add(name(&c.label, 0), &desc, args, action);
        }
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
            tools.add(
                name,
                &format!("Set writable VRChat parameter {path}"),
                json!({"value":schema}),
                Action::Parameter(path, kind),
            );
        }

        for &n in BUTTONS {
            let path = format!("/input/{n}");
            let hint = match n {
                "Voice" => "May unmute the microphone or toggle mute.",
                "LookLeft" | "LookRight" => "Turn the player's view.",
                "ComfortLeft" | "ComfortRight" => "VR snap turn.",
                "PanicButton" => "Enable Safe Mode.",
                _ => "Press and release the VRChat button.",
            };
            tools.add(
                format!("vrc_{}", slug(n)),
                &format!("{n} ({path}). {hint}"),
                json!({"duration_ms":duration()}),
                Action::Hold(path, Arg::Int(1), Arg::Int(0)),
            );
        }
        for &n in AXES {
            let path = format!("/input/{n}");
            let hint = match n {
                "Vertical" => "Move forward (+) or backward (-).",
                "Horizontal" => "Strafe right (+) or left (-).",
                "LookHorizontal" => "Turn the view right (+) or left (-).",
                "LookVertical" => "Pitch view up (+) or down (-).",
                "MoveHoldFB" => "Move a held object forward or backward.",
                "SpinHoldCwCcw" => "Roll a held object clockwise or counterclockwise.",
                "SpinHoldUD" => "Tilt a held object up or down.",
                "SpinHoldLR" => "Rotate a held object left or right.",
                _ => "Control the right-hand input axis.",
            };
            tools.add(
                format!("vrc_{}", slug(n)),
                &format!("{hint} {path}. Automatically returns to zero."),
                json!({"value":numeric(Kind::Float,-1.,1.),"duration_ms":duration()}),
                Action::Hold(path, Arg::Float(1.), Arg::Float(0.)),
            );
        }
        for (direction, sign) in [("up", 1.), ("down", -1.)] {
            tools.add(
                format!("vrc_look_{direction}"),
                &format!("Look {direction} at full speed with /input/LookVertical."),
                json!({"duration_ms":duration()}),
                Action::Hold(
                    "/input/LookVertical".into(),
                    Arg::Float(sign),
                    Arg::Float(0.),
                ),
            );
        }
        tools.add_extra(access);
        tools.add(
            "vrc_eye_height",
            "Set avatar eye height in metres.",
            json!({"metres":numeric(Kind::Float,0.1,100.)}),
            Action::Vector("/avatar/eyeheight".into(), &["metres"]),
        );
        for &(n, fields) in EYES {
            let path = format!("/tracking/eye/{n}");
            let desc = format!(
                "Set eye tracking {path}. Pitch down and yaw right in degrees, distance in metres."
            );
            let name = if n == "EyesClosedAmount" {
                "vrc_eyes_closed_amount".into()
            } else {
                format!("vrc_eye_{}", slug(n))
            };
            tools.vector(name, &desc, path, fields);
        }
        for &n in TRACKERS {
            for (coord, units) in [("position", "metres"), ("rotation", "Euler degrees")] {
                let path = format!("/tracking/trackers/{n}/{coord}");
                let desc =
                    format!("Set {path} in {units}. Head is the tracker alignment reference.");
                tools.vector(
                    format!("vrc_tracker_{n}_{coord}"),
                    &desc,
                    path,
                    &["x", "y", "z"],
                );
            }
        }
        tools.add(
            "vrc_chat_typing",
            "Show the chatbox typing indicator.",
            json!({"duration_ms":duration()}),
            Action::Hold("/chatbox/typing".into(), Arg::Bool(true), Arg::Bool(false)),
        );
        for (name, immediate, desc) in [
            (
                "vrc_chat_draft",
                false,
                "Open a VRChat chatbox draft for review.",
            ),
            (
                "vrc_chat_send",
                true,
                "Immediately send this chatbox message to other players.",
            ),
        ] {
            let mut fields = json!({"text":{"type":"string","minLength":1,"maxLength":144}});
            if immediate {
                fields["sound"] = json!({"type":"boolean","default":false});
            }
            tools.add(name, desc, fields, Action::Chat(immediate));
        }
        tools
    }

    pub(crate) fn camera_controls(access: &Access) -> Value {
        let mut controls = json!({});
        for (path, &kind) in &access.extra {
            if !path.starts_with("/usercamera/") && !path.starts_with("/dolly/") {
                continue;
            }
            let Some((key, name, schema)) = extra_fields(path, kind) else {
                continue;
            };
            let control = &mut controls[key];
            control["tool"] = Value::String(name);
            control["schema"] = schema;
            control["value"] = access
                .telemetry
                .get(path)
                .and_then(|v| v.get(0))
                .cloned()
                .unwrap_or_default();
        }
        controls
    }

    fn add_extra(&mut self, access: &Access) {
        if access.change_avatar {
            self.add("vrc_change_avatar", "Request an avatar change by VRChat avatar ID. Check vrc_state for the resulting avatar.",
                json!({"id":{"type":"string","minLength":41,"maxLength":41}}), Action::ChangeAvatar);
        }
        for (path, &kind) in &access.extra {
            let Some((_, name, spec)) = extra_fields(path, kind) else {
                continue;
            };
            let desc = match path.as_str() {
                "/usercamera/Mode" => "Set camera mode (0 off, 1 photo, 2 stream, 3 emoji, 4 multilayer, 5 print, 6 drone)".into(),
                "/usercamera/Capture" => "Take a photo with the VRChat camera".into(),
                "/usercamera/CaptureDelayed" => "Take a timed photo with the VRChat camera".into(),
                "/usercamera/DollyPathsStayVisible" => "Keep the Camera Dolly path visible during playback".into(),
                "/usercamera/PhotoRate" => "Set the Camera Dolly photo capture rate".into(),
                "/usercamera/Duration" => "Set the Camera Dolly duration in seconds".into(),
                _ => format!("Control VRChat {path}"),
            };
            if kind == Kind::Hold {
                self.add(
                    name,
                    &desc,
                    json!({}),
                    Action::Hold(path.clone(), Arg::Bool(true), Arg::Bool(false)),
                );
                continue;
            }
            self.add(
                name,
                &desc,
                json!({"value":spec}),
                Action::Parameter(path.clone(), kind),
            );
        }
    }

    fn vector(&mut self, name: String, desc: &str, path: String, fields: &'static [&'static str]) {
        let mut args = json!({});
        for &key in fields {
            args[key] = if key == "value" {
                numeric(Kind::Float, 0., 1.)
            } else {
                json!({"type":"number"})
            };
        }
        self.add(name, desc, args, Action::Vector(path, fields));
    }

    fn add(&mut self, name: impl Into<String>, desc: &str, properties: Value, action: Action) {
        let name = name.into();
        let schema = object(properties);
        let read_only = matches!(
            action,
            Action::State | Action::Studio("timeline_status" | "camera_create_path")
        );
        let mut spec = json!({"name":name, "description":desc,
            "annotations":{"readOnlyHint":read_only}});
        spec["inputSchema"] = schema;
        self.0.insert(name, (spec, action));
    }

    pub(crate) fn parameter_tool(&self, name: &str, active: &[Active]) -> Res<&str> {
        let path = format!("{PREFIX}{name}");
        self.0
            .iter()
            .find_map(|(key, (_, action))| match action {
                Action::Parameter(p, _) if *p == path => Some(key.as_str()),
                Action::Control(i) if active[*i].control.address == path => Some(key.as_str()),
                _ => None,
            })
            .ok_or_else(|| format!("No writable parameter tool for {name}"))
    }

    pub(super) fn list(&self) -> Value {
        json!({"tools":self.0.values().map(|(spec,_)| spec).collect::<Vec<_>>()})
    }

    pub(super) fn len(&self) -> usize {
        self.0.len()
    }

    pub(crate) fn resolve(&self, name: &str, args: &Value) -> Res<&Action> {
        let (spec, action) = self
            .0
            .get(name)
            .ok_or("Tool no longer available. Refresh tools/list.")?;
        validate(&spec["inputSchema"], args, name)?;
        Ok(action)
    }
}

fn object(properties: Value) -> Value {
    let required: Vec<_> = properties
        .as_object()
        .unwrap()
        .iter()
        .filter(|(_, spec)| spec.get("default").is_none())
        .map(|(k, _)| k)
        .collect();
    let mut schema = json!({"type":"object","required":required,"additionalProperties":false});
    schema["properties"] = properties;
    schema
}

// Only the constructs used in our generated schemas. Timeline cue arguments
// are checked against the resolved leaf tool before a plan can be armed.
fn validate(field: &Value, value: &Value, path: &str) -> Res<()> {
    let valid = match field["type"].as_str() {
        Some("object") => {
            let values = value
                .as_object()
                .ok_or_else(|| format!("Expected object at {path}"))?;
            if let Some(required) = field["required"].as_array() {
                for key in required {
                    let key = key.as_str().unwrap();
                    if !values.contains_key(key) {
                        return Err(format!("Missing {path}.{key}"));
                    }
                }
            }
            if field["additionalProperties"] == false {
                for (key, v) in values {
                    validate(&field["properties"][key], v, &format!("{path}.{key}"))?;
                }
            }
            true
        }
        Some("array") => {
            let arr = value
                .as_array()
                .ok_or_else(|| format!("Expected array at {path}"))?;
            if !(field["minItems"].as_u64().unwrap()..=field["maxItems"].as_u64().unwrap())
                .contains(&(arr.len() as u64))
            {
                return Err(format!("Invalid length at {path}"));
            }
            for (i, v) in arr.iter().enumerate() {
                validate(&field["items"], v, &format!("{path}[{i}]"))?;
            }
            true
        }
        Some("number" | "integer") => value.as_f64().is_some_and(|v| {
            (field["type"] != "integer" || value.is_i64())
                && (v as f32).is_finite()
                && field["minimum"].as_f64().is_none_or(|min| v >= min)
                && field["maximum"].as_f64().is_none_or(|max| v <= max)
        }),
        Some("boolean") => value.is_boolean(),
        Some("string") => value.as_str().is_some_and(|s| {
            let len = s.chars().count() as u64;
            len <= field["maxLength"].as_u64().unwrap()
                && len >= field["minLength"].as_u64().unwrap_or(0)
                && field["enum"]
                    .as_array()
                    .is_none_or(|allowed| allowed.contains(value))
        }),
        _ => false,
    };
    if valid {
        Ok(())
    } else {
        Err(format!("Invalid or unexpected argument {path}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn camera_panel_matches_advertised_tools_and_live_values() {
        let mut access = Access::default();
        for (path, kind) in [
            ("/usercamera/Zoom", Kind::Float),
            ("/usercamera/Capture", Kind::Hold),
            ("/usercamera/Lock", Kind::Toggle),
            ("/dolly/PlayDelayed", Kind::Int),
            ("/input/ShowDebugInfo1", Kind::Toggle),
            ("/usercamera/Unknown", Kind::Float),
        ] {
            access.extra.insert(path.into(), kind);
        }
        let tools = Tools::new("", &[], std::iter::empty(), &access);
        let controls = Tools::camera_controls(&access);
        assert_eq!(controls.as_object().unwrap().len(), 4);
        assert!(controls["Capture"]["schema"].is_null());
        for control in controls.as_object().unwrap().values() {
            let name = control["tool"].as_str().unwrap();
            assert_eq!(
                control["schema"],
                tools.0[name].0["inputSchema"]["properties"]["value"]
            );
        }
        access
            .telemetry
            .insert("/usercamera/Zoom".into(), json!([40]));
        assert_eq!(Tools::camera_controls(&access)["Zoom"]["value"], 40);
    }
}
