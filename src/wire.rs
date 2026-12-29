//! Local VRChat OSC transport. The destination is always this machine.
use crate::model::{PREFIX, Res, param};
use rosc::{OscMessage, OscPacket, OscType as Arg};
use serde_json::{Value, json};
use std::net::{Ipv4Addr, UdpSocket};
pub const LOCAL: Ipv4Addr = Ipv4Addr::LOCALHOST;

pub fn listen(port: u16) -> Res<UdpSocket> {
    let s = UdpSocket::bind((LOCAL, port))
        .or_else(|_| UdpSocket::bind((LOCAL, 0)))
        .map_err(|e| e.to_string())?;
    s.set_nonblocking(true).map_err(|e| e.to_string())?;
    Ok(s)
}
pub fn transmit(socket: &UdpSocket, port: u16, path: &str, args: Vec<Arg>) -> Res<()> {
    let data = rosc::encoder::encode(&OscPacket::Message(OscMessage {
        addr: path.to_owned(),
        args,
    }))
    .map_err(|e| e.to_string())?;
    socket
        .send_to(&data, (LOCAL, port))
        .map_err(|e| e.to_string())?;
    Ok(())
}
pub fn decode(data: &[u8]) -> Option<Vec<OscMessage>> {
    // Validate element boundaries and nesting before decoding untrusted bundles.
    fn visit(data: &[u8], depth: usize, list: &mut Vec<OscMessage>) -> Option<()> {
        if !data.len().is_multiple_of(4) || depth > 8 || list.len() >= 512 {
            return None;
        }
        if data.starts_with(b"#bundle\0") {
            let mut tail = data.get(16..)?;
            while !tail.is_empty() {
                let size = u32::from_be_bytes(tail.get(..4)?.try_into().ok()?) as usize;
                visit(tail.get(4..4 + size)?, depth + 1, list)?;
                tail = tail.get(4 + size..)?;
            }
        } else {
            if !data.starts_with(b"/") || data.iter().filter(|x| **x == b'[').count() > 32 {
                return None;
            }
            let ([], OscPacket::Message(m)) = rosc::decoder::decode_udp(data).ok()? else {
                return None;
            };
            if m.addr.len() > 512 || m.args.len() > 64 {
                return None;
            }
            list.push(m);
        }
        Some(())
    }
    let mut out = vec![];
    visit(data, 0, &mut out)?;
    Some(out)
}
pub fn as_json(a: &Arg) -> Value {
    match a {
        Arg::Int(v) => json!(v),
        Arg::Float(v) => json!(v),
        Arg::Double(v) => json!(v),
        Arg::Bool(v) => json!(v),
        Arg::Long(v) => json!(v),
        Arg::Blob(v) => json!(format!("{} bytes", v.len())),
        Arg::String(v) => json!(v.chars().take(512).collect::<String>()),
        _ => Value::Null,
    }
}
pub fn float(v: &Value) -> Res<f32> {
    v.as_f64()
        .map(|v| v as f32)
        .filter(|v| v.is_finite())
        .ok_or_else(|| "Expected finite number".into())
}
pub const BUTTONS: &[&str] = &[
    "MoveForward",
    "MoveBackward",
    "MoveLeft",
    "MoveRight",
    "LookLeft",
    "LookRight",
    "Jump",
    "Run",
    "ComfortLeft",
    "ComfortRight",
    "DropRight",
    "UseRight",
    "GrabRight",
    "DropLeft",
    "UseLeft",
    "GrabLeft",
    "PanicButton",
    "QuickMenuToggleLeft",
    "QuickMenuToggleRight",
    "ToggleSitStand",
    "AFKToggle",
    "Voice",
];
pub const AXES: &[&str] = &[
    "Vertical",
    "Horizontal",
    "LookHorizontal",
    "LookVertical",
    "UseAxisRight",
    "GrabAxisRight",
    "MoveHoldFB",
    "SpinHoldCwCcw",
    "SpinHoldUD",
    "SpinHoldLR",
];
pub const EYES: &[(&str, &[&str])] = &[
    ("EyesClosedAmount", &["value"]),
    ("CenterPitchYaw", &["pitch", "yaw"]),
    ("CenterPitchYawDist", &["pitch", "yaw", "distance"]),
    ("CenterVec", &["x", "y", "z"]),
    ("CenterVecFull", &["x", "y", "z"]),
    (
        "LeftRightPitchYaw",
        &["left_pitch", "left_yaw", "right_pitch", "right_yaw"],
    ),
    (
        "LeftRightVec",
        &[
            "left_x", "left_y", "left_z", "right_x", "right_y", "right_z",
        ],
    ),
];
/// VRChat's face tracking input. Unlike the gaze addresses above, it has
/// separate values for each eye and eyelid.
pub const FACE: &str = "/tracking/face/v1";
const FACE_KEYS: usize = 102;
/// The angle that fills a gaze key. The avatar decides how far its eyes turn.
const FACE_ANGLE: f32 = 45.;

