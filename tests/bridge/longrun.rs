//! The longrun desktop bindings, including edits and older releases.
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
    let rifle = "/avatar/parameters/LR_SelectRifle";
    for unity in [false, true] {
        let mut r = desktop_rig(unity);
        let path = r.path.0.join("Manifests/Longrun.vrcq.json");
        let original = fs::read(&path).unwrap();
        let rows = r.ok(json!({"op":"shortcuts"}));
        assert_eq!(rows.as_array().unwrap().len(), 11);
        let id = |label| shortcut(&rows, label)["id"].as_str().unwrap();
        r.ok(json!({"op":"setShortcuts","value":{
            (id("Fire")):"F7", (id("Reload")):"", (id("Rifle")):"Digit5"
        }}));
        assert_eq!(fs::read(&path).unwrap(), original);
        let saved = Config::load(&r.path.0).unwrap();
        assert_eq!(saved.key_overrides.len(), 3);
        assert_eq!(saved.key_overrides[id("Reload")], "");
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
            (id("Fire")):null, (id("Reload")):null, (id("Rifle")):null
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
    let fire = shortcut(&rows, "Fire")["id"].as_str().unwrap();
    r.ok(json!({"op":"setShortcuts","value":{(fire):"F7"}}));
    let mut profile = value(LONGRUN);
    let b = &mut profile["bindings"]["LR_Desktop"];
    b["pulses"][0]["label"] = json!("Shoot");
    b["pulses"][0]["key"] = json!("F6");
    b["pulses"][1]["key"] = json!("F7");
    b["pulses"].as_array_mut().unwrap().reverse();
    profile["controls"].as_array_mut().unwrap().push(json!({
        "kind":"hold", "optional":true, "label":"Light", "address":"/avatar/parameters/LR_Light"
    }));
    profile["bindings"]["LR_Light"] = json!("F9");
    r.path.preset("Longrun", profile);
    let mut restarted = Runtime::new(r.path.0.clone(), true).unwrap();
    let rows = restarted.request(&json!({"op":"shortcuts"}))["data"].clone();
    assert_eq!(shortcut(&rows, "Shoot")["key"], "F7");
    assert_eq!(shortcut(&rows, "Shoot")["default"], "F6");
    assert_eq!(shortcut(&rows, "Reload")["key"], "");
    assert_eq!(shortcut(&rows, "Light")["key"], "F9");
    assert_eq!(shortcut(&rows, "Light")["changed"], false);
    let result = restarted.request(&json!({"op":"setShortcuts","value":{(fire):null}}));
    assert!(result["error"].is_null(), "{result}");
    let rows = restarted.request(&json!({"op":"shortcuts"}))["data"].clone();
    assert_eq!(shortcut(&rows, "Shoot")["key"], "F6");
    assert_eq!(shortcut(&rows, "Reload")["key"], "F7");
}

