//! MCP runs on the OSC worker. A remote press has its own deadline and never
//! extends a panel heartbeat or takes over a physical or panel press.
use super::*;
use crate::mcp::{Action, Tools};
use std::path::Path;

impl Engine {
    pub(crate) fn mcp_config(&self) -> Option<(u16, &Path)> {
        self.config
            .mcp
            .then_some((self.config.mcp_port, &self.root))
    }

    pub(crate) fn mcp_tools(&self) -> Tools {
        let writable = self
            .unbound_parameters()
            .map(|(name, value)| (format!("{PREFIX}{name}"), value));
        Tools::new(&self.avatar, &self.active, writable, &self.access)
    }

    pub(crate) fn generation(&self) -> u64 {
        self.generation
    }

    pub(crate) fn state_stamp(&self) -> crate::mcp::Stamp {
        (
            self.generation,
            self.tree_revision,
            self.rx,
            self.tx,
            self.paused,
            self.connected(),
            self.receive,
            self.port(),
            self.studio.revision(),
            self.posing.active(),
        )
    }

    pub(crate) fn mcp_state(&self, prefix: &str) -> Value {
        let params: BTreeMap<_, _> = self
            .observed
            .iter()
            .filter(|(p, _)| p.starts_with(prefix) && !self.access.unknown.contains(*p))
            .collect();
        json!({
            "avatar":self.avatar, "connected":self.connected(), "osc":self.wants_osc(),
            "paused":self.paused, "cameraOpen":self.camera_open, "simulation":self.simulation, "generation":self.generation,
            "gimmicksPausedByCamera":self.camera_pauses_gimmicks(),
            "rx":self.rx, "tx":self.tx, "receive":self.receive, "remote":self.port(),
            "params":params, "telemetry":self.access.telemetry, "disabledProfiles":self.disabled,
            "mcpHeld":self.timed.keys().collect::<Vec<_>>(),
            "timeline":self.studio.status(),"pose":self.pose_status(), "dollyImport":self.access.dolly_import
        })
    }

    pub(super) fn take_over(&mut self, addr: &str) {
        if self.timed.contains_key(addr) {
            self.release_address(addr);
        }
    }

    pub(super) fn expire_remote(&mut self, now: Instant) {
        if self.timed.is_empty() {
            return;
        }
        let expired: Vec<_> = self
            .timed
            .iter()
            .filter(|(_, until)| now >= **until || !self.connected())
            .map(|(p, _)| p.clone())
            .collect();
        for addr in expired {
            self.release_address(&addr);
        }
    }

    pub(crate) fn release_remote(&mut self) {
        self.stop_remote_pose();
        self.release_timed();
    }

    pub(super) fn release_timed(&mut self) {
        for addr in std::mem::take(&mut self.timed).into_keys() {
            self.release_address(&addr);
        }
    }

    fn check_owner(&self, addr: &str) -> Res<()> {
        if self.flight_axis(addr)
            || (self.held.contains_key(addr) && !self.timed.contains_key(addr))
        {
            return Err("Control is in use on the panel or keyboard".into());
        }
        Ok(())
    }

    pub(crate) fn call_tool(&mut self, action: &Action, args: &Value) -> Res<Value> {
        match action {
            Action::PosePreview => return self.pose_preview(args),
            Action::PoseSend => {
                let duration = Duration::from_millis(args["duration_ms"].as_u64().unwrap_or(3000));
                return self.begin_pose(args, pose::Owner::Mcp(Instant::now() + duration));
            }
            Action::State => return Ok(self.mcp_state(args["prefix"].as_str().unwrap_or(""))),
            Action::Stop => {
                self.stop_studio();
                self.release_remote();
                return Ok(json!({"released":true}));
            }
            Action::Studio(command) => return self.studio_command(command, args),
            _ => {}
        }
        if self.studio.playing() {
            return Err("Stop the active timeline before sending individual controls".into());
        }
        if self.paused || !self.wants_osc() || self.socket.is_none() || !self.connected() {
            return Err("VRChat OSC is disconnected, off or paused".into());
        }
        if self.camera_pauses_gimmicks()
            && (matches!(action, Action::Control(_) | Action::Shortcut(..))
                || matches!(action, Action::Hold(path, ..) if path.starts_with(PREFIX)))
        {
            return Err("Gimmicks are paused while the camera is open".into());
        }
        let ms = args["duration_ms"].as_u64().unwrap_or(200);
        let deadline = Instant::now() + Duration::from_millis(ms);
        let value = &args["value"];
        match action {
            Action::Hold(path, down, up) => {
                self.check_owner(path)?;
                let down = if matches!(down, Arg::Float(_)) && !value.is_null() {
                    Arg::Float(wire::float(value)?)
                } else {
                    down.clone()
                };
                if ms == 0 || down == Arg::Float(0.) {
                    self.take_over(path);
                    return Ok(json!({"released":path}));
                }
                if path == "/input/Horizontal" {
                    self.stop_step();
                }
                self.set_held(path, down, up.clone(), true)?;
                self.timed.insert(path.clone(), deadline);
            }
            Action::Shortcut(index, slot) => {
                let path = self.active[*index].control.address.clone();
                self.check_owner(&path)?;
                if *slot == 0 {
                    if ms == 0 {
                        self.take_over(&path);
                        return Ok(json!({"released":path}));
                    }
                    self.action(*index, Some(true), None, false)?;
                    self.timed.insert(path, deadline);
                } else {
                    if self
                        .actions
                        .get(&path)
                        .is_some_and(|s| s.pulse_end.is_some())
                    {
                        return Err("Previous pulse still active".into());
                    }
                    self.action(*index, None, Some(slot - 1), false)?;
                    // Let finish_pulses restore the modifier/rest before neutral.
                    self.timed.entry(path).or_insert(deadline);
                }
            }
            Action::Control(index) => {
                if let Some(b) = value.as_bool() {
                    let path = self.active[*index].control.address.clone();
                    self.send(&path, vec![Arg::Bool(b)])?;
                } else {
                    self.operate(*index, value)?;
                }
            }
            Action::Parameter(path, kind) => {
                if self.pose_busy(path) {
                    return Err("Stop pose output first".into());
                }
                let arg = match kind {
                    Kind::Toggle => Arg::Bool(value.as_bool().ok_or("Expected boolean")?),
                    Kind::Int => Arg::Int(value.as_i64().ok_or("Expected integer")? as i32),
                    Kind::Float => Arg::Float(wire::float(value)?),
                    Kind::Hold => unreachable!(),
                };
                self.send(path, vec![arg])?;
            }
            Action::Vector(path, fields) => {
                if self.pose_busy(path) {
                    return Err("Stop pose output first".into());
                }
                let values: Vec<_> = fields.iter().map(|k| args[*k].clone()).collect();
                self.send(path, wire::direct(path, &values)?)?;
                self.gaze.yield_to(path);
            }
            Action::Chat(immediate) => {
                self.dispatch(&json!({"op":"chat", "immediate":immediate,
                    "value":args["text"], "sound":args["sound"]}))?;
            }
            Action::ChangeAvatar => {
                let id = args["id"]
                    .as_str()
                    .filter(|id| avatar_id(id))
                    .ok_or("Expected an avtr_ ID")?;
                self.release_remote();
                self.send("/avatar/change", vec![Arg::String(id.into())])?;
            }
            Action::PoseSend
            | Action::PosePreview
            | Action::Stop
            | Action::State
            | Action::Studio(_) => unreachable!(),
        }
        Ok(json!({"status":"sent", "tx":self.tx, "simulation":self.simulation}))
    }
}
