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
