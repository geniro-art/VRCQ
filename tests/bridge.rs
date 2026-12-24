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

#[test]
fn installer_changes_only_the_language() {
    let root = Dir::new();
    let path = root.0.join("settings.json");
    Config::set_language(&root.0, "ja").unwrap();
    let config = Config::load(&root.0).unwrap();
    assert_eq!(config.locale, "ja");
    assert!(config.osc);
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

fn menu_fixture() -> Value {
    value(include_str!("../examples/preview/expressions.json"))
}

fn manifest_parts(doc: Value) -> std::collections::BTreeSet<std::string::String> {
    use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
    use flate2::{Compression, write::GzEncoder};
    let mut zip = GzEncoder::new(Vec::new(), Compression::default());
    serde_json::to_writer(&mut zip, &doc).unwrap();
    let data = URL_SAFE_NO_PAD.encode(zip.finish().unwrap());
    let count = data.len().div_ceil(208);
    data.as_bytes()
        .chunks(208)
        .enumerate()
        .map(|(i, chunk)| {
            format!(
                "VRCQ_M1_{i:04}_{count:04}_{}",
                std::str::from_utf8(chunk).unwrap()
            )
        })
        .collect()
}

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
                ("LR_LeanLeft".into(), json!(false)),
            ]
            .into(),
            vrcq::query::Access {
                writable: [
                    "Expression",
                    "Outfit/Jacket",
                    "FX/Sparkle",
                    "EyesMood",
                    "Face/X",
                    "LR_LeanLeft",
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
    fn rejected(&mut self, request: Value) {
        let count = self.state()["tx"].clone();
        assert!(self.rt.request(&request)["error"].is_string(), "{request}");
        assert_eq!(self.state()["tx"], count);
    }
}

// Captured by tests/Editor/ExpressionProbe.cs in geniro-art/vrcq-for-unity
// using a synthetic avatar, Modular Avatar 1.18.7 and VRCFury 1.1536.0.
#[test]
fn expressions_read_the_processed_unity_export_and_send_generated_addresses() {
    let mut r = Rig::new();
    let menu = value(include_str!("fixtures/processed-expressions.json"));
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
fn expressions_drive_only_visible_writable_shapes_and_restore_the_exported_default() {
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
        json!({"op":"expression","generation":generation,
        "action":"axis","axis":0,"path":[group,0,0],"value":value})
    };
    let reset = json!({"op":"expression","generation":generation,"action":"reset","path":[4,0,0],"value":0.7});
    r.rejected(axis(4, 0.7));
    r.rejected(reset.clone());
    r.ok(json!({"op":"expression","generation":generation,"action":"all","path":[]}));
    assert_eq!(r.state()["tx"], 0);
    r.rejected(axis(4, 1.01));
    r.rejected(axis(4, -0.01));
    r.rejected(axis(5, 0.2));
    let click = r.activate(&[4, 0, 0]);
    r.rejected(click);
    r.ok(axis(4, 0.75));
    r.expect(&format!("/avatar/parameters/{local}"), &[Float(0.75)]);
    r.ok(reset.clone());
    r.expect(&format!("/avatar/parameters/{local}"), &[Float(0.25)]);
    r.click(&[4]);
    r.rejected(reset);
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
    assert_eq!(r.menu()["levels"][0][6]["kind"], "QuickActions");
    r.ok(expand("collapse"));
    assert_eq!(r.menu()["levels"], json!([]));
    let hidden = r.activate(&[3]);
    r.rejected(hidden);
    r.ok(expand("level"));
    assert_eq!(r.menu()["levels"][0][0]["open"], false);
    r.ok(expand("all"));
    assert_eq!(r.menu()["levels"][0][6]["open"], true);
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
        .push(json!({"kind":"Toggle","parameter":"LR_LeanLeft","label":"Lean","value":1}));
    tree["types"]["LR_LeanLeft"] = json!("Bool");
    tree["types"]["FX/Sparkle"] = json!("Int");
    r.menu_file(tree);
    r.menu_avatar(AV);
    r.click(&[2]);
    let read_only = r.activate(&[2, 2]);
    r.rejected(read_only);
    let mismatched = r.activate(&[3]);
    r.rejected(mismatched);
    r.click(&[1]);
    let lean = r.activate(&[1, 2]);
    r.rejected(lean);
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
    let path = "/avatar/parameters/LastnoteBloomMouseDown";
    let port = r.peer.local_addr().unwrap().port();
    r.ok(json!({"op":"import","value":value(BLOOM)}));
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
            [("LastnoteBloomMouseDown".into(), json!(false))].into(),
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
fn stream_output_defaults_on_and_syncs_only_once_per_connection() {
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
    discover(&mut r, true, AV);
    r.expect(PATH, &[Bool(false)]);
    r.rt.engine.disconnected();
    discover(&mut r, false, AV);
    assert_eq!(r.state()["tx"], 3);
    r.rt.engine.disconnected();
    r.ok(json!({"op":"streamOutput","value":true}));
    assert_eq!(r.state()["tx"], 3);
    assert!(Config::load(&r.path.0).unwrap().stream_output);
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
    let settings = json!({"op":"settings","launchProfiles":[{"id":a,"name":"A"},{"id":b,"name":"B","desktop":true}],"oscTargets":[a,b]});
    assert!(app.request(&settings)["error"].is_null());
    let saved = Config::load(&root.0).unwrap();
    assert_eq!(saved.osc_targets, [a, b]);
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
        json!({"oscTargets":[a,a]}),
        json!({"oscTargets":[0]}),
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
    transmit(&second, rx, "/avatar/change", vec![String(OTHER.into())]).unwrap();
    app.tick();
    let s = app.request(&json!({"op":"state"}));
    assert_eq!(s["data"]["connectedProfiles"], json!([a, b]));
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
    expect(&second, 1);
    app.request(&json!({"op":"settings","oscTargets":[b]}));
    expect(&first, 0);
    expect(&second, 0);
    assert_eq!(app.engine.source_profile(), b);
    assert_eq!(app.engine.receive_port(), rx);
    assert_eq!(app.request(&json!({"op":"state"}))["data"]["avatar"], OTHER);
    assert!(app.request(&jump)["error"].is_null());
    expect(&second, 1);
    app.request(&json!({"op":"settings","osc":false}));
    expect(&second, 0);
    assert!(first.recv_from(&mut [0; 256]).is_err());
    assert_eq!(app.engine.receive_port(), 0);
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
    assert_eq!(Appearance::default().effects, Effect::LiquidGlass);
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
