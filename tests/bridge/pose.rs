use super::*;
use vrcq::query::Access;

fn tracker_frame(r: &Rig, count: usize) -> Vec<Vec<OscType>> {
    let mut values = vec![];
    for id in 1..=count {
        for key in ["position", "rotation"] {
            let mut data = [0u8; 1024];
            let n = r.peer.recv(&mut data).unwrap();
            let msg = decode(&data[..n]).unwrap().remove(0);
            assert_eq!(msg.addr, format!("/tracking/trackers/{id}/{key}"));
            assert!(
                matches!(msg.args.as_slice(),[Float(x),Float(y),Float(z)] if x.is_finite()&&y.is_finite()&&z.is_finite())
            );
            values.push(msg.args);
        }
    }
    values
}

#[test]
fn preview_offline_ik_and_mirror_have_no_side_effects() {
    let mut r = Rig::new();
    r.ok(json!({"op":"settings","osc":false}));
    let original = r.ok(json!({"op":"posePreview","preset":"wave","info":true}));
    assert_eq!(original["parts"].as_array().unwrap().len(), 40);
    assert_eq!(original["bones"].as_object().unwrap().len(), 19);
    let mirrored = r.ok(json!({"op":"posePreview","frame":original["frame"],"mirror":true}));
    assert_eq!(
        original["frame"]["rightHand"],
        mirrored["frame"]["leftHand"]
    );
    let ik = r.ok(json!({"op":"posePreview","part":"rightHand","target":[0.35,1.2,0.26]}));
    for (axis, expected) in [0.35, 1.2, 0.26].into_iter().enumerate() {
        assert!((ik["bones"]["rightHand"]["p"][axis].as_f64().unwrap() - expected).abs() < 0.002);
    }
    assert_eq!(r.state()["tx"], 0);
    for bad in [
        json!({"op":"posePreview","rig":{}}),
        json!({"op":"posePreview","target":[0,0,0],"part":"head"}),
        json!({"op":"posePreview","frame":{"head":[999,0,0]}}),
        json!({"op":"posePreview","frame":{"bogus":[0,0,0]}}),
        json!({"op":"posePreview","preset":"unknown"}),
        json!({"op":"poseStart","mode":"avatar","generation":0}),
    ] {
        r.rejected(bad);
    }
}

#[test]
fn tracker_session_repeats_until_released_and_cannot_be_resurrected() {
    let mut r = Rig::new();
    r.receive("/avatar/change", String(AV.into()));
    let g = r.state()["generation"].clone();
    r.rejected(json!({"op":"poseStart","generation":g,"mode":"trackers","count":5}));
    r.rejected(json!({"op":"poseStart","generation":g,"mode":"trackers","height":100}));
    let status=r.ok(json!({"op":"poseStart","generation":g,"mode":"trackers","count":8,"height":1.8,"preset":"t"}));
    let first = tracker_frame(&r, 8);
    assert!(matches!(first[0].as_slice(),[Float(0.),Float(y),Float(0.)] if *y>0.97 && *y<1.0));
    for slot in (1..16).step_by(2) {
        assert_eq!(first[slot], vec![Float(0.); 3]);
    }
    std::thread::sleep(Duration::from_millis(90));
    r.rt.tick();
    assert_eq!(tracker_frame(&r, 8), first);
    assert_eq!(r.state()["tx"], 16);
    r.rejected(json!({"op":"direct","name":"/tracking/trackers/1/position","value":[0,0,0]}));
    let update = json!({"op":"poseUpdate","session":status["session"],"preset":"sit"});
    r.ok(update.clone());
    assert!(r.state()["tx"].as_u64().unwrap() > 16);
    r.ok(json!({"op":"poseStop"}));
    let count = r.state()["tx"].clone();
    assert!(r.state()["pose"]["mode"].is_null());
    r.rejected(update.clone());
    let second = r.ok(json!({"op":"poseStart","generation":g,"mode":"trackers","count":3}));
    assert_ne!(second["session"], status["session"]);
    assert_eq!(r.state()["tx"], count.as_u64().unwrap() + 6);
    r.rejected(update);
    r.ok(json!({"op":"pause","value":true}));
    assert!(r.state()["pose"]["mode"].is_null());
    r.rejected(json!({"op":"poseStart","generation":g,"mode":"trackers"}));
}

fn receiver() -> (Params, Access) {
    let mut params: Params = [
        ("VRCQ/Pose/On".into(), json!(false)),
        ("VRCQ/Pose/Beat".into(), json!(false)),
        ("VRCEmote".into(), json!(0)),
    ]
    .into();
    for i in (0..15).chain(21..105) {
        params.insert(format!("VRCQ/Pose/{i}"), json!(0.0));
    }
    let access = Access {
        writable: params.keys().cloned().collect(),
        ..Access::default()
    };
    (params, access)
}

