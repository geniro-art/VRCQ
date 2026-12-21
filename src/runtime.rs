//! One owner for UI, keyboard and MCP inputs. The OSC worker drains MCP requests.
use crate::{
    engine::Engine,
    hot_reload::HotReload,
    mcp::Server,
    model::Res,
    query::{Query, Update},
};
use serde_json::{Value, json};
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};
pub struct Runtime {
    pub engine: Engine,
    hot_reload: HotReload,
    pub locate_vrchat: Option<fn() -> Option<u16>>,
    query: Option<Query>,
    retry: Option<Instant>,
    mcp: Option<Server>,
    mcp_error: String,
}
impl Runtime {
    pub fn new(root: PathBuf, simulation: bool) -> Res<Self> {
        Ok(Self {
            engine: Engine::new(root, simulation)?,
            hot_reload: HotReload::default(),
            locate_vrchat: None,
            query: None,
            retry: None,
            mcp: None,
            mcp_error: String::new(),
        })
    }
    pub fn tick(&mut self) {
        self.tick_osc();
        self.hot_reload.tick(&mut self.engine);
        self.engine.tick_studio();
        let port = self.engine.mcp_config().map(|(port, _)| port);
        if self.mcp.as_ref().map(Server::port) != port && self.mcp_error.is_empty() {
            self.mcp = None;
            self.engine.release_remote();
            if let Some((port, root)) = self.engine.mcp_config() {
                match Server::bind(port, root, &self.engine) {
                    Ok(server) => self.mcp = Some(server),
                    Err(e) => self.mcp_error = format!("MCP 127.0.0.1:{port} — {e}"),
                }
            }
        }
        if let Some(server) = &mut self.mcp {
            server.tick(&mut self.engine);
        }
    }
    fn tick_osc(&mut self) {
        let e = &mut self.engine;
        if e.receive_port() == 0 {
            self.query = None;
        }
        if !e.wants_osc() {
            if e.receive_port() != 0 {
                e.stop();
                self.query = None;
            }
            self.retry = None;
            return;
        }
        if e.receive_port() == 0
            && self
                .retry
                .is_none_or(|t| t.elapsed() > Duration::from_secs(5))
        {
            if let Err(err) = e.connect() {
                e.discovery_error = err;
                self.retry = Some(Instant::now());
                return;
            }
            if !e.simulation
                && e.automatic_port()
                && let Some(locator) = self.locate_vrchat
            {
                match Query::start(e.receive_port(), locator) {
                    Ok(q) => self.query = Some(q),
                    Err(err) => e.discovery_error = err,
                }
            }
        }
        let rx = e.received_count();
        e.tick();
        if let Some(q) = &self.query {
            if e.received_count() != rx {
                q.received_osc();
            }
            if std::mem::take(&mut e.refresh) {
                q.refresh()
            }
            while let Some(u) = q.poll() {
                match u {
                    Update::Connected {
                        port,
                        avatar,
                        params,
                        access,
                    } => e.discovered_tree(port, avatar, params, access),
                    Update::Disconnected => e.disconnected(),
                    Update::Warning(w) => e.discovery_error = w,
                }
            }
        }
    }
    pub fn tick_shutdown(&mut self) {
        self.mcp = None;
        self.engine.stop();
        self.query = None;
    }
    pub fn request(&mut self, cmd: &Value) -> Value {
        let result = match cmd["op"].as_str() {
            Some(op @ ("linkCloud" | "openCloud" | "unlinkCloud")) => {
                self.hot_reload.account(op, &self.engine)
            }
            Some("reloadAvatar") => self
                .engine
                .reload_avatar(cmd["avatar"].as_str().unwrap_or_default())
                .map(|()| Value::Null),
            _ => self.engine.dispatch(cmd),
        };
        if cmd["op"] == "settings" {
            self.mcp_error.clear();
            self.tick()
        }
        match result {
            Ok(mut data) => {
                if cmd["op"] == "state" {
                    data["hotReload"] = self.hot_reload.state(&self.engine);
                    data["mcpRunning"] = json!(self.mcp.is_some());
                    data["mcpToolCount"] = json!(self.mcp.as_ref().map_or(0, Server::tool_count));
                    data["mcpError"] = json!(self.mcp_error);
                    if cmd["monitor"] == true {
                        let (requests, trees) =
                            self.query.as_ref().map(Query::counts).unwrap_or_default();
                        data["queryRequests"] = json!(requests);
                        data["queryTrees"] = json!(trees);
                    }
                }
                let mut reply = json!({});
                reply["data"] = data;
                reply
            }
            Err(error) => json!({"error":error}),
        }
    }
}
pub fn document() -> String {
    include_str!(concat!(env!("OUT_DIR"), "/vrcq.html")).to_owned()
}
