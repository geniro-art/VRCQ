use rosc::OscType::{self, *};
use serde_json::{Value, json};
use std::{
    fs,
    net::UdpSocket,
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
    time::Duration,
};
use vrcq::{model::*, runtime::Runtime, wire::*};

const AV: &str = "avtr_00000000-0000-4000-8000-000000000001";
const OTHER: &str = "avtr_00000000-0000-4000-8000-000000000002";
const BLOOM: &str = include_str!("../examples/Bloom.vrcq.json");
const LANTERN: &str = include_str!("../examples/Lantern.vrcq.json");
const EMOTES: &str = include_str!("../examples/Unity/VRCQ Emotes.vrcq.json");

struct Dir(PathBuf);
impl Dir {
    fn new() -> Self {
        static N: AtomicU64 = AtomicU64::new(0);
        let p = std::env::temp_dir().join(format!(
            "vrcq-test-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::SeqCst)
        ));
        fs::create_dir(&p).unwrap();
        Self(p)
    }
    fn export(&self, id: &str, manifests: &[Value]) {
        write_json(
            &self.0.join("Avatars"),
            &format!("{id}.json"),
            &json!({"version":1,"avatar":id,"manifests":manifests}),
            MAX_FILE,
        )
        .unwrap();
    }
    fn preset(&self, name: &str, manifest: Value) {
        write_json(
            &self.0.join("Manifests"),
            &format!("{name}.vrcq.json"),
            &manifest,
            MAX_FILE,
        )
        .unwrap();
    }
}
impl Drop for Dir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn value(s: &str) -> Value {
    serde_json::from_str(s).unwrap()
}
struct Rig {
    rt: Runtime,
    peer: UdpSocket,
    path: Dir,
}
impl Rig {
    fn new() -> Self {
        let path = Dir::new();
        let rt = Runtime::new(path.0.clone(), true).unwrap();
        let peer = UdpSocket::bind((LOCAL, 0)).unwrap();
        peer.set_read_timeout(Some(Duration::from_millis(500)))
            .unwrap();
        let mut r = Self { rt, peer, path };
        r.ok(json!({"op":"settings","port":r.peer.local_addr().unwrap().port(),"osc":true}));
        r
    }
    fn ok(&mut self, v: Value) -> Value {
        let r = self.rt.request(&v);
        assert!(r["error"].is_null(), "{r}");
        r["data"].clone()
    }
    fn state(&mut self) -> Value {
        self.ok(json!({"op":"state","monitor":true}))
    }
    fn sampled_keys(&mut self) -> Vec<u16> {
        let mut keys = Vec::new();
        self.rt.engine.sample(true, |key| {
            keys.push(key);
            false
        });
        keys.sort_unstable();
        keys
    }
    fn receive(&mut self, addr: &str, arg: OscType) {
        transmit(&self.peer, self.rt.engine.receive_port(), addr, vec![arg]).unwrap();
        let start = std::time::Instant::now();
        let rx = self.state()["rx"].clone();
        while rx == self.state()["rx"] {
            self.rt.tick();
            assert!(start.elapsed() < Duration::from_secs(1))
        }
    }
    fn expect(&self, path: &str, expected: &[OscType]) {
        let mut data = [0u8; 4096];
        let (n, _) = self.peer.recv_from(&mut data).unwrap();
        let m = decode(&data[..n]).unwrap().remove(0);
        assert_eq!(path, m.addr);
        assert_eq!(expected, m.args);
    }
    fn touch(&mut self, i: usize, v: Value) {
        let g = self.state()["generation"].clone();
        self.ok(json!({"op":"touch","generation":g,"index":i,"value":v}));
    }
}
#[test]
fn osc_listens_by_default_and_remembers_an_explicit_opt_out() {
    let root = Dir::new();
    let mut r = Runtime::new(root.0.clone(), false).unwrap();
    r.tick();
    assert!(r.engine.wants_osc());
    assert_ne!(r.engine.receive_port(), 0);
    assert!(!r.engine.needs_keys());
    assert_eq!(r.request(&json!({"op":"state"}))["data"]["tx"], 0);
    assert_eq!(fs::read_dir(&root.0).unwrap().count(), 0);
    r.request(&json!({"op":"settings","osc":false}));
    assert_eq!(r.engine.receive_port(), 0);
    let mut r = Runtime::new(root.0.clone(), false).unwrap();
    r.tick();
    assert!(!r.engine.wants_osc());
    assert_eq!(r.engine.receive_port(), 0);
    assert!(
        r.engine
            .dispatch(&json!({"op":"chat","value":"test"}))
            .is_err()
    );
    assert!(!r.engine.needs_keys());
}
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
fn foreground_hold_is_opt_in_and_does_not_grab_on_focus() {
    let mut r = Rig::new();
    r.ok(json!({"op":"import","value":value(BLOOM)}));
    r.receive("/avatar/parameters/LastnoteBloomMouseDown", Bool(false));
    let path = "/avatar/parameters/LastnoteBloomMouseDown";
    r.rt.engine.sample(true, |_| panic!("no input access"));
    r.ok(json!({"op":"settings","input":true}));
    r.rt.engine.sample(false, |_| panic!("wrong foreground"));
    r.rt.engine.sample(true, |_| true);
    r.rt.engine.sample(true, |_| false);
    assert_eq!(r.state()["tx"], 0);
    r.rt.engine.sample(true, |k| k == 1);
    r.expect(path, &[Bool(true)]);
    r.rt.engine.sample(true, |_| true);
    r.rt.engine.sample(false, |_| panic!("not focused"));
    r.expect(path, &[Bool(false)]);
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
    let mut profile = value(BLOOM);
    profile["avatar"] = json!(AV);
    r.ok(json!({"op":"settings","input":true}));
    r.ok(json!({"op":"import","value":profile}));
    r.ok(json!({"op":"mode","index":0,"value":"always"}));
    let params = || Params::from([("LastnoteBloomMouseDown".into(), json!(false))]);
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
fn tracker_and_chat_types_and_monitor_redaction() {
    let mut r = Rig::new();
    r.ok(json!({"op":"direct","name":"/tracking/eye/CenterVecFull","value":[1,2,3]}));
    r.expect(
        "/tracking/eye/CenterVecFull",
        &[Float(1.), Float(2.), Float(3.)],
    );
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
fn migrate_legacy_dark_and_unity_preferences() {
    for (dark, expected) in [(true, ThemeMode::Dark), (false, ThemeMode::Light)] {
        let root = Dir::new();
        write_json(
            &root.0,
            "settings.json",
            &json!({"unity":!dark,"dark":dark,"locale":"en","input":false}),
            MAX_FILE,
        )
        .unwrap();
        let config = Config::load(&root.0).unwrap();
        assert!(config.presets && !config.input && config.osc);
        assert_eq!(config.appearance.theme, expected);
        config.save(&root.0).unwrap();
        let saved = value(&fs::read_to_string(root.0.join("settings.json")).unwrap());
        assert!(saved.get("unity").is_none() && saved.get("dark").is_none());
        assert_eq!(Config::load(&root.0).unwrap().appearance.theme, expected);
    }
}

#[test]
fn appearance_is_validated_and_persists_across_restarts() {
    let root = Dir::new();
    let mut app = Runtime::new(root.0.clone(), true).unwrap();
    assert_eq!(app.engine.appearance(), Appearance::default());
    app.request(&json!({"op":"settings","locale":"ja","startupHeadless":true}));
    for (key, choice) in [
        ("theme", "dark"),
        ("colors", "neon"),
        ("accent", "#AB198F"),
        ("style", "round"),
        ("effects", "liquid-glass"),
    ] {
        let reply = app.request(&json!({"op":"appearance","key":key,"value":choice}));
        assert!(reply["error"].is_null());
        let rejected = app.request(&json!({"op":"appearance","key":key,"value":"invalid"}));
        assert!(rejected["error"].is_string());
    }
    drop(app);
    let saved = Config::load(&root.0).unwrap();
    assert_eq!(
        saved.appearance,
        Appearance {
            theme: ThemeMode::Dark,
            colors: Palette::Neon,
            accent: "#ab198f".into(),
            style: Style::Round,
            effects: Effect::LiquidGlass
        }
    );
    assert_eq!(saved.locale, "ja");
    assert!(saved.startup_headless);
    let mut app = Runtime::new(root.0.clone(), true).unwrap();
    let reply = app.request(&json!({"op":"appearance","key":"accent","value":""}));
    assert!(reply["error"].is_null());
    let reset = Config::load(&root.0).unwrap().appearance;
    assert!(reset.accent.is_empty());
    assert_eq!(reset.colors, Palette::Neon);
}

#[test]
fn appearance_preserves_held_controls() {
    let mut r = Rig::new();
    r.path.export(AV, &[value(LANTERN)]);
    r.receive("/avatar/change", String(AV.into()));
    r.touch(1, json!(true));
    r.expect("/avatar/parameters/Lantern/Lift", &[Bool(true)]);
    let before = r.state()["tx"].clone();
    r.ok(json!({"op":"appearance","key":"theme","value":"dark"}));
    assert_eq!(r.state()["tx"], before);
    r.touch(1, json!(false));
    r.expect("/avatar/parameters/Lantern/Lift", &[Bool(false)]);
}

#[test]
fn startup_display_mode_persists_without_enabling_startup_or_changing_osc() {
    let root = Dir::new();
    for headless in [true, false] {
        let mut app = Runtime::new(root.0.clone(), true).unwrap();
        let reply = app.request(&json!({"op":"settings","startupHeadless":headless}));
        assert!(reply["error"].is_null());
        drop(app);

        let mut reopened = Runtime::new(root.0.clone(), true).unwrap();
        assert_eq!(reopened.engine.startup_headless(), headless);
        let state = reopened.request(&json!({"op":"state"}));
        assert_eq!(state["data"]["config"]["startupHeadless"], headless);
        assert_eq!(state["data"]["startup"], false);
        assert_eq!(state["data"]["unityStartup"], false);
        assert!(reopened.engine.wants_osc());
    }
}

#[test]
fn automatic_launch_selects_each_window_mode_and_migrates_the_shared_setting() {
    let root = Dir::new();
    write_json(
        &root.0,
        "settings.json",
        &json!({"startupHeadless":true}),
        MAX_FILE,
    )
    .unwrap();
    let mut app = Runtime::new(root.0.clone(), true).unwrap();
    assert!(app.engine.startup_headless() && app.engine.unity_startup_headless());
    let select = |target, mode| json!({"op":"startup","target":target,"mode":mode});
    let reply = app.request(&select("vrchat", "ui"));
    assert!(reply["error"].is_null());
    assert!(!app.engine.startup_headless() && app.engine.unity_startup_headless());
    let reply = app.request(&select("unity", "background"));
    assert!(reply["error"].is_null());
    assert_eq!(
        app.request(&json!({"op":"state"}))["data"]["startupModes"],
        json!({"unity":"background","vrchat":"ui"})
    );
    app.engine
        .set_startup(&select("unity", "ui"), |_, _| {
            panic!("display mode re-registered the watcher")
        })
        .unwrap();
    app.request(&select("vrchat", "background"));
    assert!(app.engine.startup_headless() && !app.engine.unity_startup_headless());
    app.request(&select("unity", "off"));
    let failure = app
        .engine
        .set_startup(&select("unity", "background"), |vrchat, unity| {
            assert!(vrchat && unity);
            Err("registration failed".into())
        });
    assert_eq!(failure.unwrap_err(), "registration failed");
    assert!(!app.engine.unity_startup && app.engine.startup);
    drop(app);
    let reopened = Runtime::new(root.0.clone(), true).unwrap();
    assert!(reopened.engine.startup_headless() && !reopened.engine.unity_startup_headless());
}

#[test]
fn old_osc_enabled_profiles_do_not_opt_into_multicast() {
    let root = Dir::new();
    write_json(
        &root.0,
        "settings.json",
        &json!({"osc":true,"input":true,"mdns":true}),
        MAX_FILE,
    )
    .unwrap();
    let mut rt = Runtime::new(root.0.clone(), true).unwrap();
    assert!(rt.engine.wants_osc());
    let reply = rt.request(&json!({"op":"settings","osc":false}));
    assert!(reply["error"].is_null());
    let config = Config::load(&root.0).unwrap();
    assert!(config.input && !config.osc);
    assert!(serde_json::to_value(config).unwrap().get("mdns").is_none());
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

const DESKTOP: &str = "/avatar/parameters/LR_Desktop";
const WEAPON: &str = "/avatar/parameters/LR_Weapon";
const LONGRUN: &str = include_str!("../examples/Longrun.vrcq.json");
const LEGACY: &str = include_str!("fixtures/Longrun.vrcq.json");
const BINDINGS: &str = include_str!("fixtures/Longrun.bindings.json");

fn desktop_rig(unity: bool) -> Rig {
    let mut r = Rig::new();
    r.path.preset("Longrun", value(LONGRUN));
    if unity {
        r.path.export(AV, &[value(LONGRUN)]);
    }
    r.ok(json!({"op":"settings","input":true}));
    r.receive("/avatar/change", String(AV.into()));
    r.receive(DESKTOP, Int(0));
    r.receive(WEAPON, Int(0));
    r
}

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
        assert_eq!(rows.as_array().unwrap().len(), 9);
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
    assert_eq!(rows.as_array().unwrap().len(), 9);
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
fn keyboard_holds_release_on_focus_loss() {
    for (key, code) in [
        ("Q", b'Q'),
        ("E", b'E'),
        ("Digit1", b'1'),
        ("Digit2", b'2'),
        ("Digit3", b'3'),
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
