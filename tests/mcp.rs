// Real HTTP, SSE, stdio and OSC over loopback, with a private profile and UDP sink.
use rosc::OscType::{self, *};
use serde_json::{Value, json};
use std::{
    fs,
    io::{BufRead, BufReader, Read, Write},
    net::{TcpListener, TcpStream, UdpSocket},
    path::PathBuf,
    process::{Command, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::Duration,
};
use vrcq::{
    runtime::Runtime,
    wire::{LOCAL, decode, transmit},
};

const AV: &str = "avtr_00000000-0000-4000-8000-000000000001";
const TIMEOUT: Duration = Duration::from_secs(3);

struct App {
    root: PathBuf,
    port: u16,
    auth: std::string::String,
    udp: UdpSocket,
    rt: Arc<Mutex<Runtime>>,
    stop: Arc<AtomicBool>,
    worker: Option<thread::JoinHandle<()>>,
}

impl App {
    fn new() -> Self {
        let udp = UdpSocket::bind((LOCAL, 0)).unwrap();
        udp.set_read_timeout(Some(TIMEOUT)).unwrap();
        let osc = udp.local_addr().unwrap().port();
        // The UDP port is held for the whole test, so the name is unique.
        let root = std::env::temp_dir().join(format!("vrcq-mcp-{}-{osc}", std::process::id()));
        let dir = root.join("VRCQ");
        let presets = dir.join("Manifests");
        fs::create_dir_all(&presets).unwrap();
        for file in ["Basic.vrcq.json", "Lantern.vrcq.json", "Sample.vrcq.json"] {
            fs::copy(format!("examples/{file}"), presets.join(file)).unwrap();
        }
        let mut rt = Runtime::new(dir.clone(), true).unwrap();
        assert_eq!(
            rt.request(&json!({"op":"state"}))["data"]["mcpRunning"],
            false
        );
        let state = json!({"op":"state"});
        // Another test can take the port between the drop and the bind.
        let port = (0..10)
            .find_map(|_| {
                let tcp = TcpListener::bind((LOCAL, 0)).unwrap();
                let port = tcp.local_addr().unwrap().port();
                let settings = json!({"op":"settings","mcpPort":port,"mcp":true,"port":osc});
                // Port conflicts are visible to the UI and never take down OSC.
                rt.request(&settings);
                let blocked = rt.request(&state);
                assert_eq!(blocked["data"]["mcpRunning"], false);
                assert!(!blocked["data"]["mcpError"].as_str().unwrap().is_empty());
                drop(tcp);
                rt.request(&settings);
                (rt.request(&state)["data"]["mcpRunning"] == true).then_some(port)
            })
            .expect("MCP did not start on a free port");
        let auth = format!(
            "Bearer {}",
            fs::read_to_string(dir.join("mcp.token")).unwrap()
        );
        rt.engine.discovered(
            osc,
            Some(AV.into()),
            [
                ("Basic/Hold".into(), json!(false)),
                ("Sample/Action".into(), json!(0)),
                ("Sample/Tool".into(), json!(1)),
                ("Sample/On".into(), json!(true)),
                ("Lantern/Light".into(), json!(false)),
                ("VRMode".into(), json!(0)),
            ]
            .into(),
        );
        let rt = Arc::new(Mutex::new(rt));
        let stop = Arc::new(AtomicBool::new(false));
        let worker = {
            let rt = rt.clone();
            let stop = stop.clone();
            thread::spawn(move || {
                while !stop.load(Ordering::Relaxed) {
                    rt.lock().unwrap().tick();
                    thread::sleep(Duration::from_millis(3));
                }
                rt.lock().unwrap().tick_shutdown();
            })
        };
        Self {
            root,
            port,
            auth,
            udp,
            rt,
            stop,
            worker: Some(worker),
        }
    }

    fn ui(&self, v: Value) -> Value {
        let r = self.rt.lock().unwrap().request(&v);
        assert!(r.get("error").is_none(), "{r}");
        r["data"].clone()
    }
    fn send(&self, path: &str, arg: OscType) {
        let port = self.rt.lock().unwrap().engine.receive_port();
        transmit(&self.udp, port, path, vec![arg]).unwrap();
    }
    fn expect(&self, path: &str, args: &[OscType]) {
        let mut buf = [0; 2048];
        let (n, _) = self.udp.recv_from(&mut buf).unwrap();
        let m = decode(&buf[..n]).unwrap().remove(0);
        assert_eq!(m.addr, path);
        assert_eq!(m.args, args);
    }
    fn socket(&self) -> TcpStream {
        let s = TcpStream::connect((LOCAL, self.port)).unwrap();
        s.set_read_timeout(Some(TIMEOUT)).unwrap();
        s
    }
    fn stream(&self, path: &str) -> BufReader<TcpStream> {
        let mut s = self.socket();
        write!(s, "GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nAuthorization: {}\r\nAccept: text/event-stream\r\n\r\n",self.port,self.auth).unwrap();
        let mut s = BufReader::new(s);
        assert!(
            s.by_ref()
                .lines()
                .next()
                .unwrap()
                .unwrap()
                .contains("200 OK")
        );
        s
    }
    fn rpc(&self, msg: Value) -> Value {
        let client: ureq::Agent = ureq::Agent::config_builder()
            .proxy(None)
            .timeout_global(Some(TIMEOUT))
            .build()
            .into();
        let mut res = client
            .post(format!("http://127.0.0.1:{}/mcp", self.port))
            .header("Authorization", &self.auth)
            .header("Content-Type", "application/json")
            .send(msg.to_string())
            .unwrap();
        if res.status() == 202 {
            return Value::Null;
        }
        let reply: Value = serde_json::from_slice(&res.body_mut().read_to_vec().unwrap()).unwrap();
        assert_eq!(reply["id"], msg["id"]);
        reply
    }
    fn call(&self, name: &str, args: Value) -> Value {
        self.rpc(json!({"jsonrpc":"2.0","id":"q","method":"tools/call","params":{"name":name,"arguments":args}}))
    }
    fn ok(&self, name: &str, args: Value) -> Value {
        let reply = self.call(name, args);
        assert_eq!(reply["result"]["isError"], false, "{reply}");
        reply["result"]["structuredContent"].clone()
    }
    fn tools(&self) -> Vec<Value> {
        self.rpc(json!({"jsonrpc":"2.0","id":3,"method":"tools/list"}))["result"]["tools"]
            .as_array()
            .unwrap()
            .clone()
    }
}
impl Drop for App {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        self.worker.take().unwrap().join().unwrap();
        fs::remove_dir_all(&self.root).unwrap();
    }
}
fn event(s: &mut BufReader<TcpStream>) -> Value {
    s.lines()
        .map(Result::unwrap)
        .find_map(|l| {
            l.strip_prefix("data: ")
                .map(|v| serde_json::from_str(v).unwrap())
        })
        .unwrap()
}
fn tool<'a>(tools: &'a [Value], part: &str) -> &'a str {
    tools
        .iter()
        .find_map(|t| t["name"].as_str().filter(|s| s.contains(part)))
        .unwrap()
}