#[test]
fn a_global_receiver_is_reported_and_gets_the_same_values() {
    let mut r = Rig::new();
    let port = r.peer.local_addr().unwrap().port();
    let (mut params, mut access) = receiver();
    params.insert("VRCQ/Pose/Sync/Value0".into(), json!(0));
    params.insert("VRCQ/Pose/Sync/Index0".into(), json!(false));
    // Built with Local legs that Global leaves out.
    let (mut mine, mut only) = receiver();
    mine.extend(params.clone());
    mine.insert("VRCQ/Pose/Hidden/leftLeg".into(), json!(false));
    only.writable = mine.keys().cloned().collect();
    r.rt.engine
        .discovered_tree(port, Some(AV.into()), mine, only);
    assert_eq!(r.state()["pose"]["hidden"], json!(["leftLeg"]));
    access.writable = params.keys().cloned().collect();
    r.rt.engine
        .discovered_tree(port, Some(AV.into()), params, access);
    let state = r.state();
    assert_eq!(state["pose"]["shared"], true);
    assert_eq!(state["pose"]["joints"], false);
    assert_eq!(state["pose"]["hidden"], json!([]));
    assert_eq!(state["pose"]["avatar"], true);
}

#[test]
fn a_receiver_for_some_parts_gets_only_those() {
    let mut r = Rig::new();
    let port = r.peer.local_addr().unwrap().port();
    let (mut params, mut access) = receiver();
    // Fingers only. One slot of the head does not make a head.
    params.retain(|name, _| {
        name.strip_prefix("VRCQ/Pose/")
            .and_then(|slot| slot.parse::<usize>().ok())
            .is_none_or(|slot| slot == 12 || (55..95).contains(&slot))
    });
    access.writable = params.keys().cloned().collect();
    r.rt.engine
        .discovered_tree(port, Some(AV.into()), params, access);
    let state = r.state();
    assert_eq!(state["pose"]["avatar"], true);
    assert_eq!(
        state["pose"]["parts"],
        json!(["leftFingers", "rightFingers"])
    );
    assert_eq!(state["pose"]["joints"], true);
    r.ok(json!({"op":"poseStart","mode":"avatar","generation":state["generation"]}));
    for slot in 55..95 {
        let mut data = [0u8; 1024];
        let n = r.peer.recv(&mut data).unwrap();
        let path = decode(&data[..n]).unwrap().remove(0).addr;
        assert_eq!(path, format!("/avatar/parameters/VRCQ/Pose/{slot}"));
    }
    r.expect("/avatar/parameters/VRCQ/Pose/Beat", &[Bool(false)]);
    r.expect("/avatar/parameters/VRCQ/Pose/On", &[Bool(true)]);
}

#[test]
fn lost_avatar_identity_drops_the_emote_even_if_its_parameter_is_still_listed() {
    let mut r = Rig::new();
    let port = r.peer.local_addr().unwrap().port();
    let (params, access) = receiver();
    r.rt.engine
        .discovered_tree(port, Some(AV.into()), params, access);
    let g = r.state()["generation"].clone();
    r.ok(json!({"op":"poseStart","mode":"emote","generation":g,"emote":3}));
    r.expect("/avatar/parameters/VRCEmote", &[Int(3)]);
    let (params, access) = receiver();
    r.rt.engine.discovered_tree(port, None, params, access);
    std::thread::sleep(Duration::from_millis(510));
    r.rt.tick();
    assert!(r.state()["pose"]["mode"].is_null());
    assert_eq!(r.state()["pose"]["emote"], false);
}

