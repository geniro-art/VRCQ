//! Keep the public schema and the only operation it can invoke together.
use crate::{
    model::{Active, Kind, PREFIX, Res},
    query::Access,
};
use rosc::OscType as Arg;
use serde_json::{Value, json};
use std::collections::BTreeMap;

mod camera;
mod controls;
mod inputs;
mod schema;
mod studio;

use schema::{duration, numeric, object, validate};

#[derive(Clone)]
pub(crate) enum Action {
    Studio(&'static str),
    PosePreview,
    PoseSend,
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

impl Tools {
    pub(crate) fn new<'a>(
        avatar: &str,
        active: &[Active],
        writable: impl Iterator<Item = (String, &'a Value)>,
        access: &Access,
    ) -> Self {
        let mut tools = Self(BTreeMap::new());
        tools.add_studio();
        tools.add_pose();
        tools.add("vrc_state", "Read VRChat connection, avatar, received parameters and poses. Optional parameter name prefix.",
            json!({"prefix":{"type":"string","maxLength":240,"default":""}}), Action::State);
        tools.add(
            "vrc_stop",
            "Cancel the current timeline, stop its Dolly playback and release timed MCP inputs and poses.",
            json!({}),
            Action::Stop,
        );
        tools.add_controls(avatar, active);
        tools.add_parameters(avatar, writable);
        tools.add_buttons();
        tools.add_axes();
        tools.add_extra(access);
        tools.add_tracking();
        tools.add_chat();
        tools
    }

    fn add(&mut self, name: impl Into<String>, desc: &str, properties: Value, action: Action) {
        let name = name.into();
        let schema = object(properties);
        let read_only = matches!(
            action,
            Action::State
                | Action::PosePreview
                | Action::Studio("timeline_status" | "camera_create_path")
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

    pub(crate) fn resolve(&self, name: &str, args: &Value) -> Res<&Action> {
        let (spec, action) = self
            .0
            .get(name)
            .ok_or("Tool no longer available. Refresh tools/list.")?;
        validate(&spec["inputSchema"], args, name)?;
        Ok(action)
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
