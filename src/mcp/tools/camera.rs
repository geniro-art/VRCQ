//! Camera, Dolly and debug controls that OSCQuery advertises.
use super::*;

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

/// Listed in the VRChat 2025.3.3 release notes. They give the lightness a
/// default of 60 with a maximum of 50.
fn camera_default(key: &str) -> Option<f64> {
    Some(match key {
        "Zoom" => 45.,
        "Exposure" | "LookAtMeXOffset" | "LookAtMeYOffset" => 0.,
        "FocalDistance" => 1.5,
        "Aperture" => 15.,
        "Hue" => 120.,
        "Saturation" => 100.,
        "Lightness" => 50.,
        "FlySpeed" => 3.,
        "TurnSpeed" | "PhotoRate" => 1.,
        "SmoothingStrength" => 5.,
        "Duration" => 2.,
        _ => return None,
    })
}

impl Tools {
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
            control["default"] = json!(camera_default(key));
            control["value"] = access.signal(path).cloned().unwrap_or_default();
        }
        controls
    }

    pub(super) fn add_extra(&mut self, access: &Access) {
        if access.change_avatar {
            self.add("vrc_change_avatar", "Request an avatar change by VRChat avatar ID. Check vrc_state for the resulting avatar.",
                json!({"id":{"type":"string","minLength":41,"maxLength":41}}), Action::ChangeAvatar);
        }
        for (path, &kind) in &access.extra {
            let Some((_, name, spec)) = extra_fields(path, kind) else {
                continue;
            };
            let desc = match path.as_str() {
                "/usercamera/Mode" => "Set camera mode (0 off, 1 photo, 2 stream, 3 emoji, 4 multilayer, 5 print, 6 drone). Cannot open a closed camera; open it in VRChat first.".into(),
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
}