#[test]
fn a_part_requires_every_channel_to_be_writable_and_typed() {
    let mut r = Rig::new();
    let port = r.peer.local_addr().unwrap().port();
    for issue in ["missing", "type", "readOnly"] {
        let (mut params, mut access) = receiver();
        let addr = "VRCQ/Pose/42";
        match issue {
            "missing" => {
                params.remove(addr);
            }
            "type" => {
                params.insert(addr.into(), json!(0));
            }
            _ => {
                access.writable.remove(addr);
            }
        }
        r.rt.engine
            .discovered_tree(port, Some(AV.into()), params, access);
        let state = r.state();
        assert_eq!(
            state["pose"]["parts"],
            json!([
                "body",
                "head",
                "leftLeg",
                "leftToes",
                "rightLeg",
                "rightToes",
                "rightArm",
                "leftFingers",
                "rightFingers"
            ]),
            "{issue}"
        );
    }
    let (mut params, access) = receiver();
    params.retain(|name, _| !name.starts_with("VRCQ/Pose/1"));
    params.retain(|name, _| {
        [
            "On", "Beat", "95", "9", "42", "50", "22", "30", "28", "36", "60", "80",
        ]
        .iter()
        .all(|x| !name.ends_with(&format!("Pose/{x}")))
    });
    r.rt.engine
        .discovered_tree(port, Some(AV.into()), params, access);
    let state = r.state();
    assert_eq!(state["pose"]["avatar"], false);
    r.rejected(json!({"op":"poseStart","mode":"avatar","generation":state["generation"]}));
    let (params, access) = receiver();
    r.rt.engine
        .discovered_tree(port, Some(AV.into()), params, access);
    let state = r.state();
    let g = &state["generation"];
    assert_eq!(state["pose"]["avatar"], true);
    let session = r.ok(json!({"op":"poseStart","mode":"avatar","generation":g,"preset":"wave"}));
    for i in (0..15).chain(21..105) {
        let mut bytes = [0u8; 256];
        let n = r.peer.recv(&mut bytes).unwrap();
        let msg = decode(&bytes[..n]).unwrap().remove(0);
        assert_eq!(msg.addr, format!("/avatar/parameters/VRCQ/Pose/{i}"));
        assert!(matches!(msg.args.as_slice(),[Float(f)] if (-1.0..=1.0).contains(f)));
    }
    r.expect("/avatar/parameters/VRCQ/Pose/Beat", &[Bool(false)]);
    r.expect("/avatar/parameters/VRCQ/Pose/On", &[Bool(true)]);
    r.ok(json!({"op":"poseUpdate","session":session["session"],"preset":"wave","edit":{"rightFingers":[0,100,0]}}));
    for i in [79, 81, 82] {
        r.expect(&format!("/avatar/parameters/VRCQ/Pose/{i}"), &[Float(-1.)]);
    }
    r.ok(json!({"op":"poseStop"}));
    r.expect("/avatar/parameters/VRCQ/Pose/On", &[Bool(false)]);
    r.ok(json!({"op":"poseStart","mode":"emote","generation":g,"emote":1}));
    r.expect("/avatar/parameters/VRCEmote", &[Int(1)]);
    r.ok(json!({"op":"poseStop"}));
    r.expect("/avatar/parameters/VRCEmote", &[Int(0)]);
    r.ok(json!({"op":"poseStart","mode":"emote","generation":g,"emote":3}));
    r.expect("/avatar/parameters/VRCEmote", &[Int(3)]);
    r.receive("/avatar/change", String(OTHER.into()));
    assert!(r.state()["pose"]["mode"].is_null());
    r.rejected(json!({"op":"poseStart","mode":"emote","generation":g,"emote":2}));
    r.peer
        .set_read_timeout(Some(Duration::from_millis(50)))
        .unwrap();
    assert!(
        r.peer.recv(&mut [0u8; 256]).is_err(),
        "release sent to a different avatar"
    );
}

fn calibration(rig: &Value) -> Value {
    let mut measured = rig.clone();
    measured["head"][1] = json!(1.6_f32);
    measured["rightHand"][0] = json!(0.84_f32);
    let masses = rig
        .as_object()
        .unwrap()
        .keys()
        .map(|key| (key.clone(), json!(if key == "hips" { 1. } else { 0. })))
        .collect::<serde_json::Map<_, _>>();
    let arm = |s: i32| json!({"up":[0,0,s],"back":[0,s,0],"hinge":[0,s,0],"roll":[-1,0,0]});
    json!({"rig":measured,"eye":1.7,"scale":1.05,"mass":masses,"arms":[arm(-1),arm(1)]})
}

#[test]
fn runtime_measurements_follow_the_current_oscquery_tree_only() {
    let mut r = Rig::new();
    let port = r.peer.local_addr().unwrap().port();
    let preview = json!({"op":"posePreview","preset":"t","info":true});
    let base = r.ok(preview.clone());
    let data = calibration(&base["rig"]);
    let parts = encoded_parts("VRCQ_C1_", data.clone());
    assert!(parts.len() > 1);
    let connect = |r: &mut Rig, id: Option<&str>, calibration| {
        let (params, mut access) = receiver();
        access.calibration = calibration;
        access.avatar_name = Some("テスト".into());
        r.rt.engine
            .discovered_tree(port, id.map(str::to_owned), params, access);
        r.state()
    };
    let s = connect(&mut r, Some(AV), parts.clone());
    assert_eq!(s["pose"]["calibrated"], true);
    assert_eq!(s["pose"]["shared"], false);
    assert_eq!(s["pose"]["name"], "テスト");
    let live = r.ok(preview.clone());
    assert_eq!(s["pose"]["rigRevision"], live["rigRevision"]);
    assert_eq!(live["rig"], data["rig"]);
    assert!((live["bones"]["rightHand"]["p"][0].as_f64().unwrap() - 0.84).abs() < 1e-5);
    let repeated = connect(&mut r, Some(AV), parts.clone());
    assert_eq!(s["pose"]["rigRevision"], repeated["pose"]["rigRevision"]);
    assert_eq!(s["generation"], repeated["generation"]);
    r.receive("/avatar/eyeheight", Float(0.85));
    assert!((r.state()["pose"]["scale"].as_f64().unwrap() - 0.5).abs() < 1e-6);
    r.receive("/avatar/parameters/ScaleFactor", Float(1.25));
    assert_eq!(r.state()["pose"]["scale"], 1.25);
    assert_eq!(r.state()["tx"], 0);

    let mut broken = parts.clone();
    broken.pop_first();
    let uncalibrated = connect(&mut r, Some(AV), broken);
    assert_eq!(uncalibrated["pose"]["calibrated"], false);
    assert_ne!(uncalibrated["generation"], s["generation"]);
    assert_eq!(r.ok(preview.clone())["rig"], base["rig"]);
    r.rejected(json!({"op":"poseStart","mode":"avatar","generation":s["generation"]}));
    for (pointer, value) in [
        ("/mass/hips", json!(0.5)),
        ("/scale", json!(0.)),
        ("/arms/0/up", json!([0, 0, 0])),
        ("/arms/1/hinge", json!([1, 0, 0])),
        ("/rig/leftFoot", json!([0, 100, 0])),
        ("/eye", json!(-0.1)),
    ] {
        let mut invalid = data.clone();
        *invalid.pointer_mut(pointer).unwrap() = value;
        let state = connect(&mut r, Some(AV), encoded_parts("VRCQ_C1_", invalid));
        assert_eq!(state["pose"]["calibrated"], false, "{pointer}");
        assert_eq!(state["pose"]["avatar"], true);
        assert_eq!(r.ok(preview.clone())["rig"], base["rig"]);
    }
    let missing = connect(&mut r, None, parts.clone());
    assert_eq!(missing["pose"]["calibrated"], false);
    assert!(missing["pose"]["name"].is_null());
    assert_eq!(missing["pose"]["avatar"], false);
    connect(&mut r, Some(AV), parts);
    r.receive("/avatar/change", String(OTHER.into()));
    assert_eq!(r.state()["pose"]["calibrated"], false);
    assert_eq!(r.ok(preview)["rig"], base["rig"]);
    assert_eq!(r.state()["tx"], 0);
}

