//! One owner for UI, keyboard and MCP inputs. The OSC worker drains MCP requests.
pub use crate::hot_reload::SignIn;
use crate::{
    engine::{
        Engine,
        links::{Links, Locator},
    },
    hot_reload::HotReload,
    mcp::Server,
    model::Res,
};
use serde_json::{Value, json};
use std::path::PathBuf;
pub struct Runtime {
    pub engine: Engine,
    hot_reload: HotReload,
    pub locate_vrchat: Option<Locator>,
    links: Links,
    mcp: Option<Server>,
    mcp_error: String,
}
impl Runtime {
    pub fn new(root: PathBuf, simulation: bool) -> Res<Self> {
        Ok(Self {
            engine: Engine::new(root, simulation)?,
            hot_reload: HotReload::default(),
            locate_vrchat: None,
            links: Links::default(),
            mcp: None,
            mcp_error: String::new(),
        })
    }
    pub fn tick(&mut self) {
        self.links.tick(&mut self.engine, self.locate_vrchat);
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
    /// Whether the desktop should keep VRChat's sign-in page open.
    pub fn signing_in(&self) -> bool {
        self.hot_reload.signing_in()
    }
    pub fn sign_in(&mut self, event: SignIn) {
        self.hot_reload.sign_in(event);
    }
    pub fn tick_shutdown(&mut self) {
        self.mcp = None;
        self.engine.stop();
        self.links = Links::default();
    }
    pub fn request(&mut self, cmd: &Value) -> Value {
        let result = match cmd["op"].as_str() {
            Some("linkCloud" | "openCloud" | "unlinkCloud") => {
                self.hot_reload.account(cmd, &self.engine)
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
                    data["connectedProfiles"] = json!(self.links.connected(&self.engine));
                    data["loadingProfiles"] = json!(self.links.loading());
                    data["hotReload"] = self.hot_reload.state(&self.engine);
                    data["mcpRunning"] = json!(self.mcp.is_some());
                    data["mcpToolCount"] = json!(self.mcp.as_ref().map_or(0, Server::tool_count));
                    data["mcpError"] = json!(self.mcp_error);
                    if cmd["monitor"] == true {
                        let (requests, trees) = self.links.counts();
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