#[test]
fn mcp_request_can_arrive_across_ticks() {
    let app = App::new();
    let mut socket = app.socket();
    let body = r#"{"jsonrpc":"2.0","id":1,"method":"ping"}"#;
    write!(
        socket,
        "POST /mcp HTTP/1.1\r\nHost: 127.0.0.1:{}\r\n",
        app.port
    )
    .unwrap();
    thread::sleep(Duration::from_millis(80));
    write!(
        socket,
        "Authorization: {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n",
        app.auth,
        body.len()
    )
    .unwrap();
    thread::sleep(Duration::from_millis(80));
    socket.write_all(body.as_bytes()).unwrap();
    let mut reply = std::string::String::new();
    socket.read_to_string(&mut reply).unwrap();
    assert!(reply.starts_with("HTTP/1.1 200 OK"), "{reply}");
    let json: Value = serde_json::from_str(reply.split_once("\r\n\r\n").unwrap().1).unwrap();
    assert_eq!(json["result"], json!({}));
}

#[test]
fn transport_authentication_and_command_boundary() {
    let app = App::new();
    for (host, origin, token, code) in [
        ("localhost", "", "", "401"),
        ("other", "", "ok", "403"),
        ("127.0.0.1", "Origin: https://example.org\r\n", "ok", "403"),
    ] {
        let mut s = app.socket();
        let auth = if token == "ok" {
            app.auth.as_str()
        } else {
            "wrong"
        };
        write!(
            s,
            "GET /events HTTP/1.1\r\nHost: {host}:{}\r\n{origin}Authorization: {auth}\r\n\r\n",
            app.port
        )
        .unwrap();
        assert!(
            BufReader::new(s)
                .lines()
                .next()
                .unwrap()
                .unwrap()
                .contains(code)
        );
    }
    let init=app.rpc(json!({"jsonrpc":"2.0","id":0,"method":"initialize","params":{"protocolVersion":"2025-06-18"}}));
    assert_eq!(init["result"]["protocolVersion"], "2025-06-18");
    assert_eq!(init["result"]["capabilities"]["tools"]["listChanged"], true);
    assert!(
        app.rpc(json!({"jsonrpc":"2.0","method":"notifications/initialized"}))
            .is_null()
    );
    assert!(
        app.rpc(json!({"jsonrpc":"2.0","method":"tools/call","params":{"name":"vrc_jump"}}))
            .is_null()
    );
    for (name, args) in [
        ("settings", json!({"mcp":false})),
        ("direct", json!({"name":"/input/Jump"})),
        ("vrc_jump", json!({"duration_ms":5001})),
        ("vrc_jump", json!({"duration_ms":0.5})),
        ("vrc_look_horizontal", json!({"value":1.2})),
        ("vrc_vertical", json!({})),
        ("vrc_voice", json!({"name":"Jump"})),
        ("vrc_chat_send", json!({"text":false})),
    ] {
        assert_eq!(app.call(name, args)["error"]["code"], -32602);
    }
    let state = app.ok("vrc_state", json!({}));
    assert_eq!(state["tx"], 0);
    for key in ["config", "log", "library", "token"] {
        assert!(state.get(key).is_none());
    }
    app.ui(json!({"op":"settings","osc":false}));
    assert_eq!(app.call("vrc_jump", json!({}))["result"]["isError"], true);
    assert_eq!(app.ok("vrc_state", json!({}))["connected"], false);
    app.ui(json!({"op":"settings","mcp":false}));
    assert!(TcpStream::connect((LOCAL, app.port)).is_err());
}

