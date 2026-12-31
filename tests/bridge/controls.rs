//! Panel controls, physical keys, chat and trackers.
use super::*;

#[test]
fn short_voice_and_posture_taps_are_visible_across_frames() {
    let mut r = Rig::new();
    assert_eq!(r.state()["micMuted"], Value::Null);
    assert_eq!(r.state()["afk"], Value::Null);
    r.receive("/avatar/parameters/MuteSelf", Bool(true));
    r.receive("/avatar/parameters/AFK", Bool(false));
    for name in ["Voice", "ToggleSitStand", "AFKToggle", "PanicButton"] {
        let path = format!("/input/{name}");
        let press = |down: bool| json!({"op":"button","name":name,"value":down});
        r.ok(press(true));
        r.expect(&path, &[Int(1)]);
        r.ok(press(false));
        r.rt.tick();
        assert_eq!(r.state()["held"], json!([path]));
        std::thread::sleep(Duration::from_millis(120));
        r.rt.tick();
        r.expect(&path, &[Int(0)]);
        r.ok(press(true));
        r.expect(&path, &[Int(1)]);
        r.ok(json!({"op":"blur"}));
        r.expect(&path, &[Int(0)]);
        assert_eq!(r.state()["held"], json!([]));
    }
    assert_eq!(
        r.state()["micMuted"],
        true,
        "Pressing is not a mute acknowledgement"
    );
    assert_eq!(r.state()["afk"], false);
    r.receive("/avatar/parameters/MuteSelf", Bool(false));
    assert_eq!(r.state()["micMuted"], false);
    r.receive("/avatar/parameters/AFK", Bool(true));
    assert_eq!(r.state()["afk"], true);
}

#[test]
fn running_stays_on_without_focus_until_switched_off_or_paused() {
    let mut r = Rig::new();
    let run = |on: bool| json!({"op":"button","name":"Run","value":on});
    r.ok(run(true));
    r.expect("/input/Run", &[Int(1)]);
    r.ok(json!({"op":"button","name":"MoveForward","value":true}));
    r.expect("/input/MoveForward", &[Int(1)]);
    r.ok(json!({"op":"blur"}));
    r.expect("/input/MoveForward", &[Int(0)]);
    assert_eq!(r.state()["held"], json!(["/input/Run"]));
    // A hidden panel stops polling.
    std::thread::sleep(Duration::from_millis(1600));
    r.rt.tick();
    assert_eq!(r.state()["held"], json!(["/input/Run"]));
    r.ok(run(false));
    r.expect("/input/Run", &[Int(0)]);
    r.ok(run(true));
    r.expect("/input/Run", &[Int(1)]);
    r.ok(json!({"op":"pause","value":true}));
    r.expect("/input/Run", &[Int(0)]);
    assert_eq!(r.state()["held"], json!([]));
}

#[test]
fn grabbing_stays_on_and_switching_it_off_drops_the_item() {
    let mut r = Rig::new();
    let grab = |on: bool| json!({"op":"button","name":"GrabLeft","value":on});
    r.ok(grab(true));
    r.expect("/input/GrabLeft", &[Int(1)]);
    r.ok(json!({"op":"blur"}));
    assert_eq!(r.state()["held"], json!(["/input/GrabLeft"]));
    r.ok(grab(false));
    r.expect("/input/GrabLeft", &[Int(0)]);
    r.expect("/input/DropLeft", &[Int(1)]);
    std::thread::sleep(Duration::from_millis(120));
    r.rt.tick();
    r.expect("/input/DropLeft", &[Int(0)]);
    assert_eq!(r.state()["held"], json!([]));
}

