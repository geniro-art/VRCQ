//! Desktop bindings and conditions declared by a manifest, with local edits.
use super::*;

fn shortcut<'a>(rows: &'a Value, label: &str) -> &'a Value {
    rows.as_array()
        .unwrap()
        .iter()
        .find(|r| r["label"] == label)
        .unwrap()
}

#[test]
fn unified_shortcuts_apply_to_both_sources_and_release_on_reset() {
    let rifle = "/avatar/parameters/Sample/First";
    for unity in [false, true] {
        let mut r = desktop_rig(unity);
        let path = r.path.0.join("Manifests/Sample.vrcq.json");
        let original = fs::read(&path).unwrap();
        let rows = r.ok(json!({"op":"shortcuts"}));
        assert_eq!(rows.as_array().unwrap().len(), 11);
        let id = |label| shortcut(&rows, label)["id"].as_str().unwrap();
        r.ok(json!({"op":"setShortcuts","value":{
            (id("Use")):"F7", (id("Refill")):"", (id("First tool")):"Digit5"
        }}));
        assert_eq!(fs::read(&path).unwrap(), original);
        let saved = Config::load(&r.path.0).unwrap();
        assert_eq!(saved.key_overrides.len(), 3);
        assert_eq!(saved.key_overrides[id("Refill")], "");
        assert!(r.sampled_keys().is_empty());
        r.receive(WEAPON, Int(2));
        assert_eq!(r.sampled_keys(), [2, 118]);
        r.receive(rifle, Bool(false));
        assert_eq!(r.sampled_keys(), [2, 53, 118]);
        r.rt.engine.sample(true, |k| k == 118);
        r.expect(DESKTOP, &[Int(3)]);
        r.rt.engine.sample(false, |_| false);
        r.expect(DESKTOP, &[Int(0)]);
        r.rt.engine.sample(true, |_| false);
        r.rt.engine.sample(true, |k| k == 53);
        r.expect(rifle, &[Bool(true)]);
        r.ok(json!({"op":"setShortcuts","value":{
            (id("Use")):null, (id("Refill")):null, (id("First tool")):null
        }}));
        r.expect(rifle, &[Bool(false)]);
        assert_eq!(r.sampled_keys(), [1, 2, 49, 84]);
        assert!(Config::load(&r.path.0).unwrap().key_overrides.is_empty());
        assert_eq!(fs::read(&path).unwrap(), original);
    }
}

#[test]
fn updated_defaults_keep_local_edits_and_new_actions_get_their_own_keys() {
    let mut r = desktop_rig(false);
    let rows = r.ok(json!({"op":"shortcuts"}));
    let fire = shortcut(&rows, "Use")["id"].as_str().unwrap();
    r.ok(json!({"op":"setShortcuts","value":{(fire):"F7"}}));
    let mut profile = value(SAMPLE);
    let b = &mut profile["bindings"]["Sample/Action"];
    b["pulses"][0]["label"] = json!("Shoot");
    b["pulses"][0]["key"] = json!("F6");
    b["pulses"][1]["key"] = json!("F7");
    b["pulses"].as_array_mut().unwrap().reverse();
    profile["controls"].as_array_mut().unwrap().push(json!({
        "kind":"hold", "optional":true, "label":"Light", "address":"/avatar/parameters/Sample/Light"
    }));
    profile["bindings"]["Sample/Light"] = json!("F9");
    r.path.preset("Sample", profile);
    let mut restarted = Runtime::new(r.path.0.clone(), true).unwrap();
    let rows = restarted.request(&json!({"op":"shortcuts"}))["data"].clone();
    assert_eq!(shortcut(&rows, "Shoot")["key"], "F7");
    assert_eq!(shortcut(&rows, "Shoot")["default"], "F6");
    assert_eq!(shortcut(&rows, "Refill")["key"], "");
    assert_eq!(shortcut(&rows, "Light")["key"], "F9");
    assert_eq!(shortcut(&rows, "Light")["changed"], false);
    let result = restarted.request(&json!({"op":"setShortcuts","value":{(fire):null}}));
    assert!(result["error"].is_null(), "{result}");
    let rows = restarted.request(&json!({"op":"shortcuts"}))["data"].clone();
    assert_eq!(shortcut(&rows, "Shoot")["key"], "F6");
    assert_eq!(shortcut(&rows, "Refill")["key"], "F7");
}