#[test]
fn timed_view_movement_tracking_chat_and_local_takeover() {
    let app = App::new();
    for (name, sign) in [("vrc_look_up", 1.), ("vrc_look_down", -1.)] {
        app.ok(name, json!({"duration_ms":40}));
        app.expect("/input/LookVertical", &[Float(sign)]);
        app.expect("/input/LookVertical", &[Float(0.)]);
    }
    app.ok(
        "vrc_look_horizontal",
        json!({"value":-0.75,"duration_ms":50}),
    );
    app.expect("/input/LookHorizontal", &[Float(-0.75)]);
    app.expect("/input/LookHorizontal", &[Float(0.)]);
    app.ok("vrc_look_vertical", json!({"value":1,"duration_ms":5000}));
    app.expect("/input/LookVertical", &[Float(1.)]);
    app.ok("vrc_move_forward", json!({"duration_ms":5000}));
    app.expect("/input/MoveForward", &[Int(1)]);
    app.ui(json!({"op":"blur"}));
    assert_eq!(
        app.ok("vrc_state", json!({}))["mcpHeld"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    app.ui(json!({"op":"button","name":"MoveForward","value":true}));
    app.expect("/input/MoveForward", &[Int(0)]);
    app.expect("/input/MoveForward", &[Int(1)]);
    assert_eq!(
        app.call("vrc_move_forward", json!({}))["result"]["isError"],
        true
    );
    app.ok("vrc_stop", json!({}));
    app.expect("/input/LookVertical", &[Float(0.)]);
    assert_eq!(
        app.ui(json!({"op":"state"}))["held"],
        json!(["/input/MoveForward"])
    );
    app.ui(json!({"op":"blur"}));
    app.expect("/input/MoveForward", &[Int(0)]);
    app.ok("vrc_tracker_8_rotation", json!({"x":1,"y":2,"z":3}));
    app.expect(
        "/tracking/trackers/8/rotation",
        &[Float(1.), Float(2.), Float(3.)],
    );
    app.ok("vrc_eye_center_pitch_yaw", json!({"yaw":15,"pitch":-5}));
    app.expect("/tracking/eye/CenterPitchYaw", &[Float(-5.), Float(15.)]);
    app.ok("vrc_chat_draft", json!({"text":"こんにちは"}));
    app.expect(
        "/chatbox/input",
        &[String("こんにちは".into()), Bool(false), Bool(false)],
    );
    assert_eq!(
        app.call("vrc_chat_send", json!({"text":"rate limit"}))["result"]["isError"],
        true
    );
    assert!(
        !app.ok("vrc_state", json!({}))
            .to_string()
            .contains("こんにちは")
    );
    app.ok("vrc_jump", json!({"duration_ms":5000}));
    app.expect("/input/Jump", &[Int(1)]);
    app.ui(json!({"op":"pause","value":true}));
    app.expect("/input/Jump", &[Int(0)]);
    assert_eq!(
        app.call("vrc_look_left", json!({}))["result"]["isError"],
        true
    );
}

#[test]
fn camera_releases_remote_gimmicks_and_rejects_new_presses() {
    let app = App::new();
    let tools = app.tools();
    let basic = tool(&tools, "pick_up");
    let light = tool(&tools, "lantern_light");
    let path = "/avatar/parameters/Basic/Hold";
    app.ok(basic, json!({"duration_ms":3000}));
    app.expect(path, &[Bool(true)]);
    app.send("/usercamera/Mode", Int(1));
    app.expect(path, &[Bool(false)]);
    let state = app.ok("vrc_state", json!({}));
    assert_eq!(state["cameraOpen"], true);
    assert_eq!(state["mcpHeld"], json!([]));
    for (name, args) in [(basic, json!({})), (light, json!({"value":true}))] {
        let reply = app.call(name, args);
        assert_eq!(reply["result"]["isError"], true, "{reply}");
    }
    app.ui(json!({"op":"pauseGimmicksWithCamera","value":false}));
    let state = app.ok("vrc_state", json!({}));
    assert_eq!(state["cameraOpen"], true);
    assert_eq!(state["gimmicksPausedByCamera"], false);
    app.ok(basic, json!({"duration_ms":3000}));
    app.expect(path, &[Bool(true)]);
    app.ui(json!({"op":"pauseGimmicksWithCamera","value":true}));
    app.expect(path, &[Bool(false)]);
    assert_eq!(
        app.ok("vrc_state", json!({}))["gimmicksPausedByCamera"],
        true
    );
    app.send("/usercamera/Mode", Int(0));
    app.rt.lock().unwrap().tick();
    assert_eq!(app.ok("vrc_state", json!({}))["cameraOpen"], false);
    app.ok(light, json!({"value":true}));
    app.expect("/avatar/parameters/Lantern/Light", &[Bool(true)]);
}

#[test]
fn avatar_tools_state_stream_and_stale_calls() {
    let app = App::new();
    let mut changes = app.stream("/mcp");
    let mut frames = app.stream("/events");
    assert_eq!(event(&mut frames)["avatar"], AV);
    let head = "/tracking/vrsystem/head/pose";
    let port = app.rt.lock().unwrap().engine.receive_port();
    transmit(&app.udp, port, head, vec![Float(0.5); 6]).unwrap();
    assert_eq!(
        event(&mut frames)["telemetry"][head],
        json!([0.5, 0.5, 0.5, 0.5, 0.5, 0.5])
    );
    let tools = app.tools();
    let basic = tool(&tools, "pick_up");
    app.ok(basic, json!({"duration_ms":50}));
    app.expect("/avatar/parameters/Basic/Hold", &[Bool(true)]);
    app.expect("/avatar/parameters/Basic/Hold", &[Bool(false)]);
    let set = tool(&tools, "lantern_light");
    app.ok(set, json!({"value":true}));
    let path = "/avatar/parameters/Lantern/Light";
    app.expect(path, &[Bool(true)]);
    assert_eq!(
        app.ok("vrc_state", json!({}))["params"]["Lantern/Light"],
        false
    );
    app.send(path, Bool(true));
    while event(&mut frames)["params"]["Lantern/Light"] != true {}
    app.send(path, Bool(false));
    while event(&mut frames)["params"]["Lantern/Light"] != false {}
    assert_eq!(
        app.ok("vrc_state", json!({"prefix":"Lantern/"}))["params"],
        json!({"Lantern/Light":false})
    );
    app.ok(tool(&tools, "lantern_glow"), json!({"value":0.25}));
    app.expect("/avatar/parameters/Lantern/Glow", &[Float(0.25)]);
    assert_eq!(
        app.call(tool(&tools, "lantern_glow"), json!({"value":3}))["error"]["code"],
        -32602
    );
    let aim = tool(&tools, "sample_raise");
    app.ok(aim, json!({"duration_ms":3000}));
    let lr = "/avatar/parameters/Sample/Action";
    app.expect(lr, &[Int(2)]);
    app.ok(tool(&tools, "sample_use"), json!({}));
    app.expect(lr, &[Int(4)]);
    app.expect(lr, &[Int(2)]);
    app.ui(json!({"op":"profile","name":"Sample","value":false}));
    app.expect(lr, &[Int(0)]);
    assert_eq!(
        event(&mut changes)["method"],
        "notifications/tools/list_changed"
    );
    assert!(
        app.tools()
            .iter()
            .all(|t| !t["name"].as_str().unwrap().contains("sample"))
    );
    assert_eq!(app.call(aim, json!({}))["error"]["code"], -32602);
    app.ok(basic, json!({"duration_ms":3000}));
    app.expect("/avatar/parameters/Basic/Hold", &[Bool(true)]);
    app.send(
        "/avatar/change",
        String("avtr_00000000-0000-4000-8000-000000000002".into()),
    );
    app.expect("/avatar/parameters/Basic/Hold", &[Bool(false)]);
    assert_eq!(
        event(&mut changes)["method"],
        "notifications/tools/list_changed"
    );
    assert_eq!(app.call(basic, json!({}))["error"]["code"], -32602);
}

#[test]
fn stdio_proxy_forwards_rpc() {
    let app = App::new();
    // The target test may be running on Windows from a WSL cross-build.
    let exe = std::env::current_exe().unwrap();
    let binary = exe
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join(format!("vrcq{}", std::env::consts::EXE_SUFFIX));
    let mut child = Command::new(binary)
        .env("LOCALAPPDATA", &app.root)
        .arg("--mcp-stdio")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
    for msg in [
        json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25"}}),
        json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
        json!({"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"vrc_state"}}),
    ] {
        writeln!(input, "{msg}").unwrap();
    }
    let mut read = || serde_json::from_str::<Value>(&lines.next().unwrap().unwrap()).unwrap();
    assert_eq!(read()["id"], 1);
    assert_eq!(read()["result"]["structuredContent"]["avatar"], AV);
    drop(input);
    assert!(child.wait().unwrap().success());
}

fn shot() -> Value {
    json!({"duration_ms":400,"recording":"dolly","camera":[
        {"at_ms":0,"position":[0,1.5,2],"rotation":[0,180,0]},
        {"at_ms":400,"position":[0,1.6,1],"rotation":[0,180,0],"zoom":30}
    ],"events":[
        {"at_ms":150,"tool":"vrc_look_left","arguments":{"duration_ms":5000}},
        {"at_ms":0,"tool":"param:Lantern/Light","arguments":{"value":true}}
    ]})
}

#[test]
fn camera_panel_and_mcp_share_validated_osc_controls() {
    use vrcq::{model::Kind, query::Access};
    let app = App::new();
    app.rt.lock().unwrap().engine.discovered_tree(
        app.udp.local_addr().unwrap().port(),
        Some(AV.into()),
        Default::default(),
        Access {
            extra: [
                ("/usercamera/Zoom".into(), Kind::Float),
                ("/usercamera/Capture".into(), Kind::Hold),
                ("/dolly/Play".into(), Kind::Toggle),
                ("/input/ShowDebugInfo2".into(), Kind::Hold),
            ]
            .into(),
            telemetry: [("/usercamera/Zoom".into(), json!([45.0]))].into(),
            ..Default::default()
        },
    );
    let state = json!({"op":"state","camera":true});
    let controls = app.ui(state.clone())["camera"].clone();
    assert_eq!(controls.as_object().unwrap().len(), 3);
    assert_eq!(controls["Zoom"]["value"], 45.);
    assert_eq!(controls["Zoom"]["schema"]["maximum"], 150.);
    for invalid in [
        json!({"op":"camera","name":"vrc_camera_zoom","args":{"value":151}}),
        json!({"op":"camera","name":"vrc_look_left","args":{}}),
        json!({"op":"camera","name":"vrc_dolly_play","args":{"value":1}}),
        json!({"op":"camera","name":"timeline_create","args":{}}),
        json!({"op":"obsConnect","value":"no-secrets-in-preview","port":4455}),
        json!({"op":"obsConnect","port":65536}),
    ] {
        assert!(
            app.rt
                .lock()
                .unwrap()
                .request(&invalid)
                .get("error")
                .is_some()
        );
    }
    assert_eq!(app.ui(state.clone())["tx"], 0);
    app.ui(json!({"op":"camera","name":controls["Zoom"]["tool"],"args":{"value":70}}));
    app.expect("/usercamera/Zoom", &[Float(70.)]);
    app.ok("vrc_camera_zoom", json!({"value":85}));
    app.expect("/usercamera/Zoom", &[Float(85.)]);
    assert_eq!(app.ui(state)["camera"]["Zoom"]["value"], 85.);
    app.ui(json!({"op":"camera","name":"vrc_camera_capture","args":{}}));
    app.expect("/usercamera/Capture", &[Bool(true)]);
    app.expect("/usercamera/Capture", &[Bool(false)]);
}

#[test]
fn change_recording_mode_without_sending_or_reusing_a_stale_id() {
    let app = App::new();
    let previous = app.ok("timeline_create", shot())["id"].clone();
    let staged = app.ok(
        "timeline_set_recording",
        json!({"id":previous,"recording":"none"}),
    );
    assert_ne!(previous, staged["id"]);
    assert_eq!(staged["recording"], "none");
    assert_eq!(
        app.call("timeline_play", json!({"id":previous}))["result"]["isError"],
        true
    );
    assert_eq!(app.ok("vrc_state", json!({}))["tx"], 0);
    assert!(app.tools().iter().all(|tool| {
        let name = tool["name"].as_str().unwrap();
        !name.starts_with("obs_") && !name.starts_with("recording_")
    }));
    assert_eq!(
        app.call(
            "timeline_set_recording",
            json!({"id":staged["id"],"recording":"obs"})
        )["error"]["code"],
        -32602
    );
    assert_eq!(
        app.ok("timeline_preview", json!({"id":staged["id"]}))["plan"]["recording"],
        "none"
    );
}

#[test]
fn invalid_plans_and_stale_ids_never_send() {
    let app = App::new();
    let id = app.ok("timeline_create", shot())["id"].clone();
    let args = json!({"id":id});
    let preview = app.ok("timeline_preview", args.clone());
    assert_eq!(preview["sent"], false);
    assert_eq!(preview["plan"], shot());
    assert_eq!(preview["dolly"][0]["Duration"], 0.4);
    assert_eq!(preview["dolly"][1]["Zoom"], 30.);
    for (p, v) in [
        ("/events/1/tool", json!("param:VRMode")),
        ("/events/1/tool", json!("recording_start")),
        ("/events/0", json!({"at_ms":0,"tool":"vrc_voice"})),
        ("/events/0", json!({"at_ms":0,"tool":"timeline_stop"})),
        ("/events/0/arguments/duration_ms", json!(6000)),
        ("/events/1/arguments/value", json!(1)),
        ("/events/1/at_ms", json!(400)),
        ("/camera/0/position", json!([0, 1])),
        ("/camera/1/at_ms", json!(300)),
        ("/camera/1/zoom", json!(151)),
        ("/recording", json!("stream")),
    ] {
        let mut bad = shot();
        *bad.pointer_mut(p).unwrap() = v;
        let r = app.call("timeline_create", bad);
        assert!(
            r["result"]["isError"] == true || r["error"]["code"] == -32602,
            "{p}: {r}"
        );
    }
    assert_eq!(app.ok("timeline_status", json!({}))["id"], id);
    app.ok("timeline_create", shot());
    assert_eq!(app.call("timeline_play", args)["result"]["isError"], true);
    assert_eq!(app.ok("vrc_state", json!({}))["tx"], 0);
}

#[test]
fn shot_imports_the_path_and_synchronizes_osc_and_recording() {
    let app = App::new();
    let expected = app.ok("camera_create_path", json!({"points":shot()["camera"]}));
    let p = app.ok("timeline_create", shot());
    app.ok("timeline_play", json!({"id":p["id"]}));
    app.expect("/dolly/Import", &[String(expected["dolly"].to_string())]);
    app.expect("/dolly/Play", &[Bool(true)]);
    app.expect("/avatar/parameters/Lantern/Light", &[Bool(true)]);
    let state = app.ok("timeline_status", json!({}));
    assert_eq!(state["phase"], "playing");
    assert_eq!(state["recording"], "dolly");
    assert!(state.get("obs").is_none());
    app.expect("/input/LookLeft", &[Int(1)]);
    app.expect("/input/LookLeft", &[Int(0)]);
    app.expect("/dolly/Play", &[Bool(false)]);
    app.expect("/avatar/parameters/Lantern/Light", &[Bool(false)]);
    let end = app.ok("vrc_state", json!({}));
    assert_eq!(end["timeline"]["phase"], "completed");
    assert_eq!(end["mcpHeld"], json!([]));
}

#[test]
fn schedule_rehearsal_stop_and_avatar_guards() {
    let app = App::new();
    let p=app.ok("timeline_create",json!({"duration_ms":4000,"recording":"none",
        "events":[{"at_ms":0,"tool":"vrc_vertical","arguments":{"value":0.25,"duration_ms":3000}}]}));
    let id = &p["id"];
    let start = json!({"id":id});
    for t in ["2020-01-01T00:00:00Z", "2099-01-01T20:00:00.000"] {
        assert_eq!(
            app.call("timeline_schedule", json!({"id":id,"start_at":t}))["result"]["isError"],
            true
        );
    }
    app.ok(
        "timeline_schedule",
        json!({"id":id,"start_at":"2099-01-01T20:00:00+09:00"}),
    );
    assert_eq!(app.ok("timeline_status", json!({}))["phase"], "scheduled");
    assert_eq!(
        app.call("timeline_play", start.clone())["result"]["isError"],
        true
    );
    app.ok("timeline_stop", json!({}));
    assert_eq!(app.ok("vrc_state", json!({}))["tx"], 0);
    app.ok("timeline_preview", json!({"id":id,"live":true}));
    app.expect("/input/Vertical", &[Float(0.25)]);
    app.ok("vrc_stop", json!({}));
    app.expect("/input/Vertical", &[Float(0.)]);
    app.ok("timeline_play", start.clone());
    app.expect("/input/Vertical", &[Float(0.25)]);
    app.ui(json!({"op":"pause","value":true}));
    app.expect("/input/Vertical", &[Float(0.)]);
    app.ui(json!({"op":"pause","value":false}));
    app.ok("timeline_play", start.clone());
    app.expect("/input/Vertical", &[Float(0.25)]);
    app.send(
        "/avatar/change",
        String("avtr_00000000-0000-4000-8000-000000000002".into()),
    );
    app.expect("/input/Vertical", &[Float(0.)]);
    assert_eq!(app.call("timeline_play", start)["result"]["isError"], true);
    assert_eq!(app.ok("timeline_status", json!({}))["phase"], "stopped");
}

#[test]
fn pose_tools_preview_and_hold_without_crossing_owners() {
    let app = App::new();
    let generation = app.ok("vrc_state", json!({}))["generation"].clone();
    let tools = app.tools();
    let preview = tools.iter().find(|t| t["name"] == "pose_preview").unwrap();
    assert_eq!(preview["annotations"]["readOnlyHint"], true);
    assert!(
        preview["inputSchema"]["properties"]["target"]
            .get("default")
            .is_none()
    );
    assert_eq!(preview["inputSchema"]["required"], json!([]));
    let pose = app.ok("pose_preview", json!({"target":[0.5,1.3,0.3],"info":true}));
    assert_eq!(pose["parts"].as_array().unwrap().len(), 24);
    assert_eq!(pose["frame"].as_object().unwrap().len(), 24);
    for (i, v) in [0.5, 1.3, 0.3].into_iter().enumerate() {
        assert!((pose["bones"]["rightHand"]["p"][i].as_f64().unwrap() - v).abs() < 0.005)
    }
    for args in [
        json!({"edit":{"head":[900,0,0]}}),
        json!({"edit":{"bad":[0,1,2]}}),
        json!({"target":[1,2]}),
        json!({"target":null}),
    ] {
        assert_eq!(app.call("pose_preview", args)["error"]["code"], -32602);
    }
    assert!(app.ok("vrc_state", json!({}))["pose"]["mode"].is_null());
    let send = json!({"generation":generation,"mode":"trackers","count":3,"duration_ms":1000,"preset":"t"});
    let session = app.ok("pose_send", send.clone());
    assert_eq!(session["remote"], true);
    let mut buf = [0u8; 512];
    let count = app.udp.recv(&mut buf).unwrap();
    let packet = decode(&buf[..count]).unwrap().remove(0);
    assert_eq!(packet.addr, "/tracking/trackers/1/position");
    assert!(
        matches!(packet.args.as_slice(),[Float(0.),Float(y),Float(0.)] if (y-0.925).abs()<1e-5)
    );
    assert_eq!(
        app.call("pose_send", send.clone())["result"]["isError"],
        true
    );
    app.ok("vrc_stop", json!({}));
    assert!(app.ui(json!({"op":"state"}))["pose"]["mode"].is_null());
    app.ui(json!({"op":"poseStart","mode":"trackers","generation":generation}));
    let cue = |tool: &str| {
        app.ok(
            "timeline_create",
            json!({"duration_ms":4000,"recording":"none",
        "events":[{"at_ms":0,"tool":tool,"arguments":{"x":0,"y":1,"z":0}}]}),
        )["id"]
            .clone()
    };
    let conflict = cue("vrc_tracker_1_position");
    assert_eq!(
        app.call("timeline_play", json!({"id":conflict}))["result"]["isError"],
        true
    );
    let allowed = app.ok("timeline_create", shot());
    app.ok("timeline_play", json!({"id":allowed["id"]}));
    app.ok("vrc_stop", json!({}));
    assert_eq!(app.ui(json!({"op":"state"}))["pose"]["mode"], "trackers");
    app.ui(json!({"op":"poseStop"}));
    app.ok(
        "pose_send",
        json!({"generation":generation,"mode":"trackers","duration_ms":100}),
    );
    thread::sleep(Duration::from_millis(170));
    assert!(app.ok("vrc_state", json!({}))["pose"]["mode"].is_null());
}
