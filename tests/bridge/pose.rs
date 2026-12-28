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
    assert_eq!(original["parts"].as_array().unwrap().len(), 24);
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
fn full_body_requires_every_channel_to_be_writable_and_typed() {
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
        assert_eq!(state["pose"]["avatar"], false);
        r.rejected(json!({"op":"poseStart","mode":"avatar","generation":state["generation"]}));
    }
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
