//! Optional loopback Streamable HTTP server. Only the runtime thread touches
//! the Engine. Socket I/O and waiting for SSE clients happen on other threads.
mod http;
mod stdio;
mod tools;

use crate::{engine::Engine, wire::LOCAL};
use serde_json::{Value, json};
use std::{
    io,
    net::TcpListener,
    path::Path,
    sync::{
        Arc,
        mpsc::{Receiver, SyncSender, TrySendError, sync_channel},
    },
    thread,
    time::{Duration, Instant},
};
pub use stdio::proxy;
pub(crate) use tools::{Action, Tools};

const VERSIONS: &[&str] = &["2025-11-25", "2025-06-18", "2025-03-26"];
const STATE: &str = "vrcq://avatar/state";
const MAX_CLIENTS: usize = 24;
pub(crate) type Stamp = (u64, u64, u64, u64, bool, bool, u16, u16, (u64, u64));

struct Client {
    port: u16,
    auth: String,
    tx: SyncSender<Request>,
}

enum Request {
    Rpc(Value, Instant, SyncSender<Option<Value>>),
    Subscribe {
        state: bool,
        send: SyncSender<Arc<Value>>,
        alive: std::sync::Weak<()>,
    },
}

struct Stream {
    state: bool,
    send: SyncSender<Arc<Value>>,
    alive: std::sync::Weak<()>,
    last: Option<Stamp>,
}

pub(crate) struct Server {
    listener: TcpListener,
    client: Arc<Client>,
    requests: Receiver<Request>,
    streams: Vec<Stream>,
    tools: Tools,
    generation: u64,
    last_frame: Instant,
}

impl Server {
    pub(crate) fn bind(port: u16, root: &Path, engine: &Engine) -> io::Result<Self> {
        let listener = TcpListener::bind((LOCAL, port))?;
        listener.set_nonblocking(true)?;
        let (tx, requests) = sync_channel(MAX_CLIENTS);
        let client = Arc::new(Client {
            port,
            auth: http::authorization(root, true)?,
            tx,
        });
        Ok(Self {
            listener,
            client,
            requests,
            streams: vec![],
            tools: engine.mcp_tools(),
            generation: engine.generation(),
            last_frame: Instant::now(),
        })
    }

    pub(crate) fn port(&self) -> u16 {
        self.client.port
    }

    pub(crate) fn tool_count(&self) -> usize {
        self.tools.len()
    }

    pub(crate) fn tick(&mut self, engine: &mut Engine) {
        for _ in 0..4 {
            let Ok((socket, _)) = self.listener.accept() else {
                break;
            };
            if Arc::strong_count(&self.client) > MAX_CLIENTS {
                continue;
            }
            let client = self.client.clone();
            let _ = thread::Builder::new()
                .name("vrcq-mcp".into())
                .spawn(move || {
                    let _ = http::serve(socket, &client);
                });
        }
        if self.generation != engine.generation() {
            self.tools = engine.mcp_tools();
            self.generation = engine.generation();
        }
        for req in self.requests.try_iter().take(8) {
            match req {
                Request::Rpc(msg, sent, reply) => {
                    // Never play a queued input after a stalled worker recovers.
                    if sent.elapsed() < Duration::from_secs(2) {
                        let _ = reply.try_send(self.rpc(engine, &msg));
                    }
                }
                Request::Subscribe { state, send, alive } => self.streams.push(Stream {
                    state,
                    send,
                    alive,
                    last: if state {
                        None
                    } else {
                        Some(engine.state_stamp())
                    },
                }),
            }
        }
        if !self.streams.is_empty() && self.last_frame.elapsed() >= Duration::from_millis(50) {
            self.last_frame = Instant::now();
            let stamp = engine.state_stamp();
            let mut state = None;
            self.streams.retain_mut(|stream| {
                if stream.alive.strong_count() == 0 {
                    return false;
                }
                let msg = if stream.state {
                    if stream.last == Some(stamp) {
                        return true;
                    }
                    state
                        .get_or_insert_with(|| Arc::new(engine.mcp_state("")))
                        .clone()
                } else {
                    if stream.last.is_some_and(|last| last.0 == self.generation) {
                        return true;
                    }
                    Arc::new(json!({"jsonrpc":"2.0","method":"notifications/tools/list_changed"}))
                };
                match stream.send.try_send(msg) {
                    Ok(()) => stream.last = Some(stamp),
                    Err(TrySendError::Disconnected(_)) => return false,
                    Err(TrySendError::Full(_)) => {} // Retry with the latest frame.
                }
                true
            });
        }
    }

