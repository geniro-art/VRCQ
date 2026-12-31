//! Local development server. Only the preview example links this code.
use vrcq::logo;
#[path = "../../tools/ui.rs"]
mod template;
use serde_json::{Value, json};
use std::{
    fs,
    hash::{DefaultHasher, Hash, Hasher},
    io::{self, Cursor},
    net::{Ipv4Addr, UdpSocket},
    time::Duration,
};
pub use template::installer;
use tiny_http::{Header, Method, Request, Response, Server};
use vrcq::{model::Kind, query::Access, runtime::Runtime};

type Reply = Response<Cursor<Vec<u8>>>;

fn revision(text: &str) -> String {
    let mut hash = DefaultHasher::new();
    text.hash(&mut hash);
    format!("{:x}", hash.finish())
}

fn ui(url: &str) -> io::Result<Reply> {
    let css = fs::read_to_string("ui/style.css")?;
    // Include the bridge in the page revision so an open WebView picks up a
    // rebuilt preview server even if the production UI hasn't changed.
    let bridge = fs::read_to_string("ui/dist/preview.js")?;
    let page =
        template::page()?.replacen("<script>", &format!("<script>{bridge}</script><script>"), 1);
    let version = format!("{}-{}", revision(&page), revision(&css));
    if url != "/" {
        if url == format!("/watch/{version}") {
            return Ok(Response::from_string("").with_status_code(204));
        }
        return Ok(Response::from_string(
            json!({"version":version,"css":css}).to_string(),
        ));
    }
    let body = page
        .replacen(
            "default-src 'none';",
            "default-src 'none'; connect-src 'self';",
            1,
        )
        .replacen("<title>VRCQ</title>", "<title>VRCQ · Preview</title>", 1)
        .replacen("__VERSION__", &version, 1)
        .replace("/*STYLES*/", &css);
    Ok(Response::from_string(body)
        .with_header(Header::from_bytes("Content-Type", "text/html; charset=utf-8").unwrap()))
}

fn demo_avatar(app: &mut Runtime, port: u16) {
    let mut access = Access {
        avatar_name: Some("Sample".into()),
        dolly_import: true,
        eye_height_writable: true,
        ..Default::default()
    };
    for (key, value) in json!({
        "Mode":2, "Capture":null, "CaptureDelayed":null, "Close":null,
        "Streaming":true, "LookAtMe":true, "Lock":false, "SmoothMovement":true,
        "Environment":true, "LocalPlayer":true, "RemotePlayer":false, "GreenScreen":false,
        "OrientationIsLandscape":true, "AutoLevelPitch":false, "AutoLevelRoll":true,
        "ShowUIInCamera":false, "ShowFocus":false, "AudioFromCamera":false,
        "Flying":false, "RollWhileFlying":false, "DollyPathsStayVisible":false,
        "TriggerTakesPhotos":true, "FlingToClose":false,
        "Zoom":55.0, "Exposure":0.0, "FocalDistance":1.5, "Aperture":15.0,
        "Hue":120.0, "Saturation":100.0, "Lightness":50.0,
        "LookAtMeXOffset":0.0, "LookAtMeYOffset":0.0, "FlySpeed":3.0,
        "TurnSpeed":1.0, "SmoothingStrength":2.0, "PhotoRate":1.0, "Duration":10.0
    })
    .as_object()
    .unwrap()
    {
        let path = format!("/usercamera/{key}");
        let kind = if value.is_null() {
            Kind::Hold
        } else if value.is_boolean() {
            Kind::Toggle
        } else if value.is_i64() {
            Kind::Int
        } else {
            Kind::Float
        };
        access.extra.insert(path.clone(), kind);
        if !value.is_null() {
            access.telemetry.insert(path, json!([value]));
        }
    }
    access
        .telemetry
        .insert("/avatar/eyeheight".into(), json!([1.6]));
    access.telemetry.insert(
        "/usercamera/Pose".into(),
        json!([1.0, 1.5, -2.0, 0.0, 30.0, 0.0]),
    );
    access.extra.insert("/dolly/Play".into(), Kind::Toggle);
    access.extra.insert("/dolly/PlayDelayed".into(), Kind::Int);
    access
        .telemetry
        .insert("/dolly/Play".into(), json!([false]));
    // Simulate OSCQuery permissions, including both registered and unbound controls.
    access.writable = [
        "Basic/Hold",
        "Sample/Action",
        "VRCEmote",
        "Outfit/Jacket",
        "Accessories/Glasses",
        "Expression",
        "EyesMood",
        "VRCQ_SK_L_0123456789abcdef",
        "VRCQ_SK_G_fedcba9876543210",
        "VRCQ_OB_L_0123456789abcdef",
        "VRCQ_OB_L_1123456789abcdef",
        "VRCQ_OB_G_2123456789abcdef",
        "FX/Sparkle",
        "FX/Intensity",
        "Face/X",
        "Face/Y",
        "Fx/Up",
        "Fx/Right",
        "Fx/Down",
        "Fx/Left",
    ]
    .map(String::from)
    .into();
    access.unknown = ["FX/Sparkle".into(), "FX/Intensity".into()].into();
    app.engine.discovered_tree(
        port,
        Some("avtr_00000000-0000-4000-8000-000000000001".into()),
        [
            ("Basic/Hold".into(), json!(false)),
            ("Sample/Action".into(), json!(0)),
            ("VRCEmote".into(), json!(0)),
            ("Sample/Tool".into(), json!(2)),
            ("Sample/On".into(), json!(true)),
            ("VRMode".into(), json!(0)),
            ("Outfit/Jacket".into(), json!(true)),
            ("Accessories/Glasses".into(), json!(false)),
            ("Expression".into(), json!(0)),
            ("EyesMood".into(), json!(0.25)),
            ("VRCQ_SK_L_0123456789abcdef".into(), json!(0.25)),
            ("VRCQ_SK_G_fedcba9876543210".into(), json!(0.0)),
            ("VRCQ_OB_L_0123456789abcdef".into(), json!(true)),
            ("VRCQ_OB_L_1123456789abcdef".into(), json!(false)),
            ("VRCQ_OB_G_2123456789abcdef".into(), json!(true)),
            ("FX/Sparkle".into(), json!(false)),
            ("FX/Intensity".into(), json!(0.0)),
            ("Face/X".into(), json!(0.0)),
            ("Face/Y".into(), json!(0.0)),
            ("Fx/Up".into(), json!(0.0)),
            ("Fx/Right".into(), json!(0.0)),
            ("Fx/Down".into(), json!(0.0)),
            ("Fx/Left".into(), json!(0.0)),
        ]
        .into(),
        access,
    );
}

