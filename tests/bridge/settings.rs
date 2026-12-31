//! Saved settings, migration, appearance, startup and VRChat profiles.
use super::*;

#[test]
fn installer_changes_only_the_language() {
    let root = Dir::new();
    let path = root.0.join("settings.json");
    for code in Config::LANGUAGES {
        Config::set_language(&root.0, code).unwrap();
        assert_eq!(Config::load(&root.0).unwrap().locale, code);
    }
    Config::set_language(&root.0, "ja").unwrap();
    let config = Config::load(&root.0).unwrap();
    assert_eq!(config.locale, "ja");
    assert!(config.osc && config.input);
    let mut settings = json!({"locale":"ja","hotReload":true,"otherVersion":{"keys":[1,2]}});
    fs::write(&path, settings.to_string()).unwrap();
    Config::set_language(&root.0, "en").unwrap();
    settings["locale"] = json!("en");
    assert_eq!(value(&fs::read_to_string(&path).unwrap()), settings);
    assert!(Config::set_language(&root.0, "xx").is_err());
    fs::write(&path, "{broken").unwrap();
    assert!(Config::set_language(&root.0, "ja").is_err());
    assert_eq!(fs::read_to_string(&path).unwrap(), "{broken");
}

#[test]
fn reinstall_preserves_windows_and_leaves_settings_readable_by_0_0_18() {
    let root = Dir::new();
    let slot = root.0.join("Windows/2");
    let old = json!({
        "locale": "ja", "osc": false, "hotReload": true,
        "keyOverrides": {"hand": "F8"},
        "launchProfiles": [{"id":0},{"id":2}], "activeProfile":2,
        "profileSettings": {"0":{"input":false}},
        "sidebar": {"width": 200, "widths": {"pose": 420}}
    });
    let mut inline = old.clone();
    inline["pageWindows"] = json!(["pose", "objects"]);
    inline["windowPlaces"] = json!({"pose":{"x":-20,"y":10,"width":560,"height":410,"sized":true}});
    inline["sidebar"]["widths"]["objects"] = json!(340);
    write_json(&root.0, "settings.json", &inline, MAX_FILE).unwrap();
    write_json(&slot, "settings.json", &inline, MAX_FILE).unwrap();
    let before = Config::load(&root.0).unwrap();
    for _ in 0..2 {
        Config::migrate_page_windows(&root.0).unwrap();
        for dir in [&root.0, &slot] {
            let disk = value(&fs::read_to_string(dir.join("settings.json")).unwrap());
            assert_eq!(disk, old);
            let restored = Config::load(dir).unwrap();
            assert_eq!(json!(restored), json!(before));
        }
    }
    // An old version can change preferences without erasing the newer layout.
    Config::set_language(&root.0, "en").unwrap();
    let mut config = Config::load(&root.0).unwrap();
    assert_eq!(config.locale, "en");
    assert_eq!(config.page_windows, ["pose", "objects"]);
    assert_eq!(config.window_places["pose"].x, -20);
    config.activate(0).unwrap();
    assert!(!config.input);
    config.page_windows.clear();
    config.save(&root.0).unwrap();
    let reopened = Config::load(&root.0).unwrap();
    assert!(reopened.page_windows.is_empty());
    assert_eq!(reopened.window_places["pose"].width, 560);
    let disk = value(&fs::read_to_string(root.0.join("settings.json")).unwrap());
    assert!(disk.get("pageWindows").is_none() && disk.get("windowPlaces").is_none());
    assert!(disk["sidebar"]["widths"].get("objects").is_none());
}

#[test]
fn migrating_empty_layouts_does_not_reset_or_create_settings() {
    let root = Dir::new();
    let settings = root.0.join("settings.json");
    Config::migrate_page_windows(&root.0).unwrap();
    assert!(!settings.exists());
    fs::write(
        &settings,
        r#"{"locale":"ja","pageWindows":[],"windowPlaces":{}}"#,
    )
    .unwrap();
    Config::migrate_page_windows(&root.0).unwrap();
    assert_eq!(
        value(&fs::read_to_string(&settings).unwrap()),
        json!({"locale":"ja"})
    );
    assert!(!root.0.join("page-windows.json").exists());
    Config::default().save(&root.0).unwrap();
    let saved = value(&fs::read_to_string(&settings).unwrap());
    assert!(saved.get("pageWindows").is_none() && saved.get("windowPlaces").is_none());
    assert_eq!(
        json!(Config::load(&root.0).unwrap())["pageWindows"],
        json!([])
    );
    fs::write(&settings, "{broken").unwrap();
    assert!(Config::migrate_page_windows(&root.0).is_err());
    assert_eq!(fs::read_to_string(&settings).unwrap(), "{broken");
}