#[test]
fn focus_key_is_independent_configurable_and_does_not_fire_the_avatar_binding() {
    let mut r = Rig::new();
    assert_eq!(r.state()["config"]["focusKey"], "Ctrl+Shift+Q");
    for key in ["F8", "Ctrl+Alt+F7", "Alt+Digit2", "", "Ctrl+Shift+Q"] {
        r.ok(json!({"op":"settings","focusKey":key}));
        assert_eq!(Config::load(&r.path.0).unwrap().focus_key, key);
    }
    for bad in [
        "Q",
        "Shift+Q",
        "Alt+F4",
        "Ctrl+F12",
        "Ctrl+MouseLeft",
        "Ctrl+Ctrl+W",
        "Win+Q",
    ] {
        r.rejected(json!({"op":"settings","focusKey":bad}));
    }
    assert_eq!(r.state()["config"]["focusKey"], "Ctrl+Shift+Q");
    let path = "/avatar/parameters/FocusTest";
    r.ok(json!({"op":"import","value":{"version":1,"name":"Shortcut",
        "controls":[{"label":"Q","kind":"hold","key":"Q","address":path}]}}));
    r.receive(path, Bool(false));
    r.ok(json!({"op":"settings","input":true}));
    r.rt.engine.sample(true, |_| false);
    r.rt.engine
        .sample(true, |k| matches!(k, 0x10 | 0x11 | 0x51));
    r.rt.engine.sample(true, |k| k == 0x51);
    r.rt.engine.sample(true, |_| false);
    assert_eq!(r.state()["tx"], 0);
    r.rt.engine.sample(true, |k| k == 0x51);
    r.expect(path, &[Bool(true)]);
    r.rt.engine.sample(false, |_| false);
    r.expect(path, &[Bool(false)]);
}
#[test]
fn foreground_hold_works_by_default_and_does_not_grab_on_focus() {
    let mut r = Rig::new();
    r.ok(json!({"op":"import","value":value(BASIC)}));
    r.receive("/avatar/parameters/Basic/Hold", Bool(false));
    let path = "/avatar/parameters/Basic/Hold";
    r.rt.engine.sample(false, |_| panic!("wrong foreground"));
    r.rt.engine.sample(true, |_| true);
    r.rt.engine.sample(true, |_| false);
    assert_eq!(r.state()["tx"], 0);
    r.rt.engine.sample(true, |k| k == 1);
    r.expect(path, &[Bool(true)]);
    r.rt.engine.sample(true, |_| true);
    r.rt.engine.sample(false, |_| panic!("not focused"));
    r.expect(path, &[Bool(false)]);
    r.ok(json!({"op":"settings","input":false}));
    r.rt.engine.sample(true, |_| panic!("input disabled"));
    r.ok(json!({"op":"settings","input":true}));
    r.rt.engine.sample(true, |_| true);
    r.rt.engine.sample(true, |_| false);
    r.rt.engine.sample(true, |_| true);
    r.expect(path, &[Bool(true)]);
    r.ok(json!({"op":"settings","osc":false}));
    r.expect(path, &[Bool(false)]);
    assert_eq!(r.state()["receive"], 0);
    assert_eq!(r.state()["tx"], 4);
    assert!(!r.rt.engine.needs_keys());
}

#[test]
fn each_physical_key_requires_its_own_observed_boolean() {
    let mut r = Rig::new();
    r.ok(json!({"op":"settings","input":true}));
    r.ok(json!({"op":"import","value":value(LANTERN)}));
    r.ok(json!({"op":"mode","index":0,"value":"always"}));
    let light = "/avatar/parameters/Lantern/Light";
    let lift = "/avatar/parameters/Lantern/Lift";
    assert!(!r.rt.engine.needs_keys());
    assert!(r.sampled_keys().is_empty());
    r.receive(light, Bool(false));
    assert_eq!(r.sampled_keys(), [119]); // F8 only
    r.touch(1, json!(true));
    r.expect(lift, &[Bool(true)]);
    r.touch(1, json!(false));
    r.expect(lift, &[Bool(false)]);
    r.ok(json!({"op":"refresh"}));
    assert_eq!(r.sampled_keys(), [119]); // a local echo is not evidence
    r.receive(lift, Int(0));
    assert_eq!(r.sampled_keys(), [119]);
    r.receive(lift, Bool(false));
    assert_eq!(r.sampled_keys(), [1, 119]);
    r.rt.engine.sample(true, |key| key == 1);
    r.expect(lift, &[Bool(true)]);
    r.receive(lift, Int(0));
    r.expect(lift, &[Bool(false)]);
    assert_eq!(r.sampled_keys(), [119]);
    r.receive("/avatar/change", String(OTHER.into()));
    assert!(r.sampled_keys().is_empty());
    assert!(!r.rt.engine.needs_keys());
    // Pinned panel entries stay visible, but the profile requires Light.
    r.receive(lift, Bool(false));
    assert_eq!(r.state()["active"].as_array().unwrap().len(), 3);
    assert!(r.sampled_keys().is_empty());
}

