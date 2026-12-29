//! The OSC socket, and everything VRChat reports over it or OSCQuery.
use super::*;

impl Engine {
    #[cfg(test)]
    pub(crate) fn connect(&mut self) -> Res<()> {
        if self.socket.is_some() {
            return Ok(());
        }
        let id = self.config.active_profile;
        self.attach(id, self.listen_for(id)?)
    }

    pub(super) fn listen_for(&self, id: u16) -> Res<UdpSocket> {
        let port = LaunchProfile::ports(id).1;
        wire::listen(if self.simulation || self.config.port == port {
            0
        } else {
            port
        })
    }

    pub(super) fn attach(&mut self, id: u16, s: UdpSocket) -> Res<()> {
        if self.source != id {
            self.stream_initialized = false; // Another VRChat.
        }
        self.source = id;
        self.target = LaunchProfile::ports(id).0;
        self.receive = s.local_addr().map_err(|e| e.to_string())?.port();
        self.rx_buffer = vec![0; 65536];
        self.socket = Some(s);
        Ok(())
    }

    pub fn stop(&mut self) {
        self.disconnected();
        self.socket = None;
        self.rx_buffer = Vec::new();
        self.receive = 0;
        self.refresh = false;
        self.discovery_error.clear();
    }

    pub fn receive_port(&self) -> u16 {
        self.receive
    }

    fn automatic_port(&self) -> bool {
        self.source != 0 || self.config.port == 0
    }

    pub(super) fn port(&self) -> u16 {
        if !self.automatic_port() {
            self.config.port
        } else {
            self.target
        }
    }

    pub(super) fn record(&mut self, dir: &str, addr: &str, args: &[Arg]) {
        if self.log.len() == 60 {
            self.log.pop_back();
        }
        let values = if addr.starts_with("/chatbox/")
            || matches!(addr, "/avatar/change" | "/dolly/Import")
        {
            json!(["…"])
        } else {
            json!(args.iter().take(8).map(as_json).collect::<Vec<_>>())
        };
        self.log.push_front(json!([dir, addr, values]));
    }

    pub(super) fn send(&mut self, addr: &str, args: Vec<Arg>) -> Res<()> {
        if self.paused {
            return Err("Paused".into());
        }
        let port = self.port();
        if port == self.receive {
            return Err("Send and receive ports must differ".into());
        }
        let socket = self.socket.as_ref().ok_or("OSC is off")?;
        wire::transmit(socket, port, addr, args.clone())?;
        self.tx += 1;
        self.record("TX", addr, &args);
        // VRChat can echo a mode selected over OSC even with the in-game
        // camera UI closed. Don't let that echo take over the user's keys.
        if !self.simulation
            && addr == "/usercamera/Mode"
            && let [Arg::Int(mode)] = args.as_slice()
            && *mode > 0
            && (!self.camera_open || self.requested_camera_mode.is_some())
        {
            self.requested_camera_mode = Some((*mode, Instant::now()));
        }
        if self.simulation && (self.access.extra.contains_key(addr) || addr == "/avatar/eyeheight")
        {
            self.access.telemetry.insert(
                addr.to_owned(),
                json!(args.iter().map(as_json).collect::<Vec<_>>()),
            );
            match (addr, args.as_slice()) {
                ("/usercamera/Mode", [Arg::Int(mode)]) => self.camera_mode(*mode),
                ("/usercamera/Close", [Arg::Bool(true)]) => self.camera_mode(0),
                _ => {}
            }
        }
        if let Some(p) = addr.strip_prefix(PREFIX) {
            // Echo for unsynced avatar parameters. An OSC value supersedes it.
            if let Some(a) = args.first() {
                self.params.insert(p.to_owned(), as_json(a));
            }
        }
        Ok(())
    }

    pub(super) fn inbound(&mut self, m: OscMessage) -> bool {
        self.last_rx = Some(Instant::now());
        self.rx += 1;
        if m.addr.strip_prefix(PREFIX).is_some_and(metadata) {
            return false;
        }
        self.record("RX", &m.addr, &m.args);
        if m.addr == "/usercamera/Pose" {
            self.viewpoint_reported(&m.args);
        }
        if m.addr == "/avatar/change" {
            if let Some(Arg::String(id)) = m.args.first() {
                self.change_avatar(id);
                self.refresh = true;
            }
        } else if let Some(p) = m.addr.strip_prefix(PREFIX)
            && param(p)
            && let Some(a @ (Arg::Float(_) | Arg::Int(_) | Arg::Bool(_))) = m.args.first()
            && (self.params.len() < 2048 || self.params.contains_key(p))
        {
            let value = as_json(a);
            if value.is_null() {
                return false;
            }
            // An echo of a value sent from here is not the initial one.
            if value.is_number() && !self.params.contains_key(p) {
                self.initial.insert(p.into(), value.clone());
            }
            self.params.insert(p.into(), value.clone());
            let gate = p == "VRMode"
                || self.gates.contains(p)
                || self
                    .active
                    .iter()
                    .any(|a| a.bindings.as_ref().is_some_and(|b| b.when == p));
            let old = self.observed.get(p);
            let retyped = old.is_none_or(|v| !same_type(v, &value));
            let changed = retyped || (gate && old != Some(&value));
            if retyped && self.access.writable.remove(p) {
                self.generation += 1;
            }
            self.access.unknown.remove(p);
            self.observed.insert(p.into(), value);
            return changed;
        } else if m.addr == "/usercamera/Mode" {
            if let [Arg::Int(mode)] = m.args.as_slice() {
                self.camera_mode(*mode);
            }
        } else if self.access.is_telemetry(&m.addr)
            && (1..=6).contains(&m.args.len())
            && m.args.iter().all(|a| {
                matches!(a, Arg::Float(f) if f.is_finite())
                    || matches!(a, Arg::Int(_) | Arg::Bool(_))
            })
        {
            self.access.telemetry.insert(
                m.addr,
                json!(m.args.iter().map(as_json).collect::<Vec<_>>()),
            );
        }
        false
    }