#[test]
fn a_clip_loops_without_the_page_until_an_edit_takes_over() {
    let mut r = Rig::new();
    r.receive("/avatar/change", String(AV.into()));
    let g = r.state()["generation"].clone();
    let rest = r.ok(json!({"op":"posePreview"}))["frame"].clone();
    let sit = r.ok(json!({"op":"posePreview","preset":"sit"}))["frame"].clone();
    let clip = json!({"version":1,"duration_ms":400,"frame":rest,
        "keys":[{"at_ms":0,"frame":rest},{"at_ms":200,"frame":sit},{"at_ms":400,"frame":rest}]});
    let play = |name: &str| json!({"op":"posePlay","name":name,"generation":g,"mode":"trackers","count":3,"clip":clip});
    let first = r.ok(play("sit"));
    assert_eq!(first["clip"], "sit");
    let start = tracker_frame(&r, 3);
    let mut moved = false;
    // Longer than a page may stay silent.
    for _ in 0..34 {
        std::thread::sleep(Duration::from_millis(50));
        r.rt.tick();
        let mut data = [0u8; 1024];
        r.peer.set_nonblocking(true).unwrap();
        while let Ok(n) = r.peer.recv(&mut data) {
            moved |= decode(&data[..n]).unwrap().remove(0).args != start[0];
        }
        r.peer.set_nonblocking(false).unwrap();
    }
    assert!(moved);
    assert_eq!(r.state()["pose"]["mode"], "trackers");
    let second = r.ok(play("again"));
    assert_eq!(second["clip"], "again");
    r.rejected(json!({"op":"poseUpdate","session":first["session"],"preset":"sit"}));
    r.ok(json!({"op":"poseUpdate","session":second["session"],"preset":"sit"}));
    assert!(r.state()["pose"]["clip"].is_null());
    r.ok(json!({"op":"poseStop"}));
    let mut invalid = play("bad");
    invalid["clip"]["duration_ms"] = json!(1);
    r.rejected(invalid);
    assert!(r.state()["pose"]["mode"].is_null());
}

#[test]
fn saved_clips_are_listed_and_opened_by_name_only() {
    let mut r = Rig::new();
    assert_eq!(r.ok(json!({"op":"poseClips"})), json!([]));
    let frame = r.ok(json!({"op":"posePreview"}))["frame"].clone();
    let mut clip = json!({"version":1,"duration_ms":400,"frame":frame,"keys":[]});
    r.ok(json!({"op":"poseExport","clip":clip}));
    let files = r.ok(json!({"op":"poseClips"}));
    assert_eq!(files.as_array().unwrap().len(), 1);
    // Fingers may share a pose between the curl and each joint in another way.
    let saved = r.ok(json!({"op":"poseClip","name":files[0]}));
    assert_eq!(saved["duration_ms"], 400);
    for part in ["hips", "head", "leftArm", "rightElbow", "leftKnee"] {
        for i in 0..3 {
            let [a, b] = [&saved, &clip].map(|c| c["frame"][part][i].as_f64().unwrap());
            assert!((a - b).abs() < 0.02, "{part}");
        }
    }
    clip = saved;
    // A chosen name stays inside the folder and never replaces a file.
    for (name, file) in [
        ("Hello", "Hello.vrma"),
        ("Hello", "Hello 2.vrma"),
        ("../a/b.", "ab.vrma"),
        ("b-wave", "b-wave.vrma"),
    ] {
        let path = r.ok(json!({"op":"poseExport","clip":clip,"name":name}));
        let path = std::path::Path::new(path.as_str().unwrap());
        assert_eq!(path.file_name().unwrap(), file);
        assert_eq!(r.ok(json!({"op":"poseClip","name":file})), clip);
    }
    let mut path = Value::Null;
    for format in ["fbx", "bvh", "anim"] {
        path = r.ok(json!({"op":"poseExport","clip":clip,"name":"Hello","format":format}));
        let file = format!("Hello.{format}");
        assert!(path.as_str().unwrap().ends_with(&file));
        assert_eq!(
            r.ok(json!({"op":"poseClip","name":file}))["duration_ms"],
            400
        );
    }
    let listed = r.ok(json!({"op":"poseClips"}));
    assert_eq!(listed.as_array().unwrap().len(), 8);
    r.rejected(json!({"op":"poseExport","clip":clip,"format":"exe"}));
    // Files from VRCQ 0.0.18 and earlier still open.
    let folder = std::path::Path::new(path.as_str().unwrap())
        .parent()
        .unwrap();
    std::fs::write(folder.join("Old.pose.json"), clip.to_string()).unwrap();
    assert_eq!(r.ok(json!({"op":"poseClip","name":"Old.pose.json"})), clip);
    for name in [
        "../settings.json",
        "../a.vrma",
        "missing.vrma",
        "missing.pose.json",
    ] {
        r.rejected(json!({"op":"poseClip","name":name}));
    }
}