#[test]
fn a_pinned_profile_does_not_read_keys_for_another_avatar() {
    let mut r = Rig::new();
    let mut profile = value(BASIC);
    profile["avatar"] = json!(AV);
    r.ok(json!({"op":"settings","input":true}));
    r.ok(json!({"op":"import","value":profile}));
    r.ok(json!({"op":"mode","index":0,"value":"always"}));
    let params = || Params::from([("Basic/Hold".into(), json!(false))]);
    r.rt.engine.discovered(9000, Some(OTHER.into()), params());
    assert!(r.sampled_keys().is_empty());
    r.rt.engine.discovered(9000, Some(AV.into()), params());
    assert_eq!(r.sampled_keys(), [1]);
    r.rt.engine.discovered(9000, Some(AV.into()), Params::new());
    assert!(r.sampled_keys().is_empty());
    r.rt.engine.disconnected();
    assert!(r.sampled_keys().is_empty());
}

#[test]
fn panel_toggle_sets_an_absolute_value_even_with_late_feedback() {
    let mut r = Rig::new();
    r.ok(json!({"op":"import","value":value(LANTERN)}));
    r.receive("/avatar/parameters/Lantern/Light", Bool(false));
    let g = r.state()["generation"].clone();
    for target in [true, false, true] {
        r.ok(json!({"op":"toggle","index":0,"generation":g,"value":target}));
        r.expect("/avatar/parameters/Lantern/Light", &[Bool(target)]);
        // Delayed feedback from the preceding click must not invert the next request.
        r.receive("/avatar/parameters/Lantern/Light", Bool(!target));
    }
    for (index, generation, value) in [
        (1, g.clone(), json!(true)),
        (0, g, json!(1)),
        (0, json!(-1), json!(false)),
    ] {
        assert!(
            r.rt.engine
                .dispatch(
                    &json!({"op":"toggle","index":index,"generation":generation,"value":value})
                )
                .is_err()
        );
    }
    assert_eq!(r.state()["tx"], 3);
}

#[test]
fn toggle_key_and_slider_settings_reset_on_pause() {
    let mut r = Rig::new();
    r.ok(json!({"op":"import","value":value(LANTERN)}));
    r.ok(json!({"op":"settings","input":true}));
    r.receive("/avatar/parameters/Lantern/Light", Bool(false));
    for expected in [true, false] {
        r.rt.engine.sample(true, |_| false);
        r.rt.engine.sample(true, |k| k == 119);
        r.rt.engine.sample(true, |k| k == 119);
        r.expect("/avatar/parameters/Lantern/Light", &[Bool(expected)])
    }
    r.ok(json!({"op":"axis","name":"Vertical","value":2}));
    r.expect("/input/Vertical", &[Float(1.)]);
    r.ok(json!({"op":"pause","value":true}));
    r.expect("/input/Vertical", &[Float(0.)]);
    assert!(
        r.rt.engine
            .dispatch(&json!({"op":"button","name":"Jump","value":true}))
            .is_err()
    );
    assert_eq!(r.state()["tx"], 4);
}