#[test]
fn invalid_shortcut_changes_do_not_partially_save() {
    let mut r = desktop_rig(false);
    let rows = r.ok(json!({"op":"shortcuts"}));
    let fire = shortcut(&rows, "Use")["id"].as_str().unwrap();
    let rifle = shortcut(&rows, "First tool")["id"].as_str().unwrap();
    for edits in [
        json!({(fire):"F7","unknown":"Alt"}),
        json!({(fire):"F7",(rifle):"Win"}),
        json!({(fire):"MouseRight"}),
        json!({(fire):"VK_02"}),
        json!({(fire):true}),
    ] {
        let result = r.rt.request(&json!({"op":"setShortcuts","value":edits}));
        assert!(result["error"].is_string(), "{result}");
        assert_eq!(r.ok(json!({"op":"shortcuts"})), rows);
        assert!(Config::load(&r.path.0).unwrap().key_overrides.is_empty());
    }
    for (path, v) in [
        ("/bindings/Sample~1Unknown", json!("F2")),
        ("/bindings/Sample~1Left", json!("Digit10")),
        ("/controls/1/key", json!("Q")),
        ("/bindings/Sample~1Action/pulses/0/value", json!(6)),
        ("/bindings/Sample~1Action/pulses/0/key", json!("MouseRight")),
        ("/controls/0/optional", json!(true)),
    ] {
        let mut m = value(SAMPLE);
        if path.starts_with("/controls/1") {
            m["controls"][1]["key"] = v;
        } else if path.ends_with("optional") {
            m["controls"][0]["optional"] = v;
        } else if path.ends_with("Unknown") {
            m["bindings"]["Sample/Unknown"] = v;
        } else {
            *m.pointer_mut(path).unwrap() = v;
        }
        let profile: Manifest = serde_json::from_value(m).unwrap();
        assert!(profile.check().is_err(), "{path}");
    }
}

#[test]
fn old_sidecar_works_alone_and_is_ignored_after_updating_in_place() {
    let mut r = Rig::new();
    r.path.preset("Sample", value(LEGACY));
    let file = r.path.0.join("Manifests/Sample.bindings.json");
    fs::write(&file, BINDINGS).unwrap();
    r.ok(json!({"op":"refresh"}));
    let rows = r.ok(json!({"op":"shortcuts"}));
    assert_eq!(rows.as_array().unwrap().len(), 3);
    let id = shortcut(&rows, "Use")["id"].as_str().unwrap();
    r.ok(json!({"op":"setShortcuts","value":{(id):"G"}}));
    r.path.preset("Sample", value(SAMPLE));
    fs::write(&file, "unused sidecar").unwrap();
    r.path.export(AV, &[value(SAMPLE)]);
    r.receive("/avatar/change", String(AV.into()));
    r.receive(DESKTOP, Int(0));
    r.receive(WEAPON, Int(2));
    let state = r.state();
    assert_eq!(state["presets"].as_array().unwrap().len(), 1);
    assert_eq!(state["conflicts"], json!([]));
    assert_eq!(state["errors"][2], "");
    let rows = r.ok(json!({"op":"shortcuts"}));
    assert_eq!(rows.as_array().unwrap().len(), 11);
    assert_eq!(shortcut(&rows, "Use")["key"], "G");
    assert_eq!(fs::read_to_string(&file).unwrap(), "unused sidecar");
}