    pub(super) fn change_avatar(&mut self, id: &str) {
        self.forget_pose();
        self.viewer = menu::Viewer::default();
        self.forget_avatar_values();
        self.avatar_epoch += 1;
        self.avatar_since = Instant::now();
        self.query_avatar_known = false;
        self.release(false);
        self.params.clear();
        self.initial.clear();
        self.observed.clear();
        self.access = Access::default();
        self.avatar = if avatar_id(id) {
            id.to_owned()
        } else {
            String::new()
        };
        self.generation += 1;
        self.sync();
    }

    pub fn discovered(&mut self, port: u16, avatar: Option<String>, params: Params) {
        self.discovered_tree(port, avatar, params, Access::default())
    }

    pub fn discovered_tree(
        &mut self,
        port: u16,
        avatar: Option<String>,
        params: Params,
        mut access: Access,
    ) {
        if port == self.receive || port < 1024 {
            return;
        }
        if self.target != port {
            self.release(false);
            self.target = port;
            self.camera_open = false;
            self.viewpoint = viewpoint::Viewpoint::default();
            self.requested_camera_mode = None;
        }
        self.online = true;
        self.discovery_error.clear();
        if let Some(id) = avatar.filter(|id| avatar_id(id)) {
            if id != self.avatar {
                self.change_avatar(&id)
            }
            self.query_avatar_known = true;
        } else {
            self.query_avatar_known = false;
            access.avatar_name = None;
            access.manifest.clear();
            access.products.clear();
            access.calibration.clear();
        }
        if self.access.calibration != access.calibration {
            self.replace_calibration(&access.calibration);
            self.generation += 1;
        }
        let mut manifest_changed = self.access.manifest != access.manifest;
        if manifest_changed {
            self.replace_manifest(&access.manifest);
        }
        if self.access.products != access.products {
            self.replace_products(&access.products);
            manifest_changed = true;
        }
        // Re-uploading can remove or retype parameters without changing the ID.
        // Treat each complete tree as a fresh set of supported names.
        self.tree_revision += 1;
        if self.access.extra != access.extra
            || self.access.dolly_import != access.dolly_import
            || self.access.change_avatar != access.change_avatar
            || self.access.eye_height_writable != access.eye_height_writable
            || self.access.writable != access.writable
            || access.writable.iter().any(|p| {
                self.observed
                    .get(p)
                    .zip(params.get(p))
                    .is_some_and(|(old, new)| !same_type(old, new))
            })
        {
            self.generation += 1;
        }
        self.access = access;
        if let Some(mode) = self
            .access
            .signal("/usercamera/Mode")
            .and_then(Value::as_i64)
            .and_then(|n| i32::try_from(n).ok())
        {
            self.camera_mode(mode);
        }
        self.observed = params
            .into_iter()
            .filter(|(k, v)| param(k) && (v.is_boolean() || v.is_number()))
            .take(2048)
            .collect();
        for (k, v) in &self.observed {
            if v.is_number() && !self.params.contains_key(k) {
                self.initial.entry(k.clone()).or_insert_with(|| v.clone());
            }
        }
        // Releasing a held control can produce a final local echo. Remove
        // obsolete echoes after releasing, before presenting the new tree.
        if manifest_changed {
            self.sync();
        } else {
            self.choose();
        }
        self.params
            .retain(|k, v| self.observed.get(k).is_some_and(|new| same_type(new, v)));
        for (k, v) in &self.observed {
            self.params.entry(k.clone()).or_insert_with(|| v.clone());
        }
        // A full read can recover missed OSC changes. Keep local echoes for
        // bound controls and write-only parameters, which may be unsynced.
        let changes: Vec<_> = self
            .expressions()
            .filter(|(name, _)| !self.access.unknown.contains(*name))
            .filter(|(name, value)| self.params.get(*name) != Some(*value))
            .map(|(name, value)| (name.to_owned(), value.clone()))
            .collect();
        self.params.extend(changes);
        self.initialize_stream_output();
    }

    pub fn disconnected(&mut self) {
        self.stop_pose();
        self.online = false;
        self.camera_open = false;
        self.viewpoint = viewpoint::Viewpoint::default();
        self.requested_camera_mode = None;
        self.last_rx = None;
        self.change_avatar("");
        self.target = LaunchProfile::ports(self.source).0;
    }

    pub(crate) fn connected(&self) -> bool {
        self.online || self.last_rx.is_some_and(|t| t.elapsed().as_secs() < 8)
    }
}