#[test]
fn tracker_and_chat_types_and_monitor_redaction() {
    let mut r = Rig::new();
    r.ok(json!({"op":"direct","name":"/tracking/eye/CenterVecFull","value":[1,2,3]}));
    r.expect(
        "/tracking/eye/CenterVecFull",
        &[Float(1.), Float(2.), Float(3.)],
    );
    // A direction is sent with a length of one.
    r.ok(json!({"op":"direct","name":"/tracking/eye/CenterVec","value":[3,0,4]}));
    r.expect(
        "/tracking/eye/CenterVec",
        &[Float(0.6), Float(0.), Float(0.8)],
    );
    let zero = json!({"op":"direct","name":"/tracking/eye/CenterVec","value":[0,0,0]});
    assert!(r.rt.engine.dispatch(&zero).is_err());
    r.ok(json!({"op":"chat","value":"秘密"}));
    r.expect(
        "/chatbox/input",
        &[String("秘密".into()), Bool(false), Bool(false)],
    );
    assert!(!r.state()["log"].to_string().contains("秘密"));
    assert!(
        r.rt.engine
            .dispatch(&json!({"op":"chat","value":"again"}))
            .is_err()
    );
    assert!(
        direct(
            "/tracking/trackers/9/position",
            &[json!(1), json!(2), json!(3)]
        )
        .is_err()
    );
}

#[test]
fn manifest_key_names_and_raw_codes_agree() {
    let keys: Vec<_> = include_str!("../../src/model/virtual-keys.txt")
        .split_ascii_whitespace()
        .collect();
    assert_eq!(keys.len(), 256);
    for code in 1..=254u16 {
        assert_eq!(key_code(keys[usize::from(code)]), Some(code));
        assert_eq!(key_code(&format!("VK_{code:02X}")), Some(code));
    }
    for key in [
        "-", "VK_00", "VK_FF", "VK_+1", "VK_100", "VK_e2", "F25", "Digit10",
    ] {
        assert_eq!(key_code(key), None);
    }
}

#[test]
fn keyboard_holds_release_on_focus_loss() {
    for (key, code) in [
        ("Q", b'Q'),
        ("E", b'E'),
        ("Digit1", b'1'),
        ("Digit2", b'2'),
        ("Digit3", b'3'),
        ("Digit4", b'4'),
        ("V", b'V'),
        ("Numpad0", 0x60),
        ("F24", 0x87),
        ("ControlRight", 0xA3),
        ("VK_E2", 0xE2),
        ("Alt", 0x12),
    ] {
        let mut r = Rig::new();
        let path = "/avatar/parameters/TestKey";
        let profile = json!({"version":1, "name":"Keys","controls":[
            {"label":"Hold","kind":"hold","key":key,"address":path}
        ]});
        r.path.export(AV, &[profile]);
        r.ok(json!({"op":"settings","input":true}));
        r.receive("/avatar/change", String(AV.into()));
        assert!(r.sampled_keys().is_empty());
        r.receive(path, Bool(false));
        assert_eq!(r.sampled_keys(), [u16::from(code)]);
        r.rt.engine.sample(true, |k| k == u16::from(code));
        r.expect(path, &[Bool(true)]);
        r.rt.engine.sample(false, |_| false);
        r.expect(path, &[Bool(false)]);
    }
}

