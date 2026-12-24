//! Which manifests apply to the current avatar, and in what order.
use super::*;

#[test]
fn unity_merged_controls_switch_on_avatar_change_and_reset() {
    let mut r = Rig::new();
    r.path.export(AV, &[value(LANTERN), value(EMOTES)]);
    r.receive("/avatar/change", String(AV.into()));
    let state = r.state();
    assert_eq!(state["active"].as_array().unwrap().len(), 4);
    r.touch(3, json!(20));
    r.expect("/avatar/parameters/VRCEmote", &[Int(8)]);
    r.touch(2, json!(0.5));
    r.expect("/avatar/parameters/Lantern/Glow", &[Float(0.5)]);
    r.touch(1, json!(true));
    r.expect("/avatar/parameters/Lantern/Lift", &[Bool(true)]);
    r.receive("/avatar/change", String(OTHER.into()));
    r.expect("/avatar/parameters/Lantern/Lift", &[Bool(false)]);
    assert!(r.state()["active"].as_array().unwrap().is_empty());
    assert!(
        r.rt.engine
            .dispatch(
                &json!({"op":"touch","index":1,"generation":state["generation"],"value":true})
            )
            .is_err()
    );
}
#[test]
fn automatic_detection_includes_avatar_exports_and_can_be_disabled() {
    let mut r = Rig::new();
    r.receive("/avatar/change", String(AV.into()));
    r.path.export(AV, &[value(EMOTES)]);
    r.ok(json!({"op":"refresh"}));
    assert_eq!(r.state()["unity"], json!(["Emotes"]));
    r.ok(json!({"op":"settings","presets":false}));
    assert_eq!(r.state()["unity"], json!([]));
    assert!(!Config::load(&r.path.0).unwrap().presets);
    r.ok(json!({"op":"settings","presets":true}));
    assert_eq!(r.state()["unity"], json!(["Emotes"]));
    r.path.export(AV, &[]);
    r.ok(json!({"op":"refresh"}));
    assert_eq!(r.state()["active"], json!([]));
}

#[test]
fn matching_and_manual_priority_survive_relaunch() {
    let mut r = Rig::new();
    r.path.export(AV, &[value(LANTERN)]);
    let mut m = value(LANTERN);
    m["name"] = json!("Override");
    m["controls"].as_array_mut().unwrap().truncate(1);
    r.ok(json!({"op":"import","value":m}));
    assert_eq!(r.state()["active"], json!([]));
    r.receive("/avatar/parameters/Lantern/Light", Bool(false));
    assert_eq!(r.state()["active"][0]["source"], "Auto · Override");
    r.receive("/avatar/change", String(AV.into()));
    assert_eq!(r.state()["active"][0]["source"], "Unity · Lantern");
    r.ok(json!({"op":"mode","index":0,"value":"always"}));
    assert_eq!(r.state()["active"][0]["source"], "Manual · Override");
    assert_eq!(r.state()["active"].as_array().unwrap().len(), 3);
    let file = r.ok(json!({"op":"export","index":0}));
    let copy = value(&fs::read_to_string(file.as_str().unwrap()).unwrap());
    assert_eq!(copy["name"], "Override");
    let mut app = Runtime::new(r.path.0.clone(), true).unwrap();
    assert_eq!(
        app.request(&json!({"op":"state"}))["data"]["active"][0]["source"],
        "Manual · Override"
    );
    r.ok(json!({"op":"delete","index":0}));
    assert_eq!(r.state()["active"][0]["source"], "Unity · Lantern");
}

#[test]
fn no_scripts_hosts_or_wrong_paths_from_files() {
    let mut r = Rig::new();
    for extra in ["run", "exe", "host", "script", "startup"] {
        let mut m = value(BLOOM);
        m[extra] = json!("no");
        assert!(!r.rt.request(&json!({"op":"import","value":m}))["error"].is_null())
    }
    for bad in [
        "/input/Jump",
        "/chatbox/input",
        "/avatar/parameters/*",
        "/avatar/parameters/a\0b",
    ] {
        let mut m = value(BLOOM);
        m["controls"][0]["address"] = json!(bad);
        assert!(!r.rt.request(&json!({"op":"import","value":m}))["error"].is_null())
    }
    r.receive("/avatar/change", String("../../../not-an-id".into()));
    assert_eq!(r.state()["avatar"], "");
    assert!(load_bundle(&r.path.0, "../escape").unwrap().is_empty());
}

#[test]
fn nested_bundle_is_bounded() {
    let mut data = rosc::encoder::encode(&rosc::OscPacket::Message(rosc::OscMessage {
        addr: "/test".into(),
        args: vec![Bool(true)],
    }))
    .unwrap();
    for depth in 1..11 {
        let mut bundle = b"#bundle\0\0\0\0\0\0\0\0\x01".to_vec();
        bundle.extend_from_slice(&(data.len() as u32).to_be_bytes());
        bundle.extend(data);
        assert_eq!(decode(&bundle).is_some(), depth <= 8);
        data = bundle;
    }
    assert!(decode(b"#bundle\0bad").is_none());
}

