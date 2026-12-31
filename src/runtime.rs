//! One owner for UI, keyboard and MCP inputs. The OSC worker drains MCP requests.
pub use crate::hot_reload::SignIn;
use crate::{
    cloud::Cloud,
    engine::{
        Engine,
        links::{Link, Locator},
    },
    hot_reload::HotReload,
    mcp::Server,
    model::{Res, renumbered},
};
use serde_json::{Value, json};
use std::{io::Read, path::PathBuf};
pub struct Runtime {
    pub engine: Engine,
    hot_reload: HotReload,
    cloud: Cloud,
    pub locate_vrchat: Option<Locator>,
    link: Link,
    mcp: Option<Server>,
    mcp_error: String,
}
impl Runtime {
    pub fn new(root: PathBuf, simulation: bool) -> Res<Self> {
        Ok(Self {
            engine: Engine::new(root, simulation)?,
            hot_reload: HotReload::listening(),
            cloud: Cloud::default(),
            locate_vrchat: None,
            link: Link::default(),
            mcp: None,
            mcp_error: String::new(),
        })
    }
    pub fn tick(&mut self) {
        self.link.tick(&mut self.engine, self.locate_vrchat);
        self.hot_reload.tick(&mut self.engine);
        self.tick_cloud();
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
    fn tick_cloud(&mut self) {
        self.cloud.link(self.hot_reload.session());
        #[cfg(windows)]
        self.cloud.changed(self.hot_reload.take_feed());
        if let Some(until) = self.hot_reload.limited() {
            self.cloud.hold(until);
        }
        self.cloud.tick();
        if let Some(until) = self.cloud.limited() {
            self.hot_reload.hold(until);
        }
        if self.cloud.rejected() {
            self.hot_reload.expire(&mut self.engine);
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
        self.link = Link::default();
    }
    pub fn request(&mut self, cmd: &Value) -> Value {
        let profiles = cmd
            .get("launchProfiles")
            .map(|_| self.engine.launch_profiles().to_vec());
        let result = match cmd["op"].as_str() {
            Some("linkCloud" | "openCloud" | "unlinkCloud") => {
                self.hot_reload.account(cmd, &self.engine)
            }
            Some("reloadAvatar") => self
                .engine
                .reload_avatar(cmd["avatar"].as_str().unwrap_or_default())
                .map(|()| Value::Null),
            Some("wearAvatar") => self
                .engine
                .wear(cmd["avatar"].as_str().unwrap_or_default())
                .map(|()| Value::Null),
            Some("cloudAction") => self.cloud.act(cmd).map(|()| Value::Null),
            Some("cloudRefresh") => {
                self.cloud.refresh(cmd["page"].as_str().unwrap_or_default());
                Ok(Value::Null)
            }
            Some("cloudImages") => Ok(self.cloud.images(&cmd["keys"])),
            _ => self.engine.dispatch(cmd),
        };
        if let Some((old, new)) = profiles
            .filter(|_| result.is_ok())
            .and_then(|before| renumbered(&before, self.engine.launch_profiles()))
        {
            self.hot_reload.renumber(&self.engine, old, new);
        }
        if cmd["op"] == "settings" {
            self.mcp_error.clear();
            self.tick()
        }
        match result {
            Ok(mut data) => {
                if cmd["op"] == "state" {
                    let active = self.engine.active_profile();
                    let only = |on: bool| Vec::from_iter(on.then_some(active));
                    data["connectedProfiles"] = json!(only(self.engine.connected()));
                    data["loadingProfiles"] = json!(only(self.link.loading()));
                    data["hotReload"] = self.hot_reload.state(&self.engine);
                    data["cloud"] = self.cloud.state(cmd);
                    data["mcpRunning"] = json!(self.mcp.is_some());
                    data["mcpError"] = json!(self.mcp_error);
                    if cmd["monitor"] == true {
                        let (requests, trees) = self.link.counts();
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
    let bytes = include_bytes!(concat!(env!("OUT_DIR"), "/vrcq.html.gz"));
    let mut html = String::new();
    flate2::bufread::GzDecoder::new(&bytes[..])
        .read_to_string(&mut html)
        .expect("Invalid embedded VRCQ page");
    html
}
