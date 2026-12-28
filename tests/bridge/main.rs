//! Drive the runtime over real loopback UDP, as VRChat and the panel do.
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

mod camera;
mod controls;
mod desktop;
mod detection;
mod expressions;
mod pose;
mod settings;

const AV: &str = "avtr_00000000-0000-4000-8000-000000000001";
const OTHER: &str = "avtr_00000000-0000-4000-8000-000000000002";
const BASIC: &str = include_str!("../../examples/Basic.vrcq.json");
const LANTERN: &str = include_str!("../../examples/Lantern.vrcq.json");
const EMOTES: &str = include_str!("../../examples/Unity/VRCQ Emotes.vrcq.json");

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
    fn rejected(&mut self, request: Value) {
        let count = self.state()["tx"].clone();
        assert!(self.rt.request(&request)["error"].is_string(), "{request}");
        assert_eq!(self.state()["tx"], count);
    }
    fn touch(&mut self, i: usize, v: Value) {
        let g = self.state()["generation"].clone();
        self.ok(json!({"op":"touch","generation":g,"index":i,"value":v}));
    }
}

fn menu_fixture() -> Value {
    value(include_str!("../../examples/preview/expressions.json"))
}

fn manifest_parts(doc: Value) -> std::collections::BTreeSet<std::string::String> {
    encoded_parts("VRCQ_M1_", doc)
}

fn encoded_parts(prefix: &str, doc: Value) -> std::collections::BTreeSet<std::string::String> {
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
                "{prefix}{i:04}_{count:04}_{}",
                std::str::from_utf8(chunk).unwrap()
            )
        })
        .collect()
}

const DESKTOP: &str = "/avatar/parameters/Sample/Action";
const WEAPON: &str = "/avatar/parameters/Sample/Tool";
const SAMPLE: &str = include_str!("../../examples/Sample.vrcq.json");
const LEGACY: &str = include_str!("../fixtures/Sidecar.vrcq.json");
const BINDINGS: &str = include_str!("../fixtures/Sidecar.bindings.json");

fn desktop_rig(unity: bool) -> Rig {
    let mut r = Rig::new();
    r.path.preset("Sample", value(SAMPLE));
    if unity {
        r.path.export(AV, &[value(SAMPLE)]);
    }
    r.ok(json!({"op":"settings","input":true}));
    r.receive("/avatar/change", String(AV.into()));
    r.receive(DESKTOP, Int(0));
    r.receive(WEAPON, Int(0));
    r.receive("/avatar/parameters/Sample/On", Bool(true));
    r
}