#[test]
fn a_key_plays_an_animation_by_its_number_of_taps() {
    const EMOTE: &str = "/avatar/parameters/VRCEmote";
    let mut r = Rig::new();
    let port = r.peer.local_addr().unwrap().port();
    let (mut params, access) = receiver();
    // Without the pose receiver only emotes are left.
    params.remove("VRCQ/Pose/On");
    r.ok(json!({"op":"settings","input":true}));
    assert!(!r.rt.engine.needs_keys());
    r.rt.engine
        .discovered_tree(port, Some(AV.into()), params, access);
    let bind = |clip: &str, key: &str, taps: u8| json!({"op":"poseKey","value":{"clip":clip,"key":key,"taps":taps}});
    let tap = |r: &mut Rig| {
        r.rt.engine.sample(true, |_| false);
        r.rt.engine.sample(true, |key| key == 32);
        r.rt.engine.sample(true, |_| false);
    };
    let wait = |r: &mut Rig, ms| {
        std::thread::sleep(Duration::from_millis(ms));
        r.rt.engine.sample(true, |_| false);
        r.rt.tick();
    };
    r.ok(bind("e-1", "Space", 2));
    assert!(r.rt.engine.needs_keys());
    let idle = r.state()["tx"].clone();
    // Two slow taps are not a double tap, and neither is a tap outside the game.
    tap(&mut r);
    wait(&mut r, 400);
    tap(&mut r);
    r.rt.engine
        .sample(false, |_| panic!("Another window has the keys"));
    tap(&mut r);
    wait(&mut r, 400);
    assert_eq!(r.state()["tx"], idle);
    for emote in [1, 0] {
        tap(&mut r);
        tap(&mut r);
        r.expect(EMOTE, &[Int(emote)]);
    }
    // One tap waits until a second one can no longer follow.
    r.ok(bind("e-2", "Space", 1));
    tap(&mut r);
    assert!(r.state()["pose"]["clip"].is_null());
    wait(&mut r, 400);
    r.expect(EMOTE, &[Int(2)]);
    assert_eq!(r.state()["pose"]["clip"], "e-2");
    // VRChat sees zero between two emotes.
    tap(&mut r);
    tap(&mut r);
    r.expect(EMOTE, &[Int(0)]);
    assert!(r.state()["pose"]["clip"].is_null());
    wait(&mut r, 250);
    r.expect(EMOTE, &[Int(1)]);
    r.ok(json!({"op":"poseStop"}));
    r.expect(EMOTE, &[Int(0)]);
    // A key belongs to one animation, and an animation has one key.
    r.ok(bind("b-wave", "Space", 2));
    r.ok(bind("e-2", "F", 1));
    assert_eq!(
        r.state()["config"]["poseKeys"],
        json!([{"clip":"b-wave","key":"Space","taps":2},{"clip":"e-2","key":"F","taps":1}])
    );
    // Without a body output, the closest standard emote stands in for the wave.
    tap(&mut r);
    tap(&mut r);
    r.expect(EMOTE, &[Int(1)]);
    tap(&mut r);
    tap(&mut r);
    r.expect(EMOTE, &[Int(0)]);
    // An emote has no known length to count.
    r.rejected(json!({"op":"poseKey","value":{"clip":"e-2","key":"F","taps":1,"times":2}}));
    // Trackers are used only after the panel has set them up.
    let g = r.state()["generation"].clone();
    r.ok(json!({"op":"poseStart","mode":"trackers","generation":g,"count":3}));
    r.ok(json!({"op":"poseStop"}));
    for clip in [json!("b-wave"), Value::Null] {
        tap(&mut r);
        tap(&mut r);
        assert_eq!(r.state()["pose"]["clip"], clip);
    }
    for (clip, key, taps) in [("b-nod", "Space", 0), ("b-nod", "Nope", 1), ("", "Q", 1)] {
        r.rejected(bind(clip, key, taps));
    }
    // A combination is not also the plain key.
    r.ok(bind("b-wave", "Ctrl+F", 1));
    let wave = |r: &mut Rig, keys: &[u16]| {
        r.rt.engine.sample(true, |_| false);
        r.rt.engine.sample(true, |key| keys.contains(&key));
        r.rt.engine.sample(true, |_| false);
        r.state()["pose"]["clip"].clone()
    };
    assert_eq!(wave(&mut r, &[17, 70]), "b-wave");
    assert_eq!(wave(&mut r, &[17, 70]), Value::Null);
    assert_eq!(wave(&mut r, &[70]), "e-2");
    r.rejected(bind("b-wave", "Ctrl+Shift", 1));
    r.rejected(bind("b-wave", "Shift+Ctrl+F", 1));
    r.ok(json!({"op":"poseStop"}));
    r.ok(bind("b-wave", "", 1));
    r.ok(bind("e-2", "", 1));
    assert!(!r.rt.engine.needs_keys());
}