    fn rpc(&self, engine: &mut Engine, msg: &Value) -> Option<Value> {
        let id = &msg["id"];
        let error = |code: i32, message: &str| {
            Some(json!({"jsonrpc":"2.0","id":id,
            "error":{"code":code,"message":message}}))
        };
        if msg["jsonrpc"] != "2.0" {
            return error(-32600, "Invalid Request");
        }
        if msg.get("id").is_none() && msg["method"].is_string() {
            return None; // Notifications cannot invoke tools.
        }
        if !id.is_string() && !id.is_i64() {
            return error(-32600, "Invalid id");
        }
        let Some(method) = msg["method"].as_str() else {
            if msg.get("result").is_some() || msg.get("error").is_some() {
                return None;
            }
            return error(-32600, "Missing method");
        };
        let params = &msg["params"];
        if msg.get("params").is_some() && !params.is_object() {
            return error(-32602, "Invalid params");
        }
        let result = match method {
            "initialize" => {
                let Some(v) = params["protocolVersion"].as_str() else {
                    return error(-32602, "Missing protocolVersion");
                };
                json!({
                    "protocolVersion":if VERSIONS.contains(&v) {v} else {VERSIONS[0]},
                    "serverInfo":{"name":"vrcq","version":env!("CARGO_PKG_VERSION")},
                    "capabilities":{"tools":{"listChanged":true},"resources":{}},
                    "instructions":"Check vrc_state before controlling VRChat. Prepare timed shots with timeline_create and check timeline_preview before timeline_play or timeline_schedule. vrc_stop cancels the take, its recording and MCP holds. Refresh tools/list when avatars change. OSC sends are not acknowledgements."
                })
            }
            "ping" => json!({}),
            "resources/list" => {
                json!({"resources":[{"uri":STATE,"name":"VRChat avatar","mimeType":"application/json"}]})
            }
            "resources/templates/list" => json!({"resourceTemplates":[]}),
            "resources/read" if params["uri"] == STATE => json!({"contents":[{
                "uri":STATE,"mimeType":"application/json","text":engine.mcp_state("").to_string()
            }]}),
            "resources/read" => return error(-32002, "Resource not found"),
            "tools/list" => self.tools.list(),
            "tools/call" => {
                let Some(name) = params["name"].as_str() else {
                    return error(-32602, "Missing tool name");
                };
                let empty = json!({});
                let args = params.get("arguments").unwrap_or(&empty);
                let action = match self.tools.resolve(name, args) {
                    Ok(action) => action,
                    Err(e) => return error(-32602, &e),
                };
                match engine.call_tool(action, args) {
                    Ok(data) => json!({"content":[{"type":"text","text":data.to_string()}],
                        "structuredContent":data,"isError":false}),
                    Err(e) => json!({"content":[{"type":"text","text":e}],"isError":true}),
                }
            }
            _ => return error(-32601, "Method not found"),
        };
        Some(json!({"jsonrpc":"2.0","id":id,"result":result}))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{model::Kind, query::Access};
    use rosc::OscType::{Float, Int};
    use std::net::UdpSocket;

    #[test]
    fn query_writes_preserve_types_and_never_appear_as_feedback() {
        let sink = UdpSocket::bind((LOCAL, 0)).unwrap();
        sink.set_read_timeout(Some(Duration::from_secs(1))).unwrap();
        let dir = std::env::temp_dir().join(format!("vrcq-mcp-readonly-{}", std::process::id()));
        let mut e = Engine::new(dir, true).unwrap();
        e.connect().unwrap();
        e.discovered_tree(
            sink.local_addr().unwrap().port(),
            None,
            [
                ("明るさ".into(), json!(0.0)),
                ("色".into(), json!(0)),
                ("VRMode".into(), json!(0)),
            ]
            .into(),
            Access {
                writable: ["明るさ".into(), "色".into()].into(),
                unknown: ["明るさ".into()].into(),
                extra: [
                    ("/usercamera/Mode".into(), Kind::Int),
                    ("/usercamera/Zoom".into(), Kind::Float),
                ]
                .into(),
                ..Default::default()
            },
        );
        let tools = e.mcp_tools();
        let list = tools.list();
        let name = |label: &str| {
            list["tools"]
                .as_array()
                .unwrap()
                .iter()
                .find(|t| t["description"].as_str().unwrap().ends_with(label))
                .unwrap()["name"]
                .as_str()
                .unwrap()
        };
        assert_ne!(name("明るさ"), name("色"));
        assert!(!list.to_string().contains("VRMode"));
        assert!(
            tools
                .resolve("vrc_camera_mode", &json!({"value":7}))
                .is_err()
        );
        assert!(tools.resolve(name("色"), &json!({"value":1.25})).is_err());
        for (name, value, path, arg) in [
            (
                name("明るさ"),
                json!(1),
                "/avatar/parameters/明るさ",
                Float(1.),
            ),
            (name("色"), json!(3), "/avatar/parameters/色", Int(3)),
            ("vrc_camera_zoom", json!(45), "/usercamera/Zoom", Float(45.)),
            ("vrc_camera_mode", json!(1), "/usercamera/Mode", Int(1)),
        ] {
            let args = json!({"value":value});
            e.call_tool(tools.resolve(name, &args).unwrap(), &args)
                .unwrap();
            let mut buf = [0; 1024];
            let (n, _) = sink.recv_from(&mut buf).unwrap();
            let packet = crate::wire::decode(&buf[..n]).unwrap().remove(0);
            assert_eq!(packet.addr, path);
            assert_eq!(packet.args, [arg]);
        }
        assert_eq!(e.mcp_state("")["params"], json!({"色":0,"VRMode":0}));
    }
}
