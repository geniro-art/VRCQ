//! The Unity Expression Menu: decoding, visibility, gates and artwork.
use super::*;

#[test]
fn embedded_menu_and_presets_follow_the_live_avatar_without_local_exports() {
    let mut r = Rig::new();
    let port = r.peer.local_addr().unwrap().port();
    let doc =
        json!({"version":1,"avatar":AV,"manifests":[value(LANTERN)],"expressions":menu_fixture()});
    let parts = manifest_parts(doc.clone());
    assert!(parts.len() > 1);
    let discover = |r: &mut Rig, id: &str, manifest| {
        r.rt.engine.discovered_tree(
            port,
            Some(id.into()),
            [("Expression".into(), json!(0))].into(),
            vrcq::query::Access {
                manifest,
                writable: ["Expression".into()].into(),
                ..Default::default()
            },
        );
    };
    discover(&mut r, AV, parts.clone());
    assert_eq!(r.state()["unity"], json!(["Lantern"]));
    assert_eq!(r.menu()["levels"][0][0]["label"], "表情");
    assert_eq!(r.menu()["icons"]["0"], doc["expressions"]["icons"][0]);
    r.click(&[0]);
    assert_eq!(r.menu()["icons"]["1"], doc["expressions"]["icons"][1]);
    discover(&mut r, AV, parts.clone());
    assert_eq!(r.menu()["levels"][0][0]["open"], true);
    assert!(!r.path.0.join("Expressions").exists());
    assert!(!r.path.0.join("Avatars").exists());
    r.path.export(AV, &[value(EMOTES)]);
    r.menu_file(menu_fixture());
    r.ok(json!({"op":"refresh"}));
    assert_eq!(r.state()["unity"], json!(["Lantern"]));
    // An avatar with more artwork than the former limit of 256 fragments.
    let mut large = doc.clone();
    let noise: Vec<_> = (0..4u32)
        .map(|n| {
            let mut x = n + 1;
            let shapes = (0..3000)
                .map(|_| {
                    x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                    format!("h{}", x >> 8)
                })
                .collect::<std::string::String>();
            use base64::{Engine as _, engine::general_purpose::STANDARD};
            STANDARD.encode(format!(
                "<svg xmlns='http://www.w3.org/2000/svg'><path d='M0 0{}'/></svg>",
                &shapes[..20_000]
            ))
        })
        .collect();
    large["expressions"]["icons"]
        .as_array_mut()
        .unwrap()
        .extend(noise.into_iter().map(|s| json!(s)));
    let large = manifest_parts(large);
    assert!(large.len() > 256, "{}", large.len());
    discover(&mut r, AV, large);
    assert_eq!(r.menu()["levels"][0][0]["label"], "表情");
    assert_eq!(r.state()["unity"], json!(["Lantern"]));
    let mut updated = doc.clone();
    updated["expressions"]["menus"][0][0]["label"] = json!("変更");
    updated["manifests"] = json!([]);
    discover(&mut r, AV, manifest_parts(updated));
    assert_eq!(r.menu()["levels"][0][0]["label"], "変更");
    assert_eq!(r.state()["unity"], json!([]));
    let mut missing = parts.clone();
    missing.pop_first();
    let mut damaged = parts.clone();
    let last = damaged.pop_last().unwrap();
    damaged.insert(format!("{}AAAA", &last[..last.len() - 4]));
    let mut bad = doc.clone();
    bad["manifests"][0]["controls"][0]["address"] = json!("/input/Jump");
    for broken in [missing, damaged, manifest_parts(bad)] {
        discover(&mut r, AV, broken);
        assert!(r.menu().is_null());
        assert_eq!(r.state()["unity"], json!([]));
        assert_ne!(r.state()["errors"][1], "");
    }
    discover(&mut r, OTHER, parts);
    assert!(r.menu().is_null());
    let mut first = doc;
    first["avatar"] = json!("");
    first["expressions"]["avatar"] = json!("");
    discover(&mut r, OTHER, manifest_parts(first));
    assert_eq!(r.menu()["levels"][0][0]["label"], "表情");
    discover(&mut r, AV, Default::default());
    assert_eq!(r.state()["unity"], json!(["Emotes"]));
    assert_eq!(r.menu()["levels"][0][0]["label"], "表情");
}