/// Left pitch and yaw, right pitch and yaw in degrees, then how far the left
/// and right eyelids are closed.
fn face(args: &[Value]) -> Res<Vec<Arg>> {
    let values = args.iter().map(float).collect::<Res<Vec<_>>>()?;
    let &[
        left_pitch,
        left_yaw,
        right_pitch,
        right_yaw,
        left_lid,
        right_lid,
    ] = values.as_slice()
    else {
        return Err("Check OSC address, argument count and range".into());
    };
    if ![left_lid, right_lid]
        .iter()
        .all(|lid| (0.0..=1.0).contains(lid))
    {
        return Err("Blink range is 0–1".into());
    }
    let byte = |amount: f32| (amount.clamp(0., 1.) * 255.).round() as u8;
    let mut keys = face_neutral();
    // Right: out, in, up, down. Left: the same, but outward is the other way.
    for (first, pitch, out) in [(0, right_pitch, right_yaw), (4, left_pitch, -left_yaw)] {
        for (key, angle) in [out, -out, -pitch, pitch].into_iter().enumerate() {
            keys[first + key] = byte(angle / FACE_ANGLE);
        }
    }
    keys[8] = byte(right_lid);
    keys[9] = byte(left_lid);
    Ok(vec![Arg::Blob(keys)])
}
pub fn face_neutral() -> Vec<u8> {
    vec![0; FACE_KEYS]
}
pub const TRACKERS: &[&str] = &["head", "1", "2", "3", "4", "5", "6", "7", "8"];

pub fn direct(path: &str, args: &[Value]) -> Res<Vec<Arg>> {
    if path == FACE {
        return face(args);
    }
    if path.strip_prefix(PREFIX).is_some_and(param) && args.len() == 1 {
        return Ok(vec![match &args[0] {
            Value::Bool(b) => Arg::Bool(*b),
            v if v.is_i64() => Arg::Int(
                v.as_i64()
                    .unwrap()
                    .try_into()
                    .map_err(|_| "Expected int32")?,
            ),
            v => Arg::Float(float(v)?),
        }]);
    }
    if path == "/avatar/eyeheight" && args.len() == 1 {
        let f = float(&args[0])?;
        if (0.1..=100.).contains(&f) {
            return Ok(vec![Arg::Float(f)]);
        }
    }
    let count = if let Some(rest) = path.strip_prefix("/tracking/trackers/") {
        let (n, coord) = rest.split_once('/').ok_or("Unknown tracker")?;
        if TRACKERS.contains(&n) && matches!(coord, "position" | "rotation") {
            3
        } else {
            0
        }
    } else {
        path.strip_prefix("/tracking/eye/")
            .and_then(|n| EYES.iter().find(|(eye, _)| *eye == n))
            .map_or(0, |(_, fields)| fields.len())
    };
    if count == 0 || count != args.len() {
        return Err("Check OSC address, argument count and range".into());
    }
    if count == 1 && !(0.0..=1.0).contains(&float(&args[0])?) {
        return Err("Blink range is 0–1".into());
    }
    let mut values = args.iter().map(float).collect::<Res<Vec<_>>>()?;
    // VRChat expects unit vectors here. Only CenterVecFull has a length.
    if path.ends_with("/CenterVec") || path.ends_with("/LeftRightVec") {
        for eye in values.chunks_mut(3) {
            let length = eye.iter().map(|v| v * v).sum::<f32>().sqrt();
            if !length.is_normal() {
                return Err("A gaze direction needs a length".into());
            }
            eye.iter_mut().for_each(|v| *v /= length);
        }
    }
    Ok(values.into_iter().map(Arg::Float).collect())
}