#[test]
fn the_same_shortcut_clears_a_saved_emote_after_avatar_reload() {
    const EMOTE: &str = "/avatar/parameters/VRCEmote";
    let mut r = Rig::new();
    let port = r.peer.local_addr().unwrap().port();
    let load = |r: &mut Rig, saved: i32| {
        let (mut params, access) = receiver();
        params.insert("VRCEmote".into(), json!(saved));
        r.rt.engine
            .discovered_tree(port, Some(AV.into()), params, access);
    };
    let double_space = |r: &mut Rig| {
        for _ in 0..2 {
            r.rt.engine.sample(true, |_| false);
            r.rt.engine.sample(true, |key| key == 32);
            r.rt.engine.sample(true, |_| false);
        }
    };
    r.ok(json!({"op":"settings","input":true}));
    r.ok(json!({"op":"poseKey","value":{"clip":"e-6","key":"Space","taps":2}}));
    load(&mut r, 0);
    double_space(&mut r);
    r.expect(EMOTE, &[Int(6)]);
    assert!(r.state()["pose"]["externalEmote"].is_null());
    let generation = r.state()["generation"].clone();
    let tx = r.state()["tx"].clone();
    r.receive("/avatar/change", String(AV.into()));
    load(&mut r, 6);
    assert_eq!(r.state()["pose"]["externalEmote"], 6);
    assert!(r.state()["pose"]["mode"].is_null());
    r.rejected(json!({"op":"poseStop","generation":generation,"emote":6}));
    r.ok(json!({"op":"poseStop"}));
    assert_eq!(r.state()["tx"], tx, "only an explicit match may reset it");
    for value in [0, 6, 0] {
        double_space(&mut r);
        r.expect(EMOTE, &[Int(value)]);
        assert!(r.state()["pose"]["externalEmote"].is_null());
    }
}

#[test]
fn resetting_an_emote_preserves_body_sync_and_checks_the_current_value() {
    const EMOTE: &str = "/avatar/parameters/VRCEmote";
    let mut r = Rig::new();
    let port = r.peer.local_addr().unwrap().port();
    let (params, access) = receiver();
    r.rt.engine
        .discovered_tree(port, Some(AV.into()), params, access);
    let g = r.state()["generation"].clone();
    let sync = r.ok(json!({"op":"poseStart","mode":"avatar","generation":g,"keep":true}));
    for _ in 0..100 {
        r.peer.recv(&mut [0u8; 1024]).unwrap();
    }
    r.expect("/avatar/parameters/VRCQ/Pose/On", &[Bool(true)]);
    r.receive(EMOTE, Int(6));
    let reset = json!({"op":"poseStop","generation":g,"emote":6});
    assert_eq!(r.state()["pose"]["externalEmote"], 6);
    r.receive(EMOTE, Int(2));
    r.rejected(reset.clone());
    r.receive(EMOTE, Int(6));
    r.ok(reset.clone());
    r.expect(EMOTE, &[Int(0)]);
    r.rejected(reset);
    let state = r.state();
    assert_eq!(state["params"]["VRCEmote"], 0);
    assert_eq!(state["pose"]["session"], sync["session"]);
    assert_eq!(state["params"]["VRCQ/Pose/On"], true);
}

#[test]
fn a_queued_emote_never_toggles_off_an_incoming_one() {
    const EMOTE: &str = "/avatar/parameters/VRCEmote";
    let mut r = Rig::new();
    let port = r.peer.local_addr().unwrap().port();
    let (params, access) = receiver();
    r.ok(json!({"op":"settings","input":true}));
    r.rt.engine
        .discovered_tree(port, Some(AV.into()), params, access);
    r.ok(json!({"op":"poseKey","value":{"clip":"e-6","key":"N","taps":1}}));
    let g = r.state()["generation"].clone();
    r.ok(json!({"op":"poseStart","mode":"emote","generation":g,"emote":1}));
    r.expect(EMOTE, &[Int(1)]);
    r.rt.engine.sample(true, |_| false);
    r.rt.engine.sample(true, |key| key == 78);
    r.expect(EMOTE, &[Int(0)]);
    r.receive(EMOTE, Int(6));
    let tx = r.state()["tx"].clone();
    std::thread::sleep(Duration::from_millis(250));
    r.rt.tick();
    assert_eq!(r.state()["tx"], tx);
    assert_eq!(r.state()["pose"]["externalEmote"], 6);
}