#[test]
fn products_embed_their_own_profiles_side_by_side() {
    let mut r = Rig::new();
    let port = r.peer.local_addr().unwrap().port();
    let discover = |r: &mut Rig, id: &str, manifest, products| {
        r.rt.engine.discovered_tree(
            port,
            Some(id.into()),
            [("Expression".into(), json!(0))].into(),
            vrcq::query::Access {
                manifest,
                products,
                writable: ["Expression".into()].into(),
                ..Default::default()
            },
        );
    };
    let lantern = encoded_parts("VRCQ_P1_0123abcd_", value(LANTERN));
    let sample = encoded_parts("VRCQ_P1_89abcdef_", value(SAMPLE));
    assert!(sample.len() > 1);
    let both: std::collections::BTreeSet<_> = lantern.union(&sample).cloned().collect();
    discover(&mut r, AV, Default::default(), both.clone());
    assert_eq!(r.state()["unity"], json!(["Lantern", "Sample"]));
    assert_eq!(r.state()["errors"][1], "");
    assert!(r.menu().is_null());

    // VRCQ for Unity can list a product again and adds the menu.
    let doc =
        json!({"version":1,"avatar":AV,"manifests":[value(LANTERN)],"expressions":menu_fixture()});
    discover(&mut r, AV, manifest_parts(doc), both.clone());
    assert_eq!(r.state()["unity"], json!(["Lantern", "Sample"]));
    assert_eq!(r.menu()["levels"][0][0]["label"], "表情");

    // One damaged product leaves the other usable.
    let mut damaged = both.clone();
    damaged.remove(sample.first().unwrap());
    damaged.insert("VRCQ_P1_日本語".into());
    discover(&mut r, AV, Default::default(), damaged);
    assert_eq!(r.state()["unity"], json!(["Lantern"]));
    assert_ne!(r.state()["errors"][1], "");

    let mut personal = value(LANTERN);
    personal["avatar"] = json!(AV);
    let personal = encoded_parts("VRCQ_P1_0123abcd_", personal);
    discover(&mut r, OTHER, Default::default(), personal);
    assert_eq!(r.state()["unity"], json!([]));

    discover(&mut r, AV, Default::default(), both);
    r.ok(json!({"op":"settings","presets":false}));
    assert_eq!(r.state()["unity"], json!([]));
    discover(&mut r, AV, Default::default(), Default::default());
    assert_eq!(r.state()["errors"][1], "");
}

impl Rig {
    fn menu_file(&self, menu: Value) {
        write_json(
            &self.path.0.join("Expressions"),
            &format!("{AV}.json"),
            &menu,
            MAX_FILE,
        )
        .unwrap();
    }
    fn menu_avatar(&mut self, avatar: &str) {
        self.rt.engine.discovered_tree(
            self.peer.local_addr().unwrap().port(),
            Some(avatar.into()),
            [
                ("Expression".into(), json!(0)),
                ("Outfit/Jacket".into(), json!(false)),
                ("FX/Sparkle".into(), json!(false)),
                ("EyesMood".into(), json!(0.5)),
                ("Face/X".into(), json!(0.0)),
                ("Face/Y".into(), json!(0.0)),
                ("Lost".into(), json!(false)),
                ("Sample/Left".into(), json!(false)),
            ]
            .into(),
            vrcq::query::Access {
                writable: [
                    "Expression",
                    "Outfit/Jacket",
                    "FX/Sparkle",
                    "EyesMood",
                    "Face/X",
                    "Sample/Left",
                ]
                .map(str::to_owned)
                .into(),
                ..Default::default()
            },
        );
    }
    fn menu(&mut self) -> Value {
        self.ok(json!({"op":"state","expressions":true}))["expressionMenu"].clone()
    }
    fn activate(&mut self, path: &[usize]) -> Value {
        json!({"op":"expression","generation":self.state()["generation"],"path":path,"action":"activate"})
    }
    fn click(&mut self, path: &[usize]) {
        let request = self.activate(path);
        self.ok(request);
    }
}

