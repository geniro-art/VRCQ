//! Camera pause, preview preferences, flight and Spout output.
use super::*;

#[test]
fn camera_pauses_gimmicks_without_releasing_other_inputs() {
    let mut r = desktop_rig(true);
    r.receive(WEAPON, Int(2));
    r.rt.engine.sample(true, |_| false);
    r.rt.engine.sample(true, |key| key == 2);
    r.expect(DESKTOP, &[Int(2)]);
    r.rt.engine.sample(true, |key| matches!(key, 1 | 2));
    r.expect(DESKTOP, &[Int(4)]);
    r.ok(json!({"op":"button","name":"Jump","value":true}));
    r.expect("/input/Jump", &[Int(1)]);
    r.receive("/usercamera/Mode", Int(1));
    r.expect(DESKTOP, &[Int(0)]);
    assert_eq!(r.state()["cameraOpen"], true);
    assert!(!r.rt.engine.needs_keys());
    let generation = r.state()["generation"].clone();
    for mode in [2, 6, 1] {
        r.receive("/usercamera/Mode", Int(mode));
        r.rt.engine.sample(true, |_| panic!("Camera owns the keys"));
        assert!(
            r.rt.engine
                .dispatch(&json!({"op":"touch","index":0,
            "generation":generation,"value":1}))
                .is_err()
        );
    }
    r.receive("/usercamera/Mode", Bool(false));
    assert_eq!(r.state()["cameraOpen"], true);
    r.ok(json!({"op":"button","name":"Jump","value":false}));
    r.expect("/input/Jump", &[Int(0)]);
    r.receive("/usercamera/Mode", Int(0));
    assert!(r.rt.engine.needs_keys());
    r.rt.engine.sample(true, |key| key == 1);
    r.rt.engine.sample(true, |_| false);
    assert_eq!(
        r.state()["tx"],
        5,
        "Don't fire a key held across camera close"
    );
    r.rt.engine.sample(true, |key| key == 1);
    r.expect(DESKTOP, &[Int(3)]);
}

#[test]
fn camera_pause_preference_can_change_during_a_hold() {
    let mut r = desktop_rig(true);
    assert_eq!(r.state()["config"]["pauseGimmicksWithCamera"], true);
    r.ok(json!({"op":"pauseGimmicksWithCamera","value":false}));
    assert!(!Config::load(&r.path.0).unwrap().pause_gimmicks_with_camera);
    r.receive(WEAPON, Int(2));
    r.rt.engine.sample(true, |_| false);
    r.rt.engine.sample(true, |key| key == 2);
    r.expect(DESKTOP, &[Int(2)]);
    r.receive("/usercamera/Mode", Int(2));
    assert_eq!(r.state()["cameraOpen"], true);
    assert_eq!(r.state()["gimmicksPausedByCamera"], false);
    assert!(r.rt.engine.needs_keys());
    r.ok(json!({"op":"button","name":"Jump","value":true}));
    r.expect("/input/Jump", &[Int(1)]);
    r.ok(json!({"op":"pauseGimmicksWithCamera","value":true}));
    r.expect(DESKTOP, &[Int(0)]);
    assert_eq!(r.state()["gimmicksPausedByCamera"], true);
    assert!(!r.rt.engine.needs_keys());
    r.ok(json!({"op":"pauseGimmicksWithCamera","value":false}));
    assert!(r.rt.engine.needs_keys());
    assert_eq!(r.state()["cameraOpen"], true);
    r.ok(json!({"op":"button","name":"Jump","value":false}));
    r.expect("/input/Jump", &[Int(0)]);
    r.receive("/usercamera/Mode", Int(0));
    r.ok(json!({"op":"pauseGimmicksWithCamera","value":true}));
    assert!(r.rt.engine.needs_keys());
    assert!(Config::load(&r.path.0).unwrap().pause_gimmicks_with_camera);
}