#[test]
fn an_emote_waits_until_the_body_pose_has_ended() {
    const ON: &str = "/avatar/parameters/VRCQ/Pose/On";
    const EMOTE: &str = "/avatar/parameters/VRCEmote";
    let mut r = Rig::new();
    let port = r.peer.local_addr().unwrap().port();
    let (params, access) = receiver();
    r.ok(json!({"op":"settings","input":true}));
    r.rt.engine
        .discovered_tree(port, Some(AV.into()), params, access);
    r.ok(json!({"op":"poseKey","value":{"clip":"e-2","key":"N","taps":1}}));
    let g = r.state()["generation"].clone();
    r.ok(json!({"op":"poseStart","mode":"avatar","generation":g,"keep":true}));
    // 99 values and the heartbeat come first.
    for _ in 0..100 {
        r.peer.recv(&mut [0u8; 1024]).unwrap();
    }
    r.expect(ON, &[Bool(true)]);
    r.rt.engine.sample(true, |_| false);
    r.rt.engine.sample(true, |key| key == 78);
    r.expect(ON, &[Bool(false)]);
    // The avatar hides its Action layer on release, so the emote comes after.
    assert!(r.state()["pose"]["mode"].is_null());
    std::thread::sleep(Duration::from_millis(250));
    r.rt.tick();
    r.expect(EMOTE, &[Int(2)]);
    assert_eq!(r.state()["pose"]["clip"], "e-2");
}

#[test]
fn sync_outlives_a_sleeping_page_and_a_stopped_clip() {
    let mut r = Rig::new();
    r.ok(json!({"op":"settings","input":true}));
    r.ok(json!({"op":"poseKey","value":{"clip":"b-nod","key":"N","taps":1}}));
    r.receive("/avatar/change", String(AV.into()));
    let g = r.state()["generation"].clone();
    let clip = r.ok(json!({"op":"poseClip","name":"b-nod"}));
    r.ok(json!({"op":"poseStart","mode":"trackers","generation":g,"count":3,"keep":true}));
    std::thread::sleep(Duration::from_millis(1600));
    r.rt.tick();
    assert_eq!(r.state()["pose"]["mode"], "trackers");
    r.ok(
        json!({"op":"posePlay","name":"b-nod","generation":g,"mode":"trackers","count":3,"clip":clip}),
    );
    r.rt.engine.sample(true, |_| false);
    r.rt.engine.sample(true, |key| key == 78);
    let pose = r.state()["pose"].clone();
    assert!(pose["clip"].is_null());
    assert_eq!(pose["mode"], "trackers");
}

#[test]
fn a_counted_clip_ends_by_itself() {
    let mut r = Rig::new();
    r.ok(json!({"op":"settings","input":true}));
    r.ok(json!({"op":"poseKey","value":{"clip":"b-nod","key":"N","taps":1,"times":2}}));
    r.receive("/avatar/change", String(AV.into()));
    let g = r.state()["generation"].clone();
    r.ok(json!({"op":"poseStart","mode":"trackers","generation":g,"count":3,"keep":true}));
    let press = |r: &mut Rig| {
        r.rt.engine.sample(true, |_| false);
        r.rt.engine.sample(true, |key| key == 78);
        r.state()["pose"].clone()
    };
    // Another press starts over instead of stopping.
    press(&mut r);
    std::thread::sleep(Duration::from_millis(300));
    let again = press(&mut r);
    assert_eq!(again["clip"], "b-nod");
    assert!(again["position"].as_u64().unwrap() < 200);
    let clip = json!({"version":1,"frame":r.ok(json!({"op":"poseClip","name":"b-nod"}))["frame"],"keys":[],"duration_ms":100});
    r.ok(json!({"op":"posePlay","name":"short","generation":g,"mode":"trackers","count":3,"clip":clip,"times":2}));
    std::thread::sleep(Duration::from_millis(120));
    r.rt.tick();
    assert_eq!(r.state()["pose"]["clip"], "short");
    std::thread::sleep(Duration::from_millis(120));
    r.rt.tick();
    let pose = r.state()["pose"].clone();
    assert!(pose["clip"].is_null());
    assert_eq!(pose["mode"], "trackers", "Sync goes on");
}