// Captured by tests/Editor/ExpressionProbe.cs in geniro-art/vrcq-for-unity
// using a synthetic avatar, Modular Avatar 1.18.7 and VRCFury 1.1536.0.
#[test]
fn expressions_read_the_processed_unity_export_and_send_generated_addresses() {
    let mut r = Rig::new();
    let menu = value(include_str!("../fixtures/processed-expressions.json"));
    let fury = menu["menus"][1][0]["parameter"]
        .as_str()
        .unwrap()
        .to_owned();
    r.menu_file(menu);
    r.rt.engine.discovered_tree(
        r.peer.local_addr().unwrap().port(),
        Some(AV.into()),
        [("FinalMode".into(), json!(0)), (fury.clone(), json!(false))].into(),
        vrcq::query::Access {
            writable: ["FinalMode".into(), fury.clone()].into(),
            ..Default::default()
        },
    );
    assert_eq!(r.menu()["levels"][0][0]["label"], "MA test");
    r.click(&[0]);
    r.expect("/avatar/parameters/FinalMode", &[Int(7)]);
    r.click(&[1]);
    assert_eq!(r.menu()["levels"][1][0]["label"], "Fury test");
    r.click(&[1, 0]);
    r.expect(&format!("/avatar/parameters/{fury}"), &[Bool(true)]);
}

#[test]
fn shape_keys_are_independent_and_restore_only_the_exported_default() {
    let mut r = Rig::new();
    r.menu_file(menu_fixture());
    let local = "VRCQ_SK_L_0123456789abcdef";
    let global = "VRCQ_SK_G_fedcba9876543210";
    r.rt.engine.discovered_tree(
        r.peer.local_addr().unwrap().port(),
        Some(AV.into()),
        [(local.into(), json!(0.25)), (global.into(), json!(0.0))].into(),
        vrcq::query::Access {
            writable: [local.into()].into(),
            ..Default::default()
        },
    );
    let generation = r.state()["generation"].clone();
    let axis = |group: usize, value: f64| {
        json!({"op":"shapeKey","generation":generation,
        "action":"set","index":0,"group":group,"value":value})
    };
    let reset = json!({"op":"shapeKey","generation":generation,"action":"reset","group":0,"index":0,"value":0.7});
    let shapes = r.ok(json!({"op":"state","shapeKeys":true}));
    assert!(shapes.get("expressionMenu").is_none());
    assert!(r.state().get("shapeKeys").is_none());
    assert_eq!(shapes["shapeKeys"][0]["mesh"], "Hair");
    assert_eq!(
        shapes["shapeKeys"][0]["keys"][0],
        json!({
            "label":"前髪の長さ", "global":false, "enabled":true, "value":0.25, "initial":0.25
        })
    );
    assert_eq!(shapes["shapeKeys"][1]["keys"][0]["global"], true);
    assert_eq!(shapes["shapeKeys"][1]["keys"][0]["enabled"], false);
    assert_eq!(r.menu()["levels"][0].as_array().unwrap().len(), 5);
    r.rejected(axis(0, 1.01));
    r.rejected(axis(0, -0.01));
    r.rejected(axis(1, 0.2));
    r.rejected(axis(2, 0.2));
    let click = r.activate(&[4, 0, 0]);
    r.rejected(click);
    assert_eq!(r.state()["tx"], 0);
    r.ok(axis(0, 0.75));
    r.expect(&format!("/avatar/parameters/{local}"), &[Float(0.75)]);
    r.ok(json!({"op":"closeExpressions"}));
    r.ok(reset.clone());
    r.expect(&format!("/avatar/parameters/{local}"), &[Float(0.25)]);
    r.ok(json!({"op":"pause","value":true}));
    r.rejected(reset.clone());
    r.ok(json!({"op":"pause","value":false}));
    r.menu_avatar(OTHER);
    r.rejected(reset);
    r.menu_avatar(AV);
    for broken in [
        json!({"axes":["EyesMood"]}),
        json!({"value":2}),
        json!({"parameter":"Expression"}),
        json!({"axes":[]}),
    ] {
        let mut tree = menu_fixture();
        let row = tree["menus"][7][0].as_object_mut().unwrap();
        row.extend(broken.as_object().unwrap().clone());
        r.menu_file(tree);
        r.ok(json!({"op":"refresh"}));
        assert_eq!(r.state()["hasExpressions"], false);
    }
}

