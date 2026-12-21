use super::*;

fn list(min: u32, max: u32, items: Value) -> Value {
    json!({"type":"array","minItems":min,"maxItems":max,"items":items})
}

impl Tools {
    pub(super) fn add_studio(&mut self) {
        let mut register = |name: &'static str, desc: &str, args| {
            self.add(name, desc, args, Action::Studio(name));
        };
        let id = json!({"type":"string","maxLength":32,"description":"Exact id returned by timeline_create."});
        let ms = json!({"type":"integer","minimum":0,"maximum":3600000});
        let xyz = list(
            3,
            3,
            json!({"type":"number","minimum":-10000,"maximum":10000}),
        );
        let points = list(
            2,
            50,
            object(json!({
                "at_ms":ms,"position":xyz,"rotation":xyz,
                "zoom":{"type":"number","minimum":20,"maximum":150,"default":45},
                "focal_distance":{"type":"number","minimum":0,"maximum":10,"default":1.5},
                "aperture":{"type":"number","minimum":1.4,"maximum":32,"default":15}
            })),
        );
        register(
            "camera_create_path",
            "Compile local XYZ metres and Euler degrees to VRChat Dolly JSON without sending. Start at 0 ms. Space points 100–60000 ms apart.",
            json!({"points":points}),
        );
        let mut camera = points;
        camera["minItems"] = json!(0);
        camera["default"] = json!([]);
        camera["description"] = json!(
            "Optional local Dolly points, starting at 0 and ending at duration_ms. VRC+ required. Import replaces the current path."
        );
        let mut events = list(
            0,
            512,
            object(json!({
                "at_ms":ms,
                "tool":{"type":"string","minLength":1,"maxLength":256,"description":"An avatar, movement, tracking or camera tool, or param:Name for a writable avatar value."},
                "arguments":{"type":"object","default":{},"description":"Exact tool arguments. For param:Name use {value: ...}."}
            })),
        );
        events["default"] = json!([]);
        let recording = json!({"type":"string","maxLength":5,"enum":["none","dolly"],
                "description":"dolly requires VRChat Capture Video preset. Set Capture None for other modes."});
        register(
            "timeline_set_recording",
            "Restage this idle shot with a new recording mode. Returns a new id. No recording or OSC.",
            json!({"id":id,"recording":recording}),
        );
        let mut recording = recording;
        recording["default"] = json!("none");
        register(
            "timeline_create",
            "Validate and stage one immutable shot for this avatar. No OSC or recording. Returns id. Replaces the previous idle plan.",
            json!({
                "duration_ms":{"type":"integer","minimum":100,"maximum":3600000},
                "events":events,"camera":camera,
                "recording":recording
            }),
        );
        register(
            "timeline_preview",
            "Review the compiled shot with no output. live=true rehearses in VRChat with the current Capture setting. For live Dolly rehearsal set VRChat Capture to None first.",
            json!({"id":id,"live":{"type":"boolean","default":false}}),
        );
        register(
            "timeline_play",
            "Run this staged shot now, including its specified recording. Check timeline_status for progress.",
            json!({"id":id}),
        );
        register(
            "timeline_schedule",
            "Schedule a single shot while VRCQ is running. Include a timezone offset. Preparation starts at the requested time.",
            json!({"id":id,"start_at":{"type":"string","minLength":20,"maxLength":40,"description":"Future RFC 3339 date and time, e.g. 2030-01-02T19:00:00+09:00"}}),
        );
        register(
            "timeline_stop",
            "Cancel a scheduled or running shot and stop its Dolly playback.",
            json!({}),
        );
        register(
            "timeline_status",
            "Read the current plan, clock and playback status. VRChat does not report the saved video.",
            json!({}),
        );
        let keys = list(
            2,
            256,
            object(json!({"at_ms":ms,"value":{"type":"number","minimum":-1,"maximum":100}})),
        );
        let curves = list(
            1,
            96,
            object(json!({
                "property":{"type":"string","minLength":1,"maxLength":128,"description":"Exact Unity humanoid muscle or blend shape name."},
                "path":{"type":"string","maxLength":256,"default":"","description":"Relative renderer path for blend shapes. Empty for muscles."},
                "keys":keys
            })),
        );
        register(
            "animation_create",
            "Export a Unity animation recipe under VRCQ/Animations. Import via Unity Geniro/longrun/VRCQ. No uploads or live changes.",
            json!({
                "name":{"type":"string","minLength":1,"maxLength":40,"description":"ASCII letters, digits and underscores."},
                "kind":{"type":"string","enum":["muscle","blendshape"],"maxLength":10},
                "curves":curves
            }),
        );
    }
}