#[test]
fn modifier_pulses_and_release() {
    for (weapon, unity) in [(1, false), (2, true)] {
        let mut r = desktop_rig(unity);
        let state = r.state();
        assert_eq!(state["active"].as_array().unwrap().len(), 1);
        assert_eq!(state["active"][0]["armed"], false);
        assert_eq!(
            state["active"][0]["source"],
            if unity {
                "Unity · Sample"
            } else {
                "Preset · Sample"
            }
        );
        assert!(!r.rt.engine.needs_keys());
        r.receive(WEAPON, Int(weapon));
        assert!(r.rt.engine.needs_keys());
        r.rt.engine.sample(true, |_| false);
        r.rt.engine.sample(true, |k| k == 2);
        r.expect(DESKTOP, &[Int(2)]);
        r.rt.engine.sample(true, |k| k == 1 || k == 2);
        r.expect(DESKTOP, &[Int(4)]);
        for _ in 0..10 {
            r.rt.engine.sample(true, |k| k == 1 || k == 2);
        }
        assert_eq!(r.state()["tx"], 2);
        std::thread::sleep(Duration::from_millis(110));
        r.rt.tick();
        r.expect(DESKTOP, &[Int(2)]);
        r.rt.engine.sample(true, |k| matches!(k, 2 | 4 | 0x52));
        assert_eq!(r.state()["tx"], 3, "R and middle click must not refill");
        r.rt.engine.sample(true, |k| k == 2 || k == 0x54);
        r.expect(DESKTOP, &[Int(5)]);
        r.rt.engine.sample(true, |k| k == 2 || k == 0x54);
        r.rt.engine.sample(true, |_| false);
        assert_eq!(r.state()["tx"], 4);
        std::thread::sleep(Duration::from_millis(110));
        r.rt.tick();
        r.expect(DESKTOP, &[Int(1)]);
        r.rt.engine.sample(true, |k| k == 1);
        r.expect(DESKTOP, &[Int(3)]);
        r.rt.engine.sample(false, |_| panic!("no background input"));
        r.expect(DESKTOP, &[Int(0)]);
        std::thread::sleep(Duration::from_millis(110));
        r.rt.tick();
        r.rt.engine.sample(true, |k| k == 1);
        assert_eq!(r.state()["tx"], 7);
        r.touch(0, json!(0));
        r.expect(DESKTOP, &[Int(2)]);
        r.touch(0, json!(2));
        r.expect(DESKTOP, &[Int(5)]);
        r.receive(WEAPON, Int(0));
        r.expect(DESKTOP, &[Int(0)]);
        assert!(!r.rt.engine.needs_keys());
        r.receive(WEAPON, Int(weapon));
        r.receive("/avatar/parameters/VRMode", Int(1));
        assert!(!r.rt.engine.needs_keys());
        assert_eq!(r.state()["held"], json!([]));
    }
}

#[test]
fn an_available_integer_binding_owns_a_shared_key() {
    let mut r = desktop_rig(true);
    let flower = "/avatar/parameters/Basic/Hold";
    r.path.preset("Basic", value(BASIC));
    r.ok(json!({"op":"refresh"}));
    r.receive(flower, Bool(false));
    r.rt.engine.sample(true, |_| false);
    r.rt.engine.sample(true, |k| k == 1);
    r.expect(flower, &[Bool(true)]);
    r.receive(WEAPON, Int(1));
    r.expect(flower, &[Bool(false)]);
    r.rt.engine.sample(true, |_| false);
    r.rt.engine.sample(true, |k| k == 1);
    r.expect(DESKTOP, &[Int(3)]);
    r.receive("/avatar/change", String(OTHER.into()));
    r.expect(DESKTOP, &[Int(0)]);
    assert_eq!(r.state()["tx"], 4);
}

#[test]
fn conditions_limit_physical_input_and_leave_other_profiles_alone() {
    let mut r = desktop_rig(false);
    let on = "/avatar/parameters/Sample/On";
    let lean = "/avatar/parameters/Sample/Left";
    let mode = "/avatar/parameters/VRMode";
    let (left, q, t) = (1, u16::from(b'Q'), u16::from(b'T'));
    r.path.preset("Basic", value(BASIC));
    r.ok(json!({"op":"refresh"}));
    r.receive("/avatar/parameters/Basic/Hold", Bool(false));
    r.receive(on, Bool(false));
    r.receive(lean, Bool(false));
    assert_eq!(r.sampled_keys(), [left]);
    r.receive(on, Bool(true));
    assert_eq!(r.sampled_keys(), [left, q]);
    r.receive(WEAPON, Int(1));
    assert_eq!(r.sampled_keys(), [left, 2, q, t]);
    r.rt.engine.sample(true, |key| key == q);
    r.expect(lean, &[Bool(true)]);
    r.receive(on, Bool(false));
    r.expect(lean, &[Bool(false)]);
    assert_eq!(r.sampled_keys(), [left]);
    r.receive(on, Bool(true));
    r.receive(mode, Int(1));
    assert_eq!(r.sampled_keys(), [left]);
    r.receive(mode, Int(0));
    r.ok(json!({"op":"profile","name":"Sample","value":false}));
    assert_eq!(r.sampled_keys(), [left]);
    r.ok(json!({"op":"pause","value":true}));
    assert!(r.sampled_keys().is_empty());
}