#[test]
fn objects_are_a_tree_of_switches_outside_expression() {
    let mut r = Rig::new();
    r.menu_file(menu_fixture());
    let [costume, hat, global] = [
        "VRCQ_OB_L_0123456789abcdef",
        "VRCQ_OB_L_1123456789abcdef",
        "VRCQ_OB_G_2123456789abcdef",
    ];
    r.rt.engine.discovered_tree(
        r.peer.local_addr().unwrap().port(),
        Some(AV.into()),
        [
            (costume.into(), json!(true)),
            (hat.into(), json!(false)),
            (global.into(), json!(true)),
        ]
        .into(),
        vrcq::query::Access {
            writable: [costume.into(), hat.into()].into(),
            ..Default::default()
        },
    );
    let state = r.ok(json!({"op":"state","objects":true}));
    assert!(r.state().get("objects").is_none());
    assert_eq!(
        state["objects"],
        json!([
            {"label":"Costume","depth":0,"global":false,"enabled":true,"on":true},
            {"label":"Hat","depth":1,"global":false,"enabled":true,"on":false},
            {"label":"Costume","depth":0,"global":true,"enabled":false,"on":true},
        ])
    );
    assert_eq!(r.menu()["levels"][0].as_array().unwrap().len(), 5);
    let generation = state["generation"].clone();
    let switch = |index: usize, on: bool| json!({"op":"object","generation":generation,"index":index,"value":on});
    r.rejected(switch(2, false));
    r.rejected(switch(3, false));
    r.ok(switch(1, true));
    r.expect(&format!("/avatar/parameters/{hat}"), &[Bool(true)]);
    r.ok(switch(0, false));
    r.expect(&format!("/avatar/parameters/{costume}"), &[Bool(false)]);
    let state = r.ok(json!({"op":"state","objects":true}));
    assert_eq!(state["objects"][0]["on"], false);
    r.ok(json!({"op":"pause","value":true}));
    r.rejected(switch(1, false));
    r.ok(json!({"op":"pause","value":false}));
    r.menu_avatar(OTHER);
    r.rejected(switch(1, false));
    r.menu_avatar(AV);
    // A folder with anything else in it is an ordinary menu.
    let mut tree = menu_fixture();
    tree["menus"][11][0]["parameter"] = json!("Outfit/Jacket");
    r.menu_file(tree);
    r.ok(json!({"op":"refresh"}));
    let state = r.ok(json!({"op":"state","objects":true}));
    assert_eq!(state["objects"].as_array().unwrap().len(), 1);
    assert_eq!(r.menu()["levels"][0].as_array().unwrap().len(), 6);
}