fn ipc(app: &mut Runtime, port: u16, running: &mut Vec<u16>, message: Value) -> Value {
    match message["op"].as_str() {
        Some("settings") if !message["port"].is_null() => {
            json!({"error": "Preview uses a private OSC receiver."})
        }
        _ => {
            // The browser simulates profile launches. Never start a process
            // from the development server or send anything to a game port.
            let mut reply = if message["op"] == "launchVrchat" {
                let Some(p) = app
                    .engine
                    .launch_profiles()
                    .iter()
                    .find(|p| message["profile"] == p.id)
                else {
                    return json!({"error":"Unknown profile"});
                };
                if !running.contains(&p.id) {
                    running.push(p.id);
                }
                json!({"data":null})
            } else {
                app.request(&message)
            };
            let connected = Some(app.engine.active_profile())
                .filter(|id| app.engine.wants_osc() && running.contains(id));
            if message["op"] == "state" {
                reply["data"]["runningProfiles"] = json!(running);
                reply["data"]["connectedProfiles"] = json!(Vec::from_iter(connected));
                if let Some(id) = connected {
                    reply["data"]["sourceProfile"] = json!(id);
                }
            } else if matches!(message["op"].as_str(), Some("settings" | "launchVrchat"))
                && connected.is_some()
                && app.request(&json!({"op":"state"}))["data"]["connected"] != true
            {
                demo_avatar(app, port);
            }
            reply
        }
    }
}

fn header<'a>(req: &'a Request, name: &'static str) -> Option<&'a str> {
    req.headers()
        .iter()
        .find(|h| h.field.equiv(name))
        .map(|h| h.value.as_str())
}

pub fn serve(app: &mut Runtime, port: u16) {
    let server = Server::http((Ipv4Addr::LOCALHOST, port)).expect("Cannot start preview");
    let host = server.server_addr().to_string();
    let origin = format!("http://{host}");
    // The simulated engine still sends OSC. Reserve its destination for this process.
    let sink = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let target = sink.local_addr().unwrap().port();
    app.request(&json!({"op":"settings","locale":"ja"}));
    demo_avatar(app, target);
    let mut running = vec![0];
    println!("VRCQ preview  {origin}/  (Ctrl+C to stop)");
    loop {
        app.tick();
        let Some(mut req) = server.recv_timeout(Duration::from_millis(20)).unwrap() else {
            continue;
        };
        let reply = if header(&req, "Host") != Some(&host) {
            Response::from_string("Forbidden").with_status_code(403)
        } else {
            match (req.method(), req.url()) {
                (Method::Get, url) if url == "/" || url.starts_with("/watch/") => {
                    if let Some(view) = header(&req, "X-VRCQ-Ready") {
                        println!("Preview rendered: {view:.80}");
                    }
                    ui(url).unwrap_or_else(|e| {
                        Response::from_string(e.to_string()).with_status_code(503)
                    })
                }
                (Method::Post, "/ipc")
                    if header(&req, "Origin") == Some(&origin)
                        && req
                            .body_length()
                            .is_some_and(|n| n <= vrcq::model::MAX_MESSAGE) =>
                {
                    match serde_json::from_reader(req.as_reader()) {
                        Ok(msg) => {
                            Response::from_string(ipc(app, target, &mut running, msg).to_string())
                        }
                        Err(_) => Response::from_string("Invalid request").with_status_code(400),
                    }
                }
                _ => Response::from_string("Not found").with_status_code(404),
            }
        };
        let _ = req
            .respond(reply.with_header(Header::from_bytes("Cache-Control", "no-store").unwrap()));
    }
}