#[test]
fn any_profile_can_be_switched_off() {
    let mut r = desktop_rig(false);
    let flower = "/avatar/parameters/Basic/Hold";
    r.path.preset("Basic", value(BASIC));
    r.ok(json!({"op":"refresh"}));
    r.receive(flower, Bool(false));
    r.receive(WEAPON, Int(1));
    r.ok(json!({"op":"profile","name":"Basic","value":false}));
    r.rejected(json!({"op":"direct","name":flower,"value":[true]}));
    r.rejected(json!({"op":"profile","name":"Unknown","value":false}));
    r.touch(1, json!(0));
    r.expect(DESKTOP, &[Int(2)]);
    r.ok(json!({"op":"profile","name":"Basic","value":true}));
    r.touch(0, json!(true));
    r.expect(flower, &[Bool(true)]);
}

#[test]
fn a_manifest_without_the_new_fields_is_not_gated() {
    let mut r = Rig::new();
    let light = "/avatar/parameters/Plain/Light";
    r.path.preset(
        "Plain",
        json!({"version":1,"name":"Plain","requires":["Plain/Light"],"controls":[
            {"label":"Light","kind":"hold","address":light}],"bindings":{"Plain/Light":"T"}}),
    );
    r.ok(json!({"op":"settings","input":true}));
    r.receive("/avatar/change", String(AV.into()));
    r.receive(light, Bool(false));
    r.receive("/avatar/parameters/Plain/On", Bool(false));
    r.receive("/avatar/parameters/VRMode", Int(1));
    assert_eq!(r.sampled_keys(), [u16::from(b'T')]);
}

#[test]
fn invalid_conditions_and_sidesteps_are_rejected() {
    let sample = value(SAMPLE);
    let check =
        |m: Value| serde_json::from_value::<Manifest>(m).map_or(true, |m| m.check().is_err());
    assert!(!check(sample.clone()));
    for (path, v) in [
        ("/when", json!({"Sample/On":[]})),
        ("/when", json!({"Sample/On":{}})),
        ("/when", json!({"Sample/On":{"min":2,"max":1}})),
        ("/when", json!({"Sample/*":[1]})),
        ("/when", json!({"Sample/On":{"above":1}})),
        ("/controls/7/when", json!({"Sample/Tool":["2"]})),
        ("/desktop", json!(false)),
        ("/sidestep/left", json!("Sample/Right")),
        ("/sidestep/left", json!("Sample/Unknown")),
        ("/sidestep/offset", json!("Sample/Zoom")),
        ("/sidestep/range", json!(2)),
        ("/sidestep/reach", json!([])),
        ("/sidestep/reach/0/metres", json!(0.5)),
        ("/sidestep/reach/0/upright", json!(0.9)),
    ] {
        let mut m = sample.clone();
        *m.pointer_mut(path).unwrap() = v.clone();
        assert!(check(m), "{path} {v}");
    }
}