#[test]
fn shape_keys_do_not_release_an_active_expression_gate_or_open_a_gated_mesh() {
    let mut r = Rig::new();
    let mut tree = menu_fixture();
    tree["menus"][0][0]["parameter"] = json!("Expression");
    tree["menus"][0][0]["value"] = json!(3);
    tree["menus"][0][5]["parameter"] = json!("Expression");
    tree["menus"][0][5]["value"] = json!(7);
    // A name alone must never move an ordinary expression to ShapeKey.
    tree["menus"][0][1]["label"] = json!("Runtime ShapeKey for Local");
    r.menu_file(tree);
    let key = "VRCQ_SK_L_0123456789abcdef";
    r.rt.engine.discovered_tree(
        r.peer.local_addr().unwrap().port(),
        Some(AV.into()),
        [(key.into(), json!(0.0)), ("Expression".into(), json!(0))].into(),
        vrcq::query::Access {
            writable: [key.into(), "Expression".into()].into(),
            ..Default::default()
        },
    );
    r.click(&[0]);
    r.expect("/avatar/parameters/Expression", &[Int(3)]);
    let before = r.menu();
    assert_eq!(
        before["levels"][0][1]["label"],
        "Runtime ShapeKey for Local"
    );
    let state = r.ok(json!({"op":"state","shapeKeys":true}));
    assert_eq!(state["shapeKeys"].as_array().unwrap().len(), 1);
    r.ok(json!({"op":"shapeKey","action":"set","generation":state["generation"],"group":0,"index":0,"value":0.5}));
    r.expect(&format!("/avatar/parameters/{key}"), &[Float(0.5)]);
    assert_eq!(r.menu(), before);
    r.ok(json!({"op":"closeExpressions"}));
    r.expect("/avatar/parameters/Expression", &[Int(0)]);
}

#[test]
fn expressions_require_a_valid_link_and_visible_path_and_send_only_menu_values() {
    let mut r = Rig::new();
    r.menu_avatar(AV);
    assert_eq!(r.state()["hasExpressions"], false);
    assert!(r.menu().is_null());
    let before = r.activate(&[0]);
    r.rejected(before.clone());
    r.menu_file(menu_fixture());
    r.ok(json!({"op":"refresh"}));
    r.rejected(before);
    assert_eq!(r.state()["hasExpressions"], true);
    assert_eq!(r.menu()["levels"][0][0]["label"], "表情");
    for path in [&[0, 1][..], &[9], &[]] {
        let request = r.activate(path);
        r.rejected(request);
    }
    let generation = r.state()["generation"].clone();
    r.rejected(json!({"op":"expression","name":"Expression","value":99,"generation":generation}));
    r.click(&[0]);
    let mut forged = r.activate(&[0, 1]);
    forged["value"] = json!(99);
    r.ok(forged);
    r.expect("/avatar/parameters/Expression", &[Int(3)]);
    assert_eq!(r.menu()["levels"][1][1]["on"], true);
    r.click(&[0, 2]);
    r.expect("/avatar/parameters/Expression", &[Int(7)]);
    r.click(&[0, 2]);
    r.expect("/avatar/parameters/Expression", &[Int(0)]);
    r.receive("/avatar/parameters/Expression", Int(1));
    assert_eq!(r.menu()["levels"][1][0]["on"], true);
    let stale = r.activate(&[0, 0]);
    r.menu_avatar(OTHER);
    assert!(r.menu().is_null());
    r.rejected(stale);
}

#[test]
fn expressions_check_axes_and_release_gates_and_buttons() {
    let mut r = Rig::new();
    let mut tree = menu_fixture();
    tree["menus"][0][0]["parameter"] = json!("Expression");
    tree["menus"][0][0]["value"] = json!(5);
    r.menu_file(tree);
    r.menu_avatar(AV);
    r.click(&[0]);
    r.expect("/avatar/parameters/Expression", &[Int(5)]);
    let generation = r.state()["generation"].clone();
    let axis = |item: usize, i: usize, value: Value| {
        json!({"op":"expression","action":"axis",
        "generation":generation,"path":[0,item],"axis":i,"value":value})
    };
    r.rejected(axis(3, 0, json!(0.5)));
    r.click(&[0, 3]);
    for value in [json!(-0.1), json!(1.1), json!(true), json!(null)] {
        r.rejected(axis(3, 0, value));
    }
    r.ok(axis(3, 0, json!(1)));
    r.expect("/avatar/parameters/EyesMood", &[Float(1.)]);
    r.click(&[0, 3]);
    r.click(&[0, 4]);
    r.rejected(axis(3, 0, json!(0.5)));
    r.rejected(axis(4, 1, json!(0.5))); // read-only
    r.rejected(axis(4, 2, json!(0.5))); // no such axis
    r.ok(axis(4, 0, json!(-0.75)));
    r.expect("/avatar/parameters/Face/X", &[Float(-0.75)]);
    r.ok(json!({"op":"closeExpressions"}));
    r.expect("/avatar/parameters/Expression", &[Int(0)]);
    r.click(&[0]);
    r.expect("/avatar/parameters/Expression", &[Int(5)]);
    r.receive("/avatar/parameters/Expression", Int(7));
    assert_eq!(r.menu()["levels"][0][0]["open"], false);
    r.click(&[3]);
    r.expect("/avatar/parameters/FX/Sparkle", &[Bool(true)]);
    r.ok(json!({"op":"pause","value":true}));
    r.expect("/avatar/parameters/FX/Sparkle", &[Bool(false)]);
    let start = r.activate(&[3]);
    r.rejected(start);
}

