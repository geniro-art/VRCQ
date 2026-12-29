//! Fixed VRChat endpoints: buttons, axes, tracking and the chatbox.
use super::*;
use crate::wire::{AXES, BUTTONS, EYES, TRACKERS};

impl Tools {
    pub(super) fn add_buttons(&mut self) {
        for &n in BUTTONS {
            let path = format!("/input/{n}");
            let hint = match n {
                "Voice" => "May unmute the microphone or toggle mute.",
                "LookLeft" | "LookRight" => "Turn the player's view.",
                "ComfortLeft" | "ComfortRight" => "VR snap turn.",
                "PanicButton" => "Enable Safe Mode.",
                _ => "Press and release the VRChat button.",
            };
            self.add(
                format!("vrc_{}", slug(n)),
                &format!("{n} ({path}). {hint}"),
                json!({"duration_ms":duration()}),
                Action::Hold(path, Arg::Int(1), Arg::Int(0)),
            );
        }
    }

    pub(super) fn add_axes(&mut self) {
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
            self.add(
                format!("vrc_{}", slug(n)),
                &format!("{hint} {path}. Automatically returns to zero."),
                json!({"value":numeric(Kind::Float,-1.,1.),"duration_ms":duration()}),
                Action::Hold(path, Arg::Float(1.), Arg::Float(0.)),
            );
        }
        for (direction, sign) in [("up", 1.), ("down", -1.)] {
            self.add(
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
    }

    pub(super) fn add_tracking(&mut self) {
        self.add(
            "vrc_eye_height",
            "Set avatar eye height in metres.",
            json!({"metres":numeric(Kind::Float,0.1,100.)}),
            Action::Vector("/avatar/eyeheight".into(), &["metres"]),
        );
        for &(n, fields) in EYES {
            let path = format!("/tracking/eye/{n}");
            let desc = format!(
                "Set eye tracking {path}. Pitch down and yaw right in degrees, distance in metres. VRChat moves the eyes itself again after 10 s without a new value."
            );
            let name = if n == "EyesClosedAmount" {
                "vrc_eyes_closed_amount".into()
            } else {
                format!("vrc_eye_{}", slug(n))
            };
            self.vector(name, &desc, path, fields);
        }
        for &n in TRACKERS {
            for (coord, units) in [("position", "metres"), ("rotation", "Euler degrees")] {
                let path = format!("/tracking/trackers/{n}/{coord}");
                let desc =
                    format!("Set {path} in {units}. Head is the tracker alignment reference.");
                self.vector(
                    format!("vrc_tracker_{n}_{coord}"),
                    &desc,
                    path,
                    &["x", "y", "z"],
                );
            }
        }
    }

    pub(super) fn add_chat(&mut self) {
        self.add(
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
            self.add(name, desc, fields, Action::Chat(immediate));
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
}

impl Tools {
    pub(super) fn add_pose(&mut self) {
        let mut edits = serde_json::Map::new();
        for part in crate::pose::PARTS {
            let name = serde_json::to_value(part).unwrap();
            edits.insert(
                name.as_str().unwrap().into(),
                json!({"type":"array","minItems":3,"maxItems":3,
                 "items":{"type":"number","minimum":-180,"maximum":180}}),
            );
        }
        let mut args = json!({
            "preset":{"type":"string","maxLength":8,"enum":["rest","wave","reach","sit","t"],"default":"rest"},
            "edit":{"type":"object","default":{},"properties":edits,"additionalProperties":false,
                "description":"Override joints in degrees. Offset in cm, fingers (thumb, index, middle) and grip (ring, little, spread) in percent. Thumb to little move each of the three joints of a finger from there in percent of its range, spread (thumb, index, middle) and spreadEnd (ring, little) its spread. See pose_preview with info."},
            "part":{"type":"string","maxLength":12,"enum":["hips","leftHand","rightHand","leftElbow","rightElbow","leftKnee","rightKnee","leftFoot","rightFoot"],"default":"rightHand"},
            "target":{"type":"array","minItems":3,"maxItems":3,"items":{"type":"number","minimum":-3,"maximum":3},"default":null,
                "description":"Optional IK target in metres, +X wearer's right, +Y up from floor, +Z forward. Defaults to moving the right hand."},
            "mirror":{"type":"boolean","default":false},
            "pin":{"type":"boolean","default":false},
            "info":{"type":"boolean","default":false}
        });
        self.add("pose_preview","Solve a pose without sending or changing the panel. Returns angles and joint positions and quaternions. Set info for rig and limits.",args.clone(),Action::PosePreview);
        args.as_object_mut().unwrap().remove("info");
        args["mode"] = json!({"type":"string","maxLength":8,"enum":["trackers","avatar"]});
        args["generation"] =
            json!({"type":"integer","minimum":0,"description":"Current vrc_state generation."});
        args["count"] = json!({"type":"integer","minimum":3,"maximum":8,"default":8,"description":"3, 4, 6 or 8 OSC trackers."});
        args["height"] = json!({"type":"number","minimum":0.5,"maximum":3,"default":1.7,"description":"Player height in metres."});
        args["duration_ms"] =
            json!({"type":"integer","minimum":100,"maximum":60000,"default":3000});
        self.add("pose_send","Hold a solved pose in VRChat. Trackers need VR and FBT calibration and cannot drive wrists or fingers. Avatar needs a writable VRCQ Pose receiver. Check vrc_state.pose. vrc_stop releases early.",args,Action::PoseSend);
    }
}