#[test]
fn camera_mode_echo_from_vrcq_alone_does_not_pause_gimmicks() {
    let mut r = Rig::new();
    let port = r.peer.local_addr().unwrap().port();
    let path = "/usercamera/Mode";
    let access = |mode: i32| {
        let mut access = vrcq::query::Access::default();
        access.extra.insert(path.into(), Kind::Int);
        access.telemetry.insert(path.into(), json!([mode]));
        access
    };
    r.rt.engine
        .discovered_tree(port, Some(AV.into()), Params::new(), access(0));
    r.rt.engine.simulation = false;
    r.ok(json!({"op":"camera","name":"vrc_camera_mode","args":{"value":2}}));
    r.expect(path, &[Int(2)]);
    r.receive(path, Int(2));
    assert_eq!(r.state()["cameraOpen"], true);
    assert_eq!(r.state()["gimmicksPausedByCamera"], false);
    r.rt.engine
        .discovered_tree(port, Some(AV.into()), Params::new(), access(2));
    assert_eq!(r.state()["gimmicksPausedByCamera"], false);
    r.receive(path, Int(0));
    r.receive(path, Int(2));
    assert_eq!(r.state()["gimmicksPausedByCamera"], true);
    r.receive(path, Int(0));
    assert_eq!(r.state()["gimmicksPausedByCamera"], false);
}

#[test]
fn camera_snapshot_releases_panel_hold_and_ignores_spout_preference() {
    let mut r = Rig::new();
    let path = "/avatar/parameters/Basic/Hold";
    let port = r.peer.local_addr().unwrap().port();
    r.ok(json!({"op":"import","value":value(BASIC)}));
    let discover = |r: &mut Rig, mode: i32| {
        let mut access = vrcq::query::Access::default();
        access
            .telemetry
            .insert("/usercamera/Mode".into(), json!([mode]));
        access
            .telemetry
            .insert("/usercamera/Streaming".into(), json!([true]));
        r.rt.engine.discovered_tree(
            port,
            Some(AV.into()),
            [("Basic/Hold".into(), json!(false))].into(),
            access,
        );
    };
    discover(&mut r, 0);
    r.touch(0, json!(true));
    r.expect(path, &[Bool(true)]);
    discover(&mut r, 2);
    r.expect(path, &[Bool(false)]);
    assert_eq!(r.state()["cameraOpen"], true);
    r.touch(0, json!(false));
    discover(&mut r, 0);
    assert_eq!(r.state()["cameraOpen"], false);
    r.receive("/usercamera/Mode", Int(1));
    r.rt.engine.disconnected();
    assert_eq!(r.state()["cameraOpen"], false);
}

#[test]
fn preview_preferences_persist_without_sending_osc() {
    let mut r = Rig::new();
    assert_eq!(
        r.state()["config"]["cameraPreview"],
        json!({"edge":640,"fps":10})
    );
    let set = |edge, fps| json!({"op":"cameraPreview","value":{"edge":edge,"fps":fps}});
    let initial = r.state()["tx"].clone();
    r.ok(set(1280, 15));
    for invalid in [set(0, 15), set(3840, 30), set(1920, 0), set(640, 120)] {
        assert!(r.rt.engine.dispatch(&invalid).is_err());
    }
    let config = Config::load(&r.path.0).unwrap();
    assert_eq!(
        (config.camera_preview.edge, config.camera_preview.fps),
        (1280, 15)
    );
    assert_eq!(
        r.state()["config"]["cameraPreview"],
        json!({"edge":1280,"fps":15})
    );
    assert_eq!(r.state()["tx"], initial);
}

#[test]
fn camera_sensitivity_persists_without_sending_osc() {
    let mut r = Rig::new();
    let initial = r.state()["tx"].clone();
    let set = |aim| json!({"op":"cameraHandles","value":{"move":100,"aim":aim,"lift":100}});
    r.ok(set(40));
    for invalid in [set(0), set(201)] {
        assert!(r.rt.engine.dispatch(&invalid).is_err());
    }
    assert_eq!(Config::load(&r.path.0).unwrap().camera_handles.aim, 40);
    assert_eq!(r.state()["config"]["cameraHandles"]["aim"], 40);
    assert_eq!(r.state()["tx"], initial);
}