#[test]
fn expressions_expand_siblings_without_sending_and_activate_only_the_used_branch() {
    let mut r = Rig::new();
    let mut tree = menu_fixture();
    tree["menus"][0][0]["parameter"] = json!("Expression");
    tree["menus"][0][0]["value"] = json!(5);
    r.menu_file(tree);
    r.menu_avatar(AV);
    let generation = r.state()["generation"].clone();
    let expand = |action: &str, path: &[usize]| json!({"op":"expression","action":action,"generation":generation,"path":path});
    let axis = json!({"op":"expression","action":"axis","generation":generation,
                     "path":[0,3],"axis":0,"value":0.25});
    let tx = r.state()["tx"].clone();
    for path in [&[0, 3][..], &[1, 1], &[3]] {
        r.rejected(expand("all", path));
    }
    r.ok(expand("level", &[0]));
    let menu = r.menu();
    assert_eq!(menu["levels"].as_array().unwrap().len(), 2);
    assert_eq!(menu["levels"][0][1]["open"], false);
    assert_eq!(menu["levels"][1][3]["open"], false);
    r.rejected(axis.clone());
    r.ok(expand("all", &[1]));
    let menu = r.menu();
    assert_eq!(menu["levels"].as_array().unwrap().len(), 4);
    assert_eq!(menu["levels"][0][1]["children"], 2);
    assert_eq!(menu["levels"][1][3]["open"], false);
    assert_eq!(menu["levels"][2][1]["open"], true);
    assert_eq!(menu["levels"][3][1]["branch"], false); // back link
    r.rejected(expand("all", &[1, 1, 1]));
    r.ok(expand("level", &[0]));
    assert_eq!(r.menu()["levels"][1][3]["open"], true);
    assert_eq!(r.state()["tx"], tx);
    r.ok(axis.clone());
    r.expect("/avatar/parameters/Expression", &[Int(5)]);
    r.expect("/avatar/parameters/EyesMood", &[Float(0.25)]);
    r.ok(json!({"op":"blur"}));
    r.expect("/avatar/parameters/Expression", &[Int(0)]);
    assert_eq!(r.menu()["levels"][1][3]["open"], true);
    r.ok(expand("collapse", &[1, 1]));
    assert_eq!(r.menu()["levels"][0][0]["open"], true);
    r.ok(expand("collapse", &[0]));
    assert_eq!(r.menu()["levels"][0][1]["open"], true);
    assert_eq!(r.menu()["levels"][0][0]["open"], false);
    r.rejected(axis);
    r.ok(json!({"op":"pause","value":true}));
    r.rejected(expand("all", &[1]));
}