#[test]
fn layout_write_failure_keeps_the_original_settings() {
    let root = Dir::new();
    let file = root.0.join("settings.json");
    let text = r#"{"pageWindows":["camera"],"windowPlaces":{},"locale":"en"}"#;
    fs::write(&file, text).unwrap();
    fs::create_dir(root.0.join("page-windows.json")).unwrap();
    assert!(Config::migrate_page_windows(&root.0).is_err());
    assert_eq!(fs::read_to_string(&file).unwrap(), text);
}

#[test]
fn profile_links_isolate_input_and_release_all_before_switching() {
    // Reserve two unused loopback port pairs away from the live game.
    let mut pairs = (6500..8500).filter_map(|id| {
        let (tx, rx) = LaunchProfile::ports(id);
        let game = UdpSocket::bind((LOCAL, tx)).ok()?;
        UdpSocket::bind((LOCAL, rx)).ok()?;
        game.set_read_timeout(Some(Duration::from_millis(200)))
            .unwrap();
        Some((id, game))
    });
    let (a, first) = pairs.next().unwrap();
    let (b, second) = pairs.next().unwrap();
    let root = Dir::new();
    let mut app = Runtime::new(root.0.clone(), false).unwrap();
    let settings = json!({"op":"settings","launchProfiles":[{"id":a,"name":"A"},{"id":b,"name":"B","desktop":true}],"activeProfile":a});
    assert!(app.request(&settings)["error"].is_null());
    let saved = Config::load(&root.0).unwrap();
    assert_eq!(saved.active_profile, a);
    let (tx, rx) = LaunchProfile::ports(b);
    assert_eq!(
        saved.launch_profiles[1].arguments(),
        [
            format!("--profile={b}"),
            format!("--osc={tx}:127.0.0.1:{rx}"),
            "--no-vr".to_string()
        ]
    );
    for invalid in [
        json!({"activeProfile":[a]}),
        json!({"activeProfile":0}),
        json!({"launchProfiles":[{"id":65535}]}),
        json!({"launchProfiles":[]}),
        json!({"launchProfiles":[{"id":0,"executable":"test"}]}),
        json!({"launchProfiles":[{"id":1},{"id":1}]}),
    ] {
        let mut req = invalid;
        req["op"] = json!("settings");
        assert!(app.request(&req)["error"].is_string());
    }
    transmit(
        &first,
        LaunchProfile::ports(a).1,
        "/avatar/change",
        vec![String(AV.into())],
    )
    .unwrap();
    app.tick();
    let s = app.request(&json!({"op":"state"}));
    assert_eq!(s["data"]["connectedProfiles"], json!([a]));
    assert_eq!(s["data"]["avatar"], AV);
    let expect = |game: &UdpSocket, n| {
        let mut buf = [0; 256];
        let (len, _) = game.recv_from(&mut buf).unwrap();
        let m = decode(&buf[..len]).unwrap().remove(0);
        assert_eq!(m.addr, "/input/Jump");
        assert_eq!(m.args, vec![Int(n)]);
    };
    let jump = json!({"op":"button","name":"Jump","value":true});
    assert!(app.request(&jump)["error"].is_null());
    expect(&first, 1);
    assert!(second.recv_from(&mut [0; 256]).is_err());
    app.request(&json!({"op":"settings","activeProfile":b}));
    expect(&first, 0);
    assert_eq!(
        app.request(&json!({"op":"state"}))["data"]["sourceProfile"],
        b
    );
    assert_eq!(app.engine.receive_port(), rx);
    transmit(&second, rx, "/avatar/change", vec![String(OTHER.into())]).unwrap();
    app.tick();
    let s = app.request(&json!({"op":"state"}));
    assert_eq!(s["data"]["avatar"], OTHER);
    assert_eq!(s["data"]["connectedProfiles"], json!([b]));
    assert!(app.request(&jump)["error"].is_null());
    expect(&second, 1);
    app.request(&json!({"op":"settings","osc":false}));
    expect(&second, 0);
    assert!(first.recv_from(&mut [0; 256]).is_err());
    assert_eq!(app.engine.receive_port(), 0);
}