#[test]
fn switching_a_profile_off_releases_only_its_controls() {
    let mut r = desktop_rig(true);
    let flower = "/avatar/parameters/Basic/Hold";
    let lean = "/avatar/parameters/Sample/Left";
    let other = "/avatar/parameters/Sample/Unrelated";
    r.path.preset("Basic", value(BASIC));
    r.path.preset(
        "Keys",
        json!({"version":1, "name":"Keys", "requires":["Sample/Tool"], "controls":[
            {"label":"Other","kind":"hold","address":other,"key":"F1"}
        ]}),
    );
    r.ok(json!({"op":"refresh"}));
    r.receive(flower, Bool(false));
    r.receive(lean, Bool(false));
    r.receive(other, Bool(false));
    r.receive(WEAPON, Int(1));
    r.rt.engine.sample(true, |_| false);
    r.rt.engine.sample(true, |k| k == 112);
    r.expect(other, &[Bool(true)]);
    r.rt.engine
        .sample(true, |k| k == 112 || k == u16::from(b'Q'));
    r.expect(lean, &[Bool(true)]);
    r.touch(0, json!(1));
    r.expect(DESKTOP, &[Int(3)]);
    r.ok(json!({"op":"profile","name":"Sample","value":false}));
    r.expect(DESKTOP, &[Int(0)]);
    r.expect(lean, &[Bool(false)]);
    r.ok(json!({"op":"refresh"}));
    let s = r.state();
    assert_eq!(s["held"], json!([other]));
    assert_eq!(s["config"]["input"], true);
    assert_eq!(s["disabledProfiles"], json!(["Sample"]));
    assert!(
        r.rt.engine
            .dispatch(&json!({"op":"direct","name":DESKTOP,"value":[2]}))
            .is_err()
    );
    for (i, a) in s["active"].as_array().unwrap().iter().enumerate() {
        if a["profile"] == "Sample" {
            assert_eq!(a["armed"], false);
            assert!(
                r.rt.engine
                    .dispatch(
                        &json!({"op":"touch","generation":s["generation"],"index":i,"value":true})
                    )
                    .is_err()
            );
        }
    }
    std::thread::sleep(Duration::from_millis(110));
    r.rt.tick();
    assert_eq!(r.state()["tx"], 5);
    r.rt.engine.sample(true, |_| false);
    r.expect(other, &[Bool(false)]);
    r.rt.engine
        .sample(true, |k| k == 1 || k == 2 || k == u16::from(b'Q'));
    r.expect(flower, &[Bool(true)]);
    r.ok(json!({"op":"profile","name":"Sample","value":true}));
    r.expect(flower, &[Bool(false)]);
    assert!(r.state()["held"].as_array().unwrap().is_empty());
    r.touch(0, json!(0));
    r.expect(DESKTOP, &[Int(2)]);
    r.ok(json!({"op":"profile","name":"Sample","value":false}));
    r.expect(DESKTOP, &[Int(0)]);
    r.receive("/avatar/change", String(OTHER.into()));
    r.receive(DESKTOP, Int(0));
    r.receive(WEAPON, Int(2));
    assert_eq!(r.state()["disabledProfiles"], json!(["Sample"]));
    assert!(
        r.state()["active"]
            .as_array()
            .unwrap()
            .iter()
            .any(|a| a["bindings"].is_object() && a["armed"] == false)
    );
}

#[test]
fn shortcuts_cannot_add_arbitrary_keys_or_values() {
    let root = Dir::new();
    root.preset("Sample", value(LEGACY));
    let dir = root.0.join("Manifests");
    for (path, v) in [
        ("/modifier/key", json!("VK_FF")),
        ("/modifier/key", json!("VK_01")),
        ("/pulses/0/value", json!(6)),
        ("/when", json!("Unknown")),
        ("/pulses/0/key", json!("MouseRight")),
    ] {
        let mut b = value(BINDINGS);
        *b.pointer_mut(path).unwrap() = v;
        fs::write(dir.join("Sample.bindings.json"), b.to_string()).unwrap();
        let catalog = Catalog::load(&dir);
        assert!(catalog.presets.is_empty() && !catalog.errors.is_empty());
    }
}