#[test]
fn invalid_shortcut_changes_do_not_partially_save() {
    let mut r = desktop_rig(false);
    let rows = r.ok(json!({"op":"shortcuts"}));
    let fire = shortcut(&rows, "Fire")["id"].as_str().unwrap();
    let rifle = shortcut(&rows, "Rifle")["id"].as_str().unwrap();
    for edits in [
        json!({(fire):"F7","unknown":"Alt"}),
        json!({(fire):"F7",(rifle):"Win"}),
        json!({(fire):"MouseRight"}),
        json!({(fire):true}),
    ] {
        let result = r.rt.request(&json!({"op":"setShortcuts","value":edits}));
        assert!(result["error"].is_string(), "{result}");
        assert_eq!(r.ok(json!({"op":"shortcuts"})), rows);
        assert!(Config::load(&r.path.0).unwrap().key_overrides.is_empty());
    }
    for (path, v) in [
        ("/bindings/LR_Unknown", json!("F2")),
        ("/bindings/LR_LeanLeft", json!("A")),
        ("/controls/1/key", json!("Q")),
        ("/bindings/LR_Desktop/pulses/0/value", json!(6)),
        ("/bindings/LR_Desktop/pulses/0/key", json!("MouseRight")),
        ("/controls/0/optional", json!(true)),
    ] {
        let mut m = value(LONGRUN);
        if path.starts_with("/controls/1") {
            m["controls"][1]["key"] = v;
        } else if path.ends_with("optional") {
            m["controls"][0]["optional"] = v;
        } else if path.ends_with("Unknown") {
            m["bindings"]["LR_Unknown"] = v;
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
    r.path.preset("Longrun", value(LEGACY));
    let file = r.path.0.join("Manifests/Longrun.bindings.json");
    fs::write(&file, BINDINGS).unwrap();
    r.ok(json!({"op":"refresh"}));
    let rows = r.ok(json!({"op":"shortcuts"}));
    assert_eq!(rows.as_array().unwrap().len(), 3);
    let id = shortcut(&rows, "Fire")["id"].as_str().unwrap();
    r.ok(json!({"op":"setShortcuts","value":{(id):"G"}}));
    r.path.preset("Longrun", value(LONGRUN));
    fs::write(&file, "unused sidecar").unwrap();
    let old = json!({"version":1,"name":"longrun scope","requires":["LR_Battle","LR_ScopeZoom"],
        "controls":[{"label":"Rifle 4x / 8x","kind":"hold","key":"Alt","address":"/avatar/parameters/LR_ScopeZoom"}]});
    r.path.preset("LongrunZoom", old.clone());
    r.path.export(AV, &[value(LEGACY), old]);
    r.receive("/avatar/change", String(AV.into()));
    r.receive(DESKTOP, Int(0));
    r.receive(WEAPON, Int(2));
    r.receive("/avatar/parameters/LR_Battle", Bool(true));
    r.receive("/avatar/parameters/LR_ScopeZoom", Bool(false));
    let state = r.state();
    assert_eq!(state["presets"].as_array().unwrap().len(), 1);
    assert_eq!(state["conflicts"], json!([]));
    assert_eq!(state["errors"][2], "");
    let rows = r.ok(json!({"op":"shortcuts"}));
    assert_eq!(rows.as_array().unwrap().len(), 11);
    assert_eq!(shortcut(&rows, "Fire")["key"], "G");
    assert_eq!(fs::read_to_string(&file).unwrap(), "unused sidecar");
}

#[test]
fn longrun_equipment_ads_single_shot_reload_and_release() {
    for (weapon, unity) in [(1, false), (2, true)] {
        let mut r = desktop_rig(unity);
        let state = r.state();
        assert_eq!(state["active"].as_array().unwrap().len(), 1);
        assert_eq!(state["active"][0]["armed"], false);
        assert_eq!(
            state["active"][0]["source"],
            if unity {
                "Unity · longrun"
            } else {
                "Preset · longrun"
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
        assert_eq!(r.state()["tx"], 3, "R and middle click must not reload");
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
fn longrun_owns_left_click_while_equipped_and_releases_on_switch() {
    let mut r = desktop_rig(true);
    let flower = "/avatar/parameters/LastnoteBloomMouseDown";
    r.path.preset("Bloom", value(BLOOM));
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
fn longrun_reads_only_enabled_desktop_buttons_and_leaves_bloom_alone() {
    let mut r = desktop_rig(false);
    let battle = "/avatar/parameters/LR_Battle";
    let lean = "/avatar/parameters/LR_LeanLeft";
    r.path.preset("Bloom", value(BLOOM));
    r.path.preset(
        "Keys",
        json!({"version":1,"name":"Keys","requires":["LR_Battle"],"controls":[
            {"label":"Lean","kind":"hold","address":lean,"key":"Q"},
            {"label":"Rifle","kind":"hold","address":"/avatar/parameters/LR_SelectRifle","key":"Digit1"}
        ]}),
    );
    r.ok(json!({"op":"refresh"}));
    r.receive("/avatar/parameters/LastnoteBloomMouseDown", Bool(false));
    r.receive(battle, Bool(false));
    r.receive(lean, Bool(false));
    assert_eq!(r.sampled_keys(), [1]);
    r.receive(battle, Bool(true));
    assert_eq!(r.sampled_keys(), [1, b'Q' as u16]);
    r.receive(WEAPON, Int(1));
    assert_eq!(r.sampled_keys(), [1, 2, b'Q' as u16, b'T' as u16]);
    r.rt.engine.sample(true, |key| key == b'Q' as u16);
    r.expect(lean, &[Bool(true)]);
    r.receive(battle, Bool(false));
    r.expect(lean, &[Bool(false)]);
    assert_eq!(r.sampled_keys(), [1]);
    r.receive(battle, Bool(true));
    r.receive("/avatar/parameters/VRMode", Int(1));
    assert_eq!(r.sampled_keys(), [1]);
    r.receive("/avatar/parameters/VRMode", Int(0));
    r.ok(json!({"op":"longrun","value":false}));
    assert_eq!(r.sampled_keys(), [1]);
    r.ok(json!({"op":"pause","value":true}));
    assert!(r.sampled_keys().is_empty());
}

#[test]
fn longrun_switch_releases_only_its_controls_and_restores_bloom() {
    let mut r = desktop_rig(true);
    let flower = "/avatar/parameters/LastnoteBloomMouseDown";
    let lean = "/avatar/parameters/LR_LeanLeft";
    let other = "/avatar/parameters/LR_Unrelated";
    r.path.preset("Bloom", value(BLOOM));
    r.path.preset(
        "Keys",
        json!({"version":1, "name":"Keys", "requires":["LR_Weapon"], "controls":[
            {"label":"Lean","kind":"hold","address":lean,"key":"Q"},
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
    r.ok(json!({"op":"longrun","value":false}));
    r.expect(DESKTOP, &[Int(0)]);
    r.expect(lean, &[Bool(false)]);
    r.ok(json!({"op":"refresh"}));
    let s = r.state();
    assert_eq!(s["held"], json!([other]));
    assert_eq!(s["config"]["input"], true);
    assert_eq!(s["longrunEnabled"], false);
    assert!(
        r.rt.engine
            .dispatch(&json!({"op":"direct","name":DESKTOP,"value":[2]}))
            .is_err()
    );
    for (i, a) in s["active"].as_array().unwrap().iter().enumerate() {
        if a["longrun"] == true {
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
    r.ok(json!({"op":"longrun","value":true}));
    r.expect(flower, &[Bool(false)]);
    assert!(r.state()["held"].as_array().unwrap().is_empty());
    r.touch(0, json!(0));
    r.expect(DESKTOP, &[Int(2)]);
    r.ok(json!({"op":"longrun","value":false}));
    r.expect(DESKTOP, &[Int(0)]);
    r.receive("/avatar/change", String(OTHER.into()));
    r.receive(DESKTOP, Int(0));
    r.receive(WEAPON, Int(2));
    assert_eq!(r.state()["longrunEnabled"], false);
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
    root.preset("Longrun", value(LEGACY));
    let dir = root.0.join("Manifests");
    for (path, v) in [
        ("/modifier/key", json!("R")),
        ("/pulses/0/value", json!(6)),
        ("/when", json!("Unknown")),
        ("/pulses/0/key", json!("MouseRight")),
    ] {
        let mut b = value(BINDINGS);
        *b.pointer_mut(path).unwrap() = v;
        fs::write(dir.join("Longrun.bindings.json"), b.to_string()).unwrap();
        let catalog = Catalog::load(&dir);
        assert!(catalog.presets.is_empty() && !catalog.errors.is_empty());
    }
}

#[test]
fn longrun_zero_only_reads_h_and_j_for_a_desktop_rifle_and_keeps_ads() {
    for unity in [false, true] {
        let mut r = desktop_rig(unity);
        let down = "/avatar/parameters/LR_ZeroDown";
        let up = "/avatar/parameters/LR_ZeroUp";
        let h = u16::from(b'H');
        let j = u16::from(b'J');
        let battle = "/avatar/parameters/LR_Battle";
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
        r.ok(json!({"op":"longrun","value":false}));
        assert!(r.sampled_keys().is_empty());
    }
}

#[test]
fn longrun_alt_is_one_hold_per_press_and_does_not_interrupt_aim() {
    let mut r = desktop_rig(false);
    let zoom = "/avatar/parameters/LR_ScopeZoom";
    r.path.preset(
        "LongrunZoom",
        json!({"version":1,"name":"longrun scope","requires":["LR_Battle","LR_ScopeZoom"],
            "controls":[{"label":"Rifle 4x / 8x","kind":"hold","key":"Alt","address":zoom}]}),
    );
    r.ok(json!({"op":"refresh"}));
    r.receive("/avatar/parameters/LR_Battle", Bool(true));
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
    r.receive("/avatar/parameters/VRMode", Int(1));
    assert!(!r.sampled_keys().contains(&0x12));
    r.receive("/avatar/parameters/VRMode", Int(0));
    r.ok(json!({"op":"longrun","value":false}));
    assert!(!r.sampled_keys().contains(&0x12));
}

#[test]
fn longrun_lean_uses_avatar_feedback_and_stops_both_outputs_on_focus_loss() {
    let mut r = desktop_rig(false);
    let lean = "/avatar/parameters/LR_LeanLeft";
    let offset = "/avatar/parameters/LR_LeanOffset";
    r.path.preset(
        "Keys",
        json!({"version":1,"name":"Keys","requires":["LR_Battle"],
        "controls":[{"label":"Lean","kind":"hold","address":lean,"key":"Q"}]}),
    );
    r.ok(json!({"op":"refresh"}));
    for (name, arg) in [
        ("VRMode", Int(0)),
        ("LR_Battle", Bool(true)),
        ("LR_HP", Int(100)),
        ("Grounded", Bool(true)),
        ("Upright", Float(1.)),
        ("LR_LeanLeft", Bool(false)),
        ("VelocityX", Float(0.)),
        ("VelocityZ", Float(0.)),
        ("LR_Weapon", Int(2)),
        ("LR_RifleMotion", Int(28)),
    ] {
        r.receive(&format!("/avatar/parameters/{name}"), arg);
    }
    let hold = |k| k == b'Q' as u16;
    r.rt.engine.sample(true, |_| false);
    r.rt.engine.sample(true, hold);
    r.expect(lean, &[Bool(true)]);
    std::thread::sleep(Duration::from_millis(170));
    r.rt.engine.sample(true, hold);
    assert_eq!(r.state()["tx"], 1, "older avatar");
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