#[test]
fn pose_figure_persists() {
    let mut r = Rig::new();
    assert_eq!(r.state()["config"]["poseFigure"], "doll");
    r.ok(json!({"op":"poseFigure","value":"sticks"}));
    let unknown = json!({"op":"poseFigure","value":"other"});
    assert!(r.rt.engine.dispatch(&unknown).is_err());
    let saved = Config::load(&r.path.0).unwrap().pose_figure;
    assert_eq!(json!(saved), "sticks");
    assert_eq!(r.state()["tx"], 0);
}

#[test]
fn hidden_parts_of_the_pose_view_persist() {
    let mut r = Rig::new();
    r.ok(json!({"op":"poseHidden","value":["eyes","held"]}));
    for wrong in [json!(["other"]), json!(["eyes", "eyes"])] {
        let request = json!({"op":"poseHidden","value":wrong});
        assert!(r.rt.engine.dispatch(&request).is_err());
    }
    let saved = Config::load(&r.path.0).unwrap().pose_hidden;
    assert_eq!(saved, ["eyes", "held"]);
    assert_eq!(r.state()["tx"], 0);
}

#[test]
fn sidebar_preferences_persist() {
    let mut r = Rig::new();
    let set = |width| json!({"op":"sidebar","value":{"collapsed":true,"width":width,"folded":["settings","axes"],"beside":["pose","camera"],"widths":{"pose":640,"poseList":180,"poseInspector":300}}});
    r.ok(set(210));
    let unknown = json!({"op":"sidebar","value":{"width":210,"folded":["other"]}});
    assert!(r.rt.engine.dispatch(&unknown).is_err());
    for invalid in [set(139), set(321)] {
        assert!(r.rt.engine.dispatch(&invalid).is_err());
    }
    for widths in [json!({"pose":20}), json!({"other":640})] {
        let mut invalid = set(200);
        invalid["value"]["widths"] = widths;
        r.rejected(invalid);
    }
    let saved = Config::load(&r.path.0).unwrap().sidebar;
    assert_eq!((saved.collapsed, saved.width), (true, 210));
    assert_eq!(saved.folded, ["settings", "axes"]);
    // Pages stood in columns before they had windows. Those settings still load.
    let file = r.path.0.join("settings.json");
    let mut old: Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    assert!(old["sidebar"].get("beside").is_none());
    old["sidebar"]["beside"] = json!(["pose", "vrchat"]);
    std::fs::write(&file, old.to_string()).unwrap();
    let loaded = Config::load(&r.path.0).unwrap();
    assert_eq!(loaded.sidebar.width, 210);
    assert!(loaded.page_windows.is_empty());
}

#[test]
fn page_windows_are_remembered_with_their_places() {
    let mut r = Rig::new();
    let open = |page, open| json!({"op":"pageWindow","page":page,"open":open});
    let place = |page, width| json!({"op":"windowPlace","page":page,"value":{"x":-1800,"y":40,"width":width,"height":320,"sized":false}});
    r.ok(open("expressions", true));
    r.ok(open("camera", true));
    r.ok(open("expressions", true));
    r.ok(place("camera", 520));
    for invalid in [
        open("other", true),
        json!({"op":"pageWindow","page":"camera"}),
        place("other", 520),
        place("camera", 20),
    ] {
        r.rejected(invalid);
    }
    let pages = Config::load(&r.path.0).unwrap().page_windows;
    assert_eq!(pages, ["expressions", "camera"]);
    r.ok(open("camera", false));
    // Its place stays for the next time.
    let windows = r.rt.engine.page_windows();
    assert_eq!(windows, [("expressions".into(), None)]);
    r.ok(open("camera", true));
    let camera = r.rt.engine.page_windows()[1].1.unwrap();
    assert_eq!((camera.x, camera.width, camera.sized), (-1800, 520, false));
}