#[test]
fn a_control_condition_adds_its_keys_only_while_met() {
    for unity in [false, true] {
        let mut r = desktop_rig(unity);
        let down = "/avatar/parameters/Sample/Near";
        let up = "/avatar/parameters/Sample/Far";
        let h = u16::from(b'H');
        let j = u16::from(b'J');
        let battle = "/avatar/parameters/Sample/On";
        r.receive(battle, Bool(true));
        r.receive(WEAPON, Int(2));
        assert_eq!(r.sampled_keys(), [1, 2, 84]);
        r.receive(down, Bool(false));
        r.receive(up, Bool(false));
        assert_eq!(r.sampled_keys(), [1, 2, h, j, 84]);
        r.rt.engine.sample(true, |k| k == 2);
        r.expect(DESKTOP, &[Int(2)]);
        for (code, name) in [(h, down), (j, up)] {
            for _ in 0..6 {
                r.rt.engine.sample(true, |k| k == 2 || k == code);
            }
            r.expect(name, &[Bool(true)]);
            r.rt.engine.sample(true, |k| k == 2);
            r.expect(name, &[Bool(false)]);
        }
        r.rt.engine.sample(true, |_| false);
        r.expect(DESKTOP, &[Int(1)]);
        r.receive(WEAPON, Int(1));
        assert_eq!(r.sampled_keys(), [1, 2, 84]);
        r.receive(WEAPON, Int(0));
        assert!(r.sampled_keys().is_empty());
        r.receive(WEAPON, Int(2));
        r.receive(battle, Bool(false));
        assert!(r.sampled_keys().is_empty());
        r.receive(battle, Bool(true));
        r.receive("/avatar/parameters/VRMode", Int(1));
        assert!(r.sampled_keys().is_empty());
        r.receive("/avatar/parameters/VRMode", Int(0));
        r.ok(json!({"op":"profile","name":"Sample","value":false}));
        assert!(r.sampled_keys().is_empty());
    }
}

#[test]
fn a_hold_sends_once_per_press_and_does_not_interrupt_the_modifier() {
    let mut r = desktop_rig(false);
    let zoom = "/avatar/parameters/Sample/Zoom";
    r.receive(WEAPON, Int(2));
    assert!(!r.sampled_keys().contains(&0x12));
    r.receive(zoom, Bool(false));
    assert!(r.sampled_keys().contains(&0x12));
    r.rt.engine.sample(true, |k| k == 2);
    r.expect(DESKTOP, &[Int(2)]);
    for _ in 0..2 {
        for _ in 0..12 {
            r.rt.engine.sample(true, |k| k == 2 || k == 0x12);
        }
        r.expect(zoom, &[Bool(true)]);
        r.rt.engine.sample(true, |k| k == 2);
        r.expect(zoom, &[Bool(false)]);
    }
    r.rt.engine.sample(true, |_| false);
    r.expect(DESKTOP, &[Int(1)]);
}

#[test]
fn sidestep_uses_avatar_feedback_and_stops_both_outputs_on_focus_loss() {
    let mut r = desktop_rig(false);
    let lean = "/avatar/parameters/Sample/Left";
    let offset = "/avatar/parameters/Sample/Offset";
    for (name, arg) in [
        ("VRMode", Int(0)),
        ("Sample/On", Bool(true)),
        ("Sample/Health", Int(100)),
        ("Grounded", Bool(true)),
        ("Upright", Float(1.)),
        ("Sample/Left", Bool(false)),
        ("VelocityX", Float(0.)),
        ("VelocityZ", Float(0.)),
        ("Sample/Tool", Int(2)),
        ("Sample/Pose", Int(2)),
    ] {
        r.receive(&format!("/avatar/parameters/{name}"), arg);
    }
    let hold = |k| k == b'Q' as u16;
    r.rt.engine.sample(true, |_| false);
    r.rt.engine.sample(true, hold);
    r.expect(lean, &[Bool(true)]);
    std::thread::sleep(Duration::from_millis(170));
    r.rt.engine.sample(true, hold);
    assert_eq!(r.state()["tx"], 1, "no offset on this avatar");
    r.rt.engine.sample(true, |_| false);
    r.expect(lean, &[Bool(false)]);
    r.receive(offset, Float(0.));
    r.rt.engine.sample(true, hold);
    r.expect(lean, &[Bool(true)]);
    for _ in 0..22 {
        std::thread::sleep(Duration::from_millis(8));
        r.rt.engine.sample(true, hold);
    }
    r.expect(offset, &[Float(-1. / 127.)]);
    r.expect("/input/Horizontal", &[Float(-0.46)]);
    r.rt.engine.sample(false, |_| false);
    r.expect("/input/Horizontal", &[Float(0.)]);
    r.expect(offset, &[Float(0.)]);
    r.expect(lean, &[Bool(false)]);
    assert_eq!(r.state()["held"], json!([]));
}