#[test]
fn presets_detect_reuploads_without_a_bridge_or_manual_registration() {
    let mut r = Rig::new();
    r.path.preset("Bloom", value(BLOOM));
    r.ok(json!({"op":"settings","input":true}));
    let path = "/avatar/parameters/LastnoteBloomMouseDown";
    let tree = |v| Params::from([("LastnoteBloomMouseDown".into(), v)]);
    r.rt.engine
        .discovered(9000, Some(AV.into()), tree(json!(0)));
    assert!(r.state()["config"].get("unity").is_none());
    assert_eq!(r.state()["config"]["library"], json!([]));
    assert_eq!(r.state()["active"], json!([]));
    assert!(!r.rt.engine.needs_keys());
    r.rt.engine
        .discovered(9000, Some(AV.into()), tree(json!(false)));
    assert_eq!(
        r.state()["presets"],
        json!([{"name":"Bloom","active":true}])
    );
    assert!(r.rt.engine.needs_keys());
    r.rt.engine.sample(true, |_| false);
    r.rt.engine.sample(true, |k| k == 1);
    r.expect(path, &[Bool(true)]);
    r.rt.engine.discovered(9000, Some(AV.into()), Params::new());
    r.expect(path, &[Bool(false)]);
    assert_eq!(r.state()["params"], json!({}));
    assert_eq!(r.state()["active"], json!([]));
    assert!(!r.rt.engine.needs_keys());
    r.receive(path, Bool(false));
    assert_eq!(r.state()["active"][0]["source"], "Preset · Bloom");
    r.receive("/avatar/change", String(OTHER.into()));
    assert_eq!(r.state()["active"], json!([]));
    assert_eq!(r.state()["tx"], 2);
}

#[test]
fn local_echo_never_activates_a_preset_and_explicit_off_is_respected() {
    let mut r = Rig::new();
    r.path.preset("Bloom", value(BLOOM));
    r.ok(json!({"op":"refresh"}));
    let path = "/avatar/parameters/LastnoteBloomMouseDown";
    r.ok(json!({"op":"direct","name":path,"value":[false]}));
    r.expect(path, &[Bool(false)]);
    r.ok(json!({"op":"refresh"}));
    assert_eq!(r.state()["active"], json!([]));
    r.receive(path, Bool(false));
    assert_eq!(r.state()["active"][0]["source"], "Preset · Bloom");
    r.ok(json!({"op":"import","value":value(BLOOM)}));
    assert_eq!(r.state()["active"][0]["source"], "Auto · Bloom");
    assert_eq!(r.state()["conflicts"], json!([]));
    r.ok(json!({"op":"mode","index":0,"value":"off"}));
    assert_eq!(r.state()["active"], json!([]));
    r.ok(json!({"op":"delete","index":0}));
    assert_eq!(r.state()["active"][0]["source"], "Preset · Bloom");
    r.ok(json!({"op":"settings","presets":false}));
    assert_eq!(r.state()["active"], json!([]));
    assert!(!Config::load(&r.path.0).unwrap().presets);
}

#[test]
fn catalog_requires_a_selector_and_isolates_bad_files() {
    let mut r = Rig::new();
    let mut m = value(BLOOM);
    m["requires"] = json!([]);
    r.path.preset("MissingSelector", m.clone());
    m["avatar"] = json!(AV);
    r.path.preset("ById", m.clone());
    m["exe"] = json!("bad");
    r.path.preset("Invalid", m);
    let mut lantern = value(LANTERN);
    lantern["requires"] = json!(["Lantern/Light", "Lantern/Lift"]);
    lantern["avatar"] = json!(AV);
    r.path.preset("Lantern", lantern);
    r.receive("/avatar/change", String(OTHER.into()));
    assert_eq!(r.state()["active"], json!([]));
    let s = r.state();
    assert_eq!(s["presets"].as_array().unwrap().len(), 2);
    for bad in ["MissingSelector", "Invalid"] {
        assert!(s["errors"].to_string().contains(bad));
    }
    r.receive("/avatar/change", String(AV.into()));
    assert_eq!(r.state()["active"][0]["source"], "Preset · Bloom");
    r.receive("/avatar/parameters/Lantern/Light", Bool(false));
    assert_eq!(r.state()["active"].as_array().unwrap().len(), 1);
    r.receive("/avatar/parameters/Lantern/Lift", Bool(false));
    assert_eq!(r.state()["active"].as_array().unwrap().len(), 4);
    r.ok(json!({"op":"settings","osc":false}));
    assert_eq!(r.state()["active"], json!([]));
    assert_eq!(r.state()["receive"], 0);
}

#[test]
fn package_export_before_first_launch_needs_no_import_and_deduplicates_presets() {
    let root = Dir::new();
    root.preset("Bloom", value(BLOOM));
    root.export(AV, &[value(BLOOM), value(LANTERN)]);
    let mut app = Runtime::new(root.0.clone(), true).unwrap();
    assert!(app.engine.wants_osc());
    assert!(!app.engine.needs_keys());
    app.engine.discovered(
        9000,
        Some(AV.into()),
        Params::from([("LastnoteBloomMouseDown".into(), json!(false))]),
    );
    let state = app.request(&json!({"op":"state"}))["data"].clone();
    assert_eq!(state["config"]["library"], json!([]));
    assert_eq!(state["unity"], json!(["Bloom", "Lantern"]));
    assert_eq!(state["active"].as_array().unwrap().len(), 4);
    assert_eq!(state["conflicts"], json!([]));
    assert_eq!(state["active"][0]["source"], "Unity · Bloom");
    assert_eq!(state["tx"], 0);
    assert!(!root.0.join("settings.json").exists());
}

#[test]
fn identically_named_presets_follow_the_current_avatar_independently() {
    let mut r = Rig::new();
    for (file, id) in [("One", AV), ("Two", OTHER)] {
        let mut m = value(BLOOM);
        m["avatar"] = json!(id);
        m["requires"] = json!([]);
        r.path.preset(file, m);
    }
    for (id, first) in [(AV, true), (OTHER, false)] {
        r.receive("/avatar/change", String(id.into()));
        let s = r.state();
        assert_eq!(s["presets"][0]["active"], first);
        assert_eq!(s["presets"][1]["active"], !first);
    }
}