#[test]
fn expressions_root_starts_open_and_quick_actions_follow_the_tree() {
    let mut r = Rig::new();
    r.menu_file(menu_fixture());
    r.menu_avatar(AV);
    let g = r.state()["generation"].clone();
    let expand = |action: &str| json!({"op":"expression","path":[],"action":action,"generation":g});
    assert_eq!(r.menu()["levels"].as_array().unwrap().len(), 1);
    assert_eq!(r.menu()["levels"][0][4]["kind"], "QuickActions");
    r.ok(expand("collapse"));
    assert_eq!(r.menu()["levels"], json!([]));
    let hidden = r.activate(&[3]);
    r.rejected(hidden);
    r.ok(expand("level"));
    assert_eq!(r.menu()["levels"][0][0]["open"], false);
    r.ok(expand("all"));
    assert_eq!(r.menu()["levels"][0][4]["open"], true);
    assert_eq!(r.menu()["levels"][1][3]["open"], true);
    assert_eq!(r.state()["tx"], 0);
    r.ok(expand("collapse"));
    r.ok(json!({"op":"closeExpressions"}));
    assert_eq!(r.menu()["levels"].as_array().unwrap().len(), 1);
    r.receive("/avatar/parameters/ScaleFactor", Float(1.5));
    r.receive("/avatar/parameters/EyeHeightAsMeters", Float(2.25));
    assert_eq!(r.state()["eyeHeight"]["defaultMetres"], 1.5);
    r.receive("/avatar/parameters/ScaleFactor", Float(0.0));
    assert_eq!(r.state()["eyeHeight"]["defaultMetres"], Value::Null);
}

#[test]
fn expressions_respect_registered_disabled_read_only_and_retyped_controls() {
    let mut r = Rig::new();
    let mut tree = menu_fixture();
    tree["menus"][2]
        .as_array_mut()
        .unwrap()
        .push(json!({"kind":"Toggle","parameter":"Sample/Left","label":"Lean","value":1}));
    tree["types"]["Sample/Left"] = json!("Bool");
    tree["types"]["FX/Sparkle"] = json!("Int");
    r.menu_file(tree);
    r.menu_avatar(AV);
    r.click(&[2]);
    let read_only = r.activate(&[2, 2]);
    r.rejected(read_only);
    let mismatched = r.activate(&[3]);
    r.rejected(mismatched);
    // A registered profile owns its address.
    r.ok(
        json!({"op":"import","value":{"version":1,"name":"Lean","avatar":AV,
        "controls":[{"label":"Lean","kind":"hold","address":"/avatar/parameters/Sample/Left"}]}}),
    );
    r.click(&[1]);
    let lean = r.activate(&[1, 2]);
    r.rejected(lean);
    r.ok(json!({"op":"delete","index":0}));
    r.click(&[1]);
    r.click(&[1, 0]);
    r.expect("/avatar/parameters/Outfit/Jacket", &[Bool(true)]);
    r.ok(json!({"op":"import","value":{"version":1,"name":"Jacket","avatar":AV,
        "controls":[{"label":"Jacket","kind":"toggle","address":"/avatar/parameters/Outfit/Jacket"}]}}));
    for mode in ["active", "off"] {
        if mode == "off" {
            r.ok(json!({"op":"mode","index":0,"value":"off"}));
        }
        if r.menu()["levels"][0][1]["open"] != true {
            r.click(&[1]);
        }
        assert_eq!(r.menu()["levels"][1][0]["enabled"], false);
        let jacket = r.activate(&[1, 0]);
        r.rejected(jacket);
    }
    r.click(&[0]);
    r.receive("/avatar/parameters/Expression", Bool(true));
    let retyped = r.activate(&[0, 2]);
    r.rejected(retyped);
}

#[test]
fn expressions_only_send_visible_icons_when_the_branch_changes() {
    // An empty 64x64 RGBA PNG with several references.
    let png = "iVBORw0KGgoAAAANSUhEUgAAAEAAAABACAYAAACqaXHeAAAAJ0lEQVR4nO3BAQ0AAADCoPdPbQ43oAAAAAAAAAAAAAAAAAAAAIB3A0BAAAGP8slRAAAAAElFTkSuQmCC";
    let mut tree = menu_fixture();
    tree["icons"] = json!([png, png]);
    tree["menus"][0][0]["icon"] = json!(0);
    tree["menus"][0][1]["icon"] = json!(0);
    tree["menus"][1][0]["icon"] = json!(1);
    let mut r = Rig::new();
    r.menu_file(tree);
    r.menu_avatar(AV);
    let first = r.menu();
    assert_eq!(first["icons"], json!({"0":png}));
    assert_eq!(first["levels"][0][1]["icon"], 0);
    let cached = json!({"op":"state","expressions":true,"knownExpressionIcons":[r.state()["generation"],first["revision"]]});
    assert!(
        r.ok(cached.clone())["expressionMenu"]
            .get("icons")
            .is_none()
    );
    r.click(&[0]);
    assert_eq!(
        r.ok(cached)["expressionMenu"]["icons"],
        json!({"0":png,"1":png})
    );
}