#[test]
fn a_pose_moves_between_windows_once() {
    let mut r = Rig::new();
    r.ok(json!({"op":"poseDraft","value":{"sync":true}}));
    let take = json!({"op":"poseDraft"});
    assert_eq!(r.rt.engine.dispatch(&take).unwrap()["sync"], true);
    assert!(r.rt.engine.dispatch(&take).unwrap().is_null());
}

#[test]
fn status_presets_persist() {
    let mut r = Rig::new();
    let set = |status: &str, message: std::string::String| json!({"op":"statusPresets","value":[{"status":status,"message":message}]});
    r.ok(set("busy", "撮影中".into()));
    for invalid in [set("offline", "x".into()), set("busy", "x".repeat(33))] {
        assert!(r.rt.engine.dispatch(&invalid).is_err());
    }
    let saved = Config::load(&r.path.0).unwrap().status_presets;
    assert_eq!(saved.len(), 1);
    assert_eq!(saved[0].message, "撮影中");
}

fn flight_rig(already_flying: bool) -> (Rig, Value) {
    let mut r = Rig::new();
    let port = r.peer.local_addr().unwrap().port();
    let mut access = vrcq::query::Access::default();
    for (name, value) in [("Flying", already_flying), ("Streaming", true)] {
        let path = format!("/usercamera/{name}");
        access.extra.insert(path.clone(), Kind::Toggle);
        access.telemetry.insert(path, json!([value]));
    }
    access
        .telemetry
        .insert("/usercamera/Mode".into(), json!([2]));
    r.rt.engine
        .discovered_tree(port, Some(AV.into()), Params::new(), access);
    // Use the loopback receiver as the sole source of camera acknowledgements.
    r.rt.engine.simulation = false;
    let generation = r.state()["generation"].clone();
    (r, generation)
}

#[test]
fn camera_flight_waits_for_confirmation_and_releases_axes_before_returning_control() {
    let (mut r, generation) = flight_rig(false);
    let start = json!({"op":"cameraFlight","generation":generation,"action":"start"});
    let movement = json!({"op":"cameraFlight","generation":generation,"action":"move","axes":[1,-1,0.25,-0.5]});
    assert_eq!(r.ok(start), false);
    r.expect("/usercamera/Flying", &[Bool(true)]);
    assert_eq!(r.ok(movement.clone()), false);
    assert_eq!(r.state()["tx"], 1);
    r.receive("/usercamera/Flying", Bool(true));
    assert_eq!(r.ok(movement.clone()), true);
    let paths = ["Vertical", "Horizontal", "LookHorizontal", "LookVertical"];
    for (axis, expected) in paths.into_iter().zip([1., -1., 0.25, -0.5]) {
        r.expect(&format!("/input/{axis}"), &[Float(expected)]);
    }
    r.ok(movement.clone());
    assert_eq!(r.state()["tx"], 5);
    r.rejected(json!({"op":"axis","name":"Vertical","value":0.7}));
    r.ok(json!({"op":"blur"}));
    for axis in paths {
        r.expect(&format!("/input/{axis}"), &[Float(0.)]);
    }
    r.expect("/usercamera/Flying", &[Bool(false)]);
    assert_eq!(r.state()["held"], json!([]));
    r.rejected(movement);
}