#[test]
fn switching_eye_modes_restores_only_the_selected_gaze_and_keeps_blinking() {
    let mut r = Rig::new();
    let both = "/tracking/eye/CenterPitchYawDist";
    let each = FACE;
    let lids = "/tracking/eye/EyesClosedAmount";
    let combined = [Float(-11.), Float(20.), Float(1.5)];
    // 5° down and 10° right for the left eye, 4° up and 15° left for the right.
    let mut keys = vec![0; 102];
    for (key, value) in [(1, 85), (2, 23), (5, 57), (7, 28), (8, 64), (9, 255)] {
        keys[key] = value;
    }
    let separate = [Blob(keys)];
    let neutral = [Blob(vec![0; 102])];
    let mode = |each| json!({"op":"gazeMode","value":each});
    r.ok(mode(true));
    assert_eq!(r.state()["gaze"], false);
    r.ok(json!({"op":"direct","name":lids,"value":[0.25]}));
    r.expect(lids, &[Float(0.25)]);
    r.ok(mode(false));
    // Changing modes with only the eyelids set leaves automatic gaze alone.
    assert_eq!(r.state()["tx"], 1);
    r.ok(json!({"op":"direct","name":both,"value":[-11,20,1.5]}));
    r.expect(both, &combined);
    r.ok(mode(true));
    r.expect(each, &neutral);
    r.ok(json!({"op":"direct","name":each,"value":[5,10,-4,-15,1,0.25]}));
    r.expect(each, &separate);
    for (individual, path, args) in [(false, both, &combined[..]), (true, each, &separate[..])] {
        r.ok(mode(individual));
        if !individual {
            // Leaving separate eyes opens a winking eye first.
            r.expect(each, &neutral);
        }
        r.expect(path, args);
        std::thread::sleep(Duration::from_millis(110));
        r.rt.engine.tick();
        r.expect(path, args);
        // The shared eyelids don't fight the separate ones.
        if !individual {
            r.expect(lids, &[Float(0.25)]);
        }
    }
    r.ok(json!({"op":"gazeReset"}));
    r.expect(each, &neutral);
    r.expect(lids, &[Float(0.)]);
    r.ok(mode(false));
    assert_eq!(r.state()["gaze"], false);
    r.ok(json!({"op":"direct","name":each,"value":[5,10,-4,-15,1,0.25]}));
    r.expect(each, &separate);
    r.ok(mode(false));
    r.expect(each, &neutral);
    r.expect(both, &[Float(0.), Float(0.), Float(1.)]);
    r.ok(mode(true));
    r.expect(each, &separate);
    for value in [json!([0, 0, 0, 0, 2, 0]), json!([0, 0, 0, 0])] {
        r.rejected(json!({"op":"direct","name":each,"value":value}));
    }
}

#[test]
fn a_gaze_stays_set_until_it_is_reset() {
    let mut r = Rig::new();
    let (angles, target, lids) = (
        "/tracking/eye/CenterPitchYaw",
        "/tracking/eye/CenterVecFull",
        "/tracking/eye/EyesClosedAmount",
    );
    let wait = || std::thread::sleep(Duration::from_millis(110));
    assert_eq!(r.state()["gaze"], false);
    r.ok(json!({"op":"direct","name":angles,"value":[5,10]}));
    r.expect(angles, &[Float(5.), Float(10.)]);
    // VRChat reads one gaze address at a time. The eyelids are separate.
    r.ok(json!({"op":"direct","name":target,"value":[1,2,3]}));
    r.expect(target, &[Float(1.), Float(2.), Float(3.)]);
    r.ok(json!({"op":"direct","name":lids,"value":[0.5]}));
    r.expect(lids, &[Float(0.5)]);
    let tx = r.state()["tx"].clone();
    for _ in 0..2 {
        wait();
        r.rt.engine.tick();
        r.expect(target, &[Float(1.), Float(2.), Float(3.)]);
        r.expect(lids, &[Float(0.5)]);
    }
    assert_eq!(r.state()["tx"], tx);
    assert_eq!(r.state()["gaze"], true);
    // Leaving the window for the game keeps it.
    r.ok(json!({"op":"blur"}));
    assert_eq!(r.state()["gaze"], true);
    r.ok(json!({"op":"gazeReset"}));
    r.expect(target, &[Float(0.), Float(0.), Float(1.)]);
    r.expect(lids, &[Float(0.)]);
    assert_eq!(r.state()["gaze"], false);
    wait();
    r.rt.engine.tick();
    // Nothing repeats after a reset: the next message is the new one.
    r.ok(json!({"op":"direct","name":angles,"value":[1,2]}));
    r.expect(angles, &[Float(1.), Float(2.)]);
    r.ok(json!({"op":"pause","value":true}));
    r.expect(angles, &[Float(0.), Float(0.)]);
    assert_eq!(r.state()["gaze"], false);
}