#[test]
fn expressions_accept_only_static_svg_artwork() {
    use base64::{Engine as _, engine::general_purpose::STANDARD};
    let mut r = Rig::new();
    let mut menu = menu_fixture();
    r.menu_avatar(AV);
    for content in [
        "<script/>",
        "<image href='https://example.invalid/icon.png'/>",
        "<path onload='alert(1)'/>",
        "<path fill='url(https://example.invalid/pattern)'/>",
        "<foreignObject/>",
        "<animate/>",
        "<path>",
    ] {
        menu["icons"][0] = json!(STANDARD.encode(format!(
            "<svg xmlns='http://www.w3.org/2000/svg'>{content}</svg>"
        )));
        r.menu_file(menu.clone());
        r.ok(json!({"op":"refresh"}));
        assert!(r.menu().is_null(), "{content}");
        assert!(
            r.state()["errors"][1]
                .as_str()
                .unwrap()
                .contains("Invalid expression icon")
        );
    }
}

#[test]
fn expressions_reject_corrupt_and_mismatched_files_and_expire_stale_actions() {
    let mut r = Rig::new();
    r.menu_file(menu_fixture());
    r.menu_avatar(AV);
    let old = r.activate(&[0]);
    for field in ["avatar", "version", "menu", "icon"] {
        let mut tree = menu_fixture();
        match field {
            "avatar" => tree["avatar"] = json!(OTHER),
            "version" => tree["version"] = json!(99),
            "menu" => tree["menus"][0][0]["menu"] = json!(500),
            _ => tree["menus"][0][0]["icon"] = json!(100),
        }
        r.menu_file(tree);
        r.ok(json!({"op":"refresh"}));
        assert_eq!(r.state()["hasExpressions"], false);
        assert!(
            r.state()["errors"][1]
                .as_str()
                .unwrap()
                .contains("Expressions")
        );
    }
    r.menu_file(menu_fixture());
    r.ok(json!({"op":"refresh"}));
    r.rejected(old);
    r.click(&[1]);
    r.click(&[1, 1]);
    r.click(&[1, 1, 1]);
    assert_eq!(r.menu()["levels"].as_array().unwrap().len(), 2);
    assert_eq!(r.menu()["levels"][1][1]["open"], false);
}

#[test]
fn numbers_remember_their_value_when_the_avatar_loaded() {
    let mut r = Rig::new();
    r.menu_file(menu_fixture());
    r.menu_avatar(AV);
    let mood = |r: &mut Rig| {
        let levels = r.menu()["levels"].clone();
        levels
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|level| level.as_array().unwrap())
            .flat_map(|item| item["axes"].as_array().unwrap())
            .find(|axis| axis["initial"] == 0.5)
            .cloned()
    };
    let generation = r.state()["generation"].clone();
    r.ok(json!({"op":"expression","generation":generation,"path":[],"action":"all"}));
    assert_eq!(mood(&mut r).unwrap()["value"], 0.5);
    // Neither a change in the game nor a new parameter tree moves it.
    r.receive("/avatar/parameters/EyesMood", Float(0.75));
    assert_eq!(mood(&mut r).unwrap()["value"], 0.75);
    r.menu_avatar(AV);
    assert!(mood(&mut r).is_some());
    r.menu_avatar(OTHER);
    r.menu_avatar(AV);
    assert!(mood(&mut r).is_none());
}