#[test]
fn camera_flight_stops_on_loss_of_control_and_preserves_existing_flying() {
    for reason in ["flight", "stream", "closed", "pause", "timeout", "stop"] {
        let (mut r, generation) = flight_rig(true);
        let start = json!({"op":"cameraFlight","generation":generation,"action":"start"});
        let movement =
            json!({"op":"cameraFlight","generation":generation,"action":"move","axes":[1,0,0,0]});
        assert_eq!(r.ok(start), true);
        r.rejected(
            json!({"op":"cameraFlight","generation":generation,"action":"move","axes":[1,2,3,4]}),
        );
        r.ok(movement.clone());
        r.expect("/input/Vertical", &[Float(1.)]);
        match reason {
            "flight" => r.receive("/usercamera/Flying", Bool(false)),
            "stream" => r.receive("/usercamera/Streaming", Bool(false)),
            "closed" => r.receive("/usercamera/Mode", Int(0)),
            "pause" => {
                r.ok(json!({"op":"pause","value":true}));
            }
            "timeout" => {
                std::thread::sleep(Duration::from_millis(450));
                r.rt.engine.tick();
            }
            _ => {
                r.ok(json!({"op":"cameraFlight","action":"stop"}));
            }
        }
        r.expect("/input/Vertical", &[Float(0.)]);
        r.rejected(movement);
        assert_eq!(r.state()["tx"], 2, "{reason}");
    }
}

#[test]
fn camera_flight_can_restart_before_vrchat_confirms_the_stop() {
    let (mut r, generation) = flight_rig(false);
    let start = json!({"op":"cameraFlight","generation":generation,"action":"start"});
    let movement =
        json!({"op":"cameraFlight","generation":generation,"action":"move","axes":[1,0,0,0]});
    r.ok(start.clone());
    r.expect("/usercamera/Flying", &[Bool(true)]);
    r.receive("/usercamera/Flying", Bool(true));
    r.ok(json!({"op":"cameraFlight","action":"stop"}));
    r.expect("/usercamera/Flying", &[Bool(false)]);
    assert_eq!(r.ok(start), false);
    r.expect("/usercamera/Flying", &[Bool(true)]);
    r.receive("/usercamera/Flying", Bool(false));
    assert_eq!(r.ok(movement.clone()), false);
    r.receive("/usercamera/Flying", Bool(true));
    assert_eq!(r.ok(movement), true);
    r.expect("/input/Vertical", &[Float(1.)]);
}

#[test]
fn stream_output_defaults_on_and_never_overrides_the_game_later() {
    const PATH: &str = "/usercamera/Streaming";
    let mut r = Rig::new();
    let port = r.peer.local_addr().unwrap().port();
    let discover = |r: &mut Rig, current: bool, avatar: &str| {
        let mut access = vrcq::query::Access::default();
        access.extra.insert(PATH.to_owned(), Kind::Toggle);
        access.telemetry.insert(PATH.to_owned(), json!([current]));
        r.rt.engine
            .discovered_tree(port, Some(avatar.into()), Params::new(), access);
    };
    assert_eq!(r.state()["config"]["streamOutput"], true);
    r.rt.engine.discovered(port, Some(AV.into()), Params::new());
    assert_eq!(r.state()["tx"], 0);
    r.ok(json!({"op":"pause","value":true}));
    discover(&mut r, false, AV);
    assert_eq!(r.state()["tx"], 0);
    r.ok(json!({"op":"pause","value":false}));
    r.rt.tick();
    r.expect(PATH, &[Bool(true)]);
    discover(&mut r, false, AV);
    discover(&mut r, false, OTHER);
    assert_eq!(r.state()["tx"], 1);
    r.ok(json!({"op":"streamOutput","value":false}));
    r.expect(PATH, &[Bool(false)]);
    assert!(!Config::load(&r.path.0).unwrap().stream_output);
    r.rt.engine.disconnected();
    // Turned on in the game. Losing the connection for a moment keeps it.
    discover(&mut r, true, AV);
    assert_eq!(r.state()["tx"], 2);
    r.rt.engine.disconnected();
    r.ok(json!({"op":"streamOutput","value":true}));
    assert_eq!(r.state()["tx"], 2);
    assert!(Config::load(&r.path.0).unwrap().stream_output);
}