#[test]
fn each_profile_keeps_its_own_settings() {
    let root = Dir::new();
    let mut app = Runtime::new(root.0.clone(), false).unwrap();
    let mut ok = |v: Value| assert!(app.request(&v)["error"].is_null(), "{v}");
    let load = || Config::load(&root.0).unwrap();
    let theme = |name: &str| json!({"op":"appearance","key":"palette","value":name});
    let presets = |list: Value| json!({"op":"statusPresets","value":list});
    ok(theme("neon"));
    ok(presets(json!([{"status":"busy","message":"A"}])));
    ok(json!({"op":"settings","launchProfiles":[{"id":0},{"id":3}],"activeProfile":3}));
    // The first use starts from the current settings.
    assert_eq!(json!(load().appearance.palette), "neon");
    ok(theme("mono"));
    ok(presets(json!([])));
    ok(json!({"op":"settings","input":false,"locale":"en"}));
    ok(json!({"op":"settings","activeProfile":0}));
    let zero = load();
    assert_eq!(json!(zero.appearance.palette), "neon");
    assert_eq!(zero.status_presets.len(), 1);
    assert!(zero.input);
    // The language belongs to the window.
    assert_eq!(zero.locale, "en");
    // A new number keeps the settings. A removed profile leaves none behind.
    ok(json!({"op":"settings","launchProfiles":[{"id":0},{"id":5}]}));
    ok(json!({"op":"settings","activeProfile":5}));
    assert_eq!(json!(load().appearance.palette), "mono");
    assert!(!load().input);
    ok(json!({"op":"settings","launchProfiles":[{"id":0}]}));
    assert_eq!(json!(load().appearance.palette), "neon");
    let text = fs::read_to_string(root.0.join("settings.json")).unwrap();
    assert!(!text.contains("profileSettings"));
}

#[test]
fn several_old_destinations_become_one_and_old_panels_are_dropped() {
    let root = Dir::new();
    let old =
        json!({"launchProfiles":[{"id":0},{"id":3}],"oscTargets":[3,0],"panels":["worlds","deck"]});
    fs::write(root.0.join("settings.json"), old.to_string()).unwrap();
    assert_eq!(Config::load(&root.0).unwrap().active_profile, 3);
    let mut app = Runtime::new(root.0.clone(), false).unwrap();
    app.request(&json!({"op":"settings","input":true}));
    let text = fs::read_to_string(root.0.join("settings.json")).unwrap();
    assert!(!text.contains("panels"));
    assert_eq!(Config::load(&root.0).unwrap().active_profile, 3);
    // Removing the profile in use disconnects instead of controlling another.
    app.request(&json!({"op":"settings","launchProfiles":[{"id":0}]}));
    let saved = Config::load(&root.0).unwrap();
    assert_eq!((saved.active_profile, saved.osc), (0, false));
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
    assert_eq!(Appearance::default().effects, Effect::None);
    app.request(&json!({"op":"settings","locale":"ja","startupHeadless":true}));
    for (key, choice) in [
        ("theme", "dark"),
        ("palette", "neon"),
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
            palette: Palette::Neon,
            accent: "#ab198f".into(),
            style: Style::Round,
            effects: Effect::LiquidGlass
        }
    );
    assert_eq!(saved.locale, "ja");
    assert!(saved.startup_headless);
    let mut app = Runtime::new(root.0.clone(), true).unwrap();
    let reply = app.request(&json!({"op":"appearance","key":"accent","value":"gaming"}));
    assert!(reply["error"].is_null());
    assert_eq!(Config::load(&root.0).unwrap().appearance.accent, "gaming");
    let reply = app.request(&json!({"op":"appearance","key":"accent","value":""}));
    assert!(reply["error"].is_null());
    let reset = Config::load(&root.0).unwrap().appearance;
    assert!(reset.accent.is_empty());
    assert_eq!(reset.palette, Palette::Neon);
}

#[test]
fn appearance_reads_the_former_colors_key() {
    let saved: Appearance = serde_json::from_value(json!({"colors":"neon"})).unwrap();
    assert_eq!(saved.palette, Palette::Neon);
    let written = serde_json::to_value(&saved).unwrap();
    assert_eq!(written["palette"], "neon");
    assert!(written.get("colors").is_none());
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