#[test]
fn the_height_moves_the_body_and_then_the_camera() {
    const HEIGHT: &str = "/avatar/parameters/VRCQ/Pose/96";
    const VIEW: &str = "/avatar/parameters/VRCQ/Pose/View";
    let mut r = Rig::new();
    let port = r.peer.local_addr().unwrap().port();
    let (mut params, mut access) = receiver();
    params.insert("VRCQ/Pose/View".into(), json!(0));
    access.writable.insert("VRCQ/Pose/View".into());
    r.rt.engine
        .discovered_tree(port, Some(AV.into()), params, access);
    r.rejected(json!({"op":"poseShift","value":[0,1.5,0]}));
    let g = r.state()["generation"].clone();
    assert_eq!(r.state()["pose"]["view"], true);
    r.ok(json!({"op":"poseStart","mode":"avatar","generation":g,"keep":true}));
    for _ in 0..101 {
        r.peer.recv(&mut [0u8; 1024]).unwrap();
    }
    // The heartbeat goes on in between.
    let next = |r: &mut Rig| loop {
        let mut data = [0u8; 1024];
        let n = r.peer.recv(&mut data).unwrap();
        let msg = decode(&data[..n]).unwrap().remove(0);
        if !msg.addr.ends_with("/Beat") {
            return msg;
        }
    };
    let height = |r: &mut Rig, value: f32| {
        r.ok(json!({"op":"poseShift","value":[0,value,0]}));
        let msg = next(r);
        assert_eq!(msg.addr, HEIGHT);
        let [Float(y)] = msg.args[..] else { panic!() };
        y
    };
    let view = |r: &mut Rig, step: i32| {
        let msg = next(r);
        assert_eq!((msg.addr.as_str(), msg.args), (VIEW, vec![Int(step)]));
    };
    let up = height(&mut r, 0.3);
    let higher = height(&mut r, 0.6);
    assert!(up > 0.1 && higher > up + 0.1, "{up} {higher}");
    // Both changes move the camera once, after the height rests.
    r.rt.tick();
    std::thread::sleep(Duration::from_millis(320));
    r.rt.tick();
    view(&mut r, 1);
    // It also moves to the side and forward.
    r.ok(json!({"op":"poseShift","value":[0.2,0.6,-0.3]}));
    for (channel, right) in [(95, true), (97, false)] {
        let msg = next(&mut r);
        assert_eq!(msg.addr, format!("/avatar/parameters/VRCQ/Pose/{channel}"));
        assert!(matches!(msg.args[..], [Float(v)] if (v > 0.1) == right && v.abs() > 0.1));
    }
    r.ok(json!({"op":"poseShift","value":[0,0.6,0]}));
    next(&mut r);
    next(&mut r);
    let down = height(&mut r, -0.4);
    assert!(down < 0.);
    std::thread::sleep(Duration::from_millis(320));
    r.rt.tick();
    view(&mut r, 2);
    r.ok(json!({"op":"poseStop"}));
    view(&mut r, 0);
    r.expect("/avatar/parameters/VRCQ/Pose/On", &[Bool(false)]);
    assert!((r.state()["pose"]["shift"][1].as_f64().unwrap() + 0.4).abs() < 1e-6);
}

#[test]
fn looking_keeps_the_avatar_pose_and_its_head_angles() {
    let mut r = Rig::new();
    let port = r.peer.local_addr().unwrap().port();
    let (params, access) = receiver();
    r.rt.engine
        .discovered_tree(port, Some(AV.into()), params, access);
    let generation = r.state()["generation"].clone();
    let session = r.ok(json!({
        "op":"poseStart","generation":generation,"mode":"avatar","keep":true,
        "edit":{"head":[17,-23,5],"neck":[-4,8,0]}
    }));
    for _ in 0..100 {
        r.peer.recv(&mut [0u8; 1024]).unwrap();
    }
    r.expect("/avatar/parameters/VRCQ/Pose/On", &[Bool(true)]);
    let before = r.state()["params"].clone();
    for value in [1., 0.] {
        for name in ["LookVertical", "LookHorizontal"] {
            r.ok(json!({"op":"axis","name":name,"value":value}));
            r.rt.tick();
            r.expect(&format!("/input/{name}"), &[Float(value)]);
            let state = r.state();
            assert_eq!(state["pose"]["session"], session["session"]);
            assert_eq!(state["params"], before);
        }
    }
    r.ok(json!({"op":"poseStop"}));
    r.expect("/avatar/parameters/VRCQ/Pose/On", &[Bool(false)]);
}

#[test]
fn walking_lets_go_of_the_pose_until_it_stops() {
    const ON: &str = "/avatar/parameters/VRCQ/Pose/On";
    let mut r = Rig::new();
    let port = r.peer.local_addr().unwrap().port();
    let (params, access) = receiver();
    r.rt.engine
        .discovered_tree(port, Some(AV.into()), params, access);
    let g = r.state()["generation"].clone();
    r.ok(json!({"op":"poseStart","mode":"avatar","generation":g,"keep":true}));
    for _ in 0..101 {
        r.peer.recv(&mut [0u8; 1024]).unwrap();
    }
    r.ok(json!({"op":"button","name":"MoveForward","value":true}));
    r.expect("/input/MoveForward", &[Int(1)]);
    r.rt.tick();
    r.expect(ON, &[Bool(false)]);
    // No heartbeat may bring the pose back on the way.
    std::thread::sleep(Duration::from_millis(520));
    r.rt.tick();
    r.ok(json!({"op":"button","name":"MoveForward","value":false}));
    r.expect("/input/MoveForward", &[Int(0)]);
    r.rt.tick();
    for _ in 0..100 {
        r.peer.recv(&mut [0u8; 1024]).unwrap();
    }
    r.expect(ON, &[Bool(true)]);
    assert_eq!(r.state()["pose"]["mode"], "avatar");
}