#[test]
fn camera_handles_move_evenly_from_the_reported_pose_only() {
    const POSE: &str = "/usercamera/Pose";
    let (mut r, generation) = flight_rig(false);
    let request = |speed: Value| json!({"op":"cameraMove","generation":generation,"speed":speed});
    let report = |r: &mut Rig, pose: [f32; 6]| {
        let rx = r.state()["rx"].as_u64();
        let port = r.rt.engine.receive_port();
        transmit(&r.peer, port, POSE, pose.map(Float).to_vec()).unwrap();
        let start = std::time::Instant::now();
        while r.state()["rx"].as_u64() == rx {
            r.rt.tick();
            assert!(start.elapsed() < Duration::from_secs(1));
        }
    };
    let run = |r: &mut Rig, millis: u64| {
        let start = std::time::Instant::now();
        while start.elapsed() < Duration::from_millis(millis) {
            r.rt.tick();
            std::thread::sleep(Duration::from_millis(8));
        }
    };
    let z = |r: &mut Rig| r.state()["viewpoint"][2].as_f64().unwrap();
    let forward = request(json!([0, 0, 1, 0, 0, 0]));
    let rest = request(json!([0, 0, 0, 0, 0, 0]));
    // An unknown position must never send the camera to the world origin.
    assert!(r.state()["viewpoint"].is_null());
    r.rejected(forward.clone());
    r.rejected(request(json!([0, 0, 9, 0, 0, 0])));

    report(&mut r, [10., 1., 20., 0., 0., 90.]);
    r.rejected(request(json!([0, 0, 9, 0, 0, 0])));
    r.rejected(request(json!([0, 0, 0])));
    r.ok(forward.clone());
    run(&mut r, 200);
    // A late echo of the old position doesn't pull the camera back.
    report(&mut r, [10., 1., 20., 0., 0., 90.]);
    run(&mut r, 100);
    let moved = z(&mut r) - 20.;
    assert!((0.1..0.6).contains(&moved), "{moved}");
    // Letting go eases out, then sends nothing more.
    r.ok(rest.clone());
    run(&mut r, 900);
    assert!(!r.rt.engine.moving_viewpoint());
    // The monitor and MCP clients see only the final position.
    assert_eq!(r.state()["tx"], 1);
    let mut previous = 20.;
    let mut data = [0u8; 4096];
    r.peer.set_nonblocking(true).unwrap();
    while let Ok((n, _)) = r.peer.recv_from(&mut data) {
        let sent = decode(&data[..n]).unwrap().remove(0);
        assert_eq!((sent.addr.as_str(), sent.args.len()), (POSE, 6));
        let Float(next) = sent.args[2] else { panic!() };
        assert!(next >= previous, "{next} after {previous}");
        previous = next;
        assert_eq!(sent.args[5], Float(90.));
    }
    assert!((f64::from(previous) - z(&mut r)).abs() < 1e-4);

    // Moving the camera in the game wins again.
    report(&mut r, [5., 1., 5., 0., 0., 0.]);
    assert_eq!(z(&mut r), 5.);
    // A panel that goes quiet, loses focus or meets a pause stops the camera.
    r.ok(forward.clone());
    run(&mut r, 1100);
    assert!(!r.rt.engine.moving_viewpoint());
    for stop in [json!({"op":"blur"}), json!({"op":"pause","value":true})] {
        r.ok(forward.clone());
        assert!(r.rt.engine.moving_viewpoint());
        r.ok(stop);
        r.rt.tick();
        assert!(!r.rt.engine.moving_viewpoint());
    }
    r.ok(json!({"op":"pause","value":false}));

    let generation = r.state()["generation"].clone();
    let forward = json!({"op":"cameraMove","generation":generation,"speed":[0,0,1,0,0,0]});
    r.receive("/usercamera/Mode", Int(0));
    r.rejected(forward.clone());
    // The next camera opens somewhere else.
    r.receive("/usercamera/Mode", Int(1));
    r.rejected(forward);
}
