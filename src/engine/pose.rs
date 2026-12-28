//! An explicit session owns either the OSC trackers or a prepared avatar.
//! Preview and file operations are pure with respect to OSC. Late pointer
//! events may update a live session, but can never start or resurrect one.
use super::*;
use crate::pose::{Frame, Rig, output::*};
use serde::{Deserialize, Serialize};

const EMOTE: &str = "VRCEmote";
const TRACKER: &str = "/tracking/trackers/";
const HEARTBEAT: Duration = Duration::from_millis(500);

#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Output {
    Trackers,
    Avatar,
    Emote,
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Owner {
    Panel,
    Mcp(Instant),
}

#[derive(Default)]
pub(super) struct Posing {
    serial: u64,
    active: Option<Session>,
    rig: Rig,
    revision: u64,
}

impl Posing {
    pub(super) fn active(&self) -> bool {
        self.active.is_some()
    }
}

struct Session {
    generation: u64,
    owner: Owner,
    mode: Output,
    count: usize,
    height: f32,
    emote: i32,
    values: Vec<(String, Vec<Arg>)>,
    beat: bool,
    last: Instant,
    refreshed: Instant,
}

fn parameter(name: &str) -> String {
    format!("{PREFIX}{name}")
}

impl Session {
    fn packets(&self, rig: &Rig, frame: &Frame) -> Vec<(String, Vec<Arg>)> {
        match self.mode {
            Output::Trackers => {
                let mut packets = Vec::with_capacity(self.count * 2);
                for (id, (p, r)) in rig
                    .trackers(frame, self.count, self.height)
                    .into_iter()
                    .enumerate()
                {
                    for (key, v) in [("position", p), ("rotation", r)] {
                        packets.push((
                            format!("{TRACKER}{}/{key}", id + 1),
                            v.array().map(Arg::Float).to_vec(),
                        ));
                    }
                }
                packets
            }
            Output::Avatar => {
                let m = rig.channels(frame);
                channels()
                    .map(|i| (format!("{PREFIX}{RECEIVER}{i}"), vec![Arg::Float(m[i])]))
                    .collect()
            }
            Output::Emote => vec![(parameter(EMOTE), vec![Arg::Int(self.emote)])],
        }
    }
}

impl Engine {
    pub(super) fn replace_calibration(&mut self, parts: &BTreeSet<String>) {
        self.stop_pose();
        let rig = (1..=MAX_POSE_PARTS)
            .contains(&parts.len())
            .then(|| menu::unpack(POSE_PREFIX, parts.iter(), parts.len(), 16384).ok())
            .flatten()
            .and_then(|bytes| Rig::calibrated(&bytes));
        self.posing.rig = rig.unwrap_or_default();
        self.posing.revision += 1;
    }

    pub(super) fn pose_preview(&self, request: &Value) -> Res<Value> {
        self.posing.rig.preview(request, self.posing.revision)
    }

    fn pose_writable(&self, mode: Output) -> bool {
        if mode == Output::Trackers {
            // Older clients and manual ports may not report VRMode.
            return self.simulation
                || !self
                    .observed
                    .get("VRMode")
                    .is_some_and(|v| v == 0 || v == false);
        }
        if !self.online || self.avatar.is_empty() || !self.query_avatar_known {
            return false;
        }
        let typed = |name: &str, test: fn(&Value) -> bool| {
            self.access.writable.contains(name) && self.observed.get(name).is_some_and(test)
        };
        if mode == Output::Emote {
            return typed(EMOTE, Value::is_i64)
                && !self
                    .reserved_addresses()
                    .any(|p| p.strip_prefix(PREFIX) == Some(EMOTE));
        }
        typed(ENABLE, Value::is_boolean)
            && typed(BEAT, Value::is_boolean)
            && !self.reserved_addresses().any(|p| {
                p.strip_prefix(PREFIX)
                    .is_some_and(|s| s.starts_with(RECEIVER))
            })
            && channels().all(|i| typed(&format!("{RECEIVER}{i}"), Value::is_f64))
    }

    pub(super) fn pose_status(&self) -> Value {
        let live = self.posing.active.as_ref();
        let number = |name: &str| {
            self.observed
                .get(name)
                .filter(|_| !self.access.unknown.contains(name))?
                .as_f64()
        };
        let eye = self
            .access
            .signal("/avatar/eyeheight")
            .and_then(Value::as_f64)
            .filter(|h| (0.1..=100.).contains(h))
            .or_else(|| number("EyeHeightAsMeters").filter(|h| (0.1..=100.).contains(h)));
        let factor = number("ScaleFactor").filter(|s| (0.01..=100.).contains(s));
        // Tracking space uses real-world metres. Only the avatar measurements
        // shown in the editor follow the user's in-game scale.
        let scale = if self.posing.rig.has_calibration() {
            factor.or_else(|| {
                eye.zip(self.posing.rig.eye_height())
                    .map(|(v, h)| v / f64::from(h))
            })
        } else {
            eye.map(|v| v / 1.605).or(factor)
        }
        .unwrap_or(1.);
        json!({
            "name":self.access.avatar_name,
            "id":self.query_avatar_known.then_some(&self.avatar),
            "eyeHeight":eye, "scale":scale, "rigRevision": self.posing.revision,
            "calibrated":self.posing.rig.has_calibration(),
            "avatar":self.pose_writable(Output::Avatar),
            "trackers":self.pose_writable(Output::Trackers),
            "emote":self.pose_writable(Output::Emote),
            "mode":live.map(|p|p.mode),
            "session":live.map(|_|self.posing.serial),
            "remote":live.is_some_and(|p|matches!(p.owner,Owner::Mcp(_)))
        })
    }

    pub(super) fn pose_busy(&self, path: &str) -> bool {
        self.posing.active.as_ref().is_some_and(|p| match p.mode {
            Output::Trackers => path.starts_with(TRACKER),
            Output::Avatar => path
                .strip_prefix(PREFIX)
                .is_some_and(|name| name.starts_with(RECEIVER)),
            Output::Emote => path.strip_prefix(PREFIX) == Some(EMOTE),
        })
    }

    fn check_pose_target(&self, generation: u64) -> Res<()> {
        if generation != self.generation
            || !self.connected()
            || self.paused
            || !self.wants_osc()
            || self.socket.is_none()
        {
            return Err("Pose output unavailable or avatar changed".into());
        }
        Ok(())
    }

    pub(super) fn begin_pose(&mut self, request: &Value, owner: Owner) -> Res<Value> {
        self.check_pose_target(request["generation"].as_u64().ok_or("Missing generation")?)?;
        if self.studio.playing() {
            return Err("Stop the active timeline before starting pose output".into());
        }
        let mode: Output =
            serde_json::from_value(request["mode"].clone()).map_err(|e| e.to_string())?;
        if !self.pose_writable(mode) {
            return Err(
                "This avatar or play mode does not support the selected pose output".into(),
            );
        }
        let frame = self.posing.rig.solve(request)?;
        let count = request
            .get("count")
            .map_or(Some(8), Value::as_u64)
            .ok_or("Expected tracker count")?;
        let height = request.get("height").map_or(Ok(1.7), wire::float)?;
        let emote = request
            .get("emote")
            .map_or(Some(1), Value::as_i64)
            .ok_or("Expected emote number")?;
        if !matches!(count, 3 | 4 | 6 | 8)
            || !(0.5..=3.).contains(&height)
            || !(1..=8).contains(&emote)
        {
            return Err("Invalid pose output options".into());
        }
        if self.posing.active.is_some() {
            return Err("Stop the current pose first".into());
        }
        if mode == Output::Emote && self.params.get(EMOTE).is_some_and(|v| v != 0) {
            return Err("Another emote is playing".into());
        }
        let now = Instant::now();
        let mut session = Session {
            generation: self.generation,
            owner,
            mode,
            count: count as usize,
            height,
            emote: emote as i32,
            values: Vec::new(),
            beat: false,
            last: now,
            refreshed: now,
        };
        session.values = session.packets(&self.posing.rig, &frame);
        for (path, args) in &session.values {
            self.send(path, args.clone())?;
        }
        if mode == Output::Avatar {
            self.send(&parameter(BEAT), vec![Arg::Bool(false)])?;
            self.send(&parameter(ENABLE), vec![Arg::Bool(true)])?;
        }
        if owner == Owner::Panel {
            self.ui_last = now;
        }
        self.posing.serial += 1;
        self.posing.active = Some(session);
        Ok(self.pose_status())
    }

    pub(super) fn pose_update(&mut self, request: &Value) -> Res<Value> {
        let frame = self.posing.rig.solve(request)?;
        let session = self
            .posing
            .active
            .as_ref()
            .filter(|p| {
                p.owner == Owner::Panel
                    && p.mode != Output::Emote
                    && request["session"].as_u64() == Some(self.posing.serial)
            })
            .ok_or("Pose session ended")?;
        self.check_pose_target(session.generation)?;
        if !self.pose_writable(session.mode) {
            self.stop_pose();
            return Err("Pose output no longer available".into());
        }
        let values = session.packets(&self.posing.rig, &frame);
        let prior = std::mem::take(&mut self.posing.active.as_mut().unwrap().values);
        for ((path, args), (_, old)) in values.iter().zip(prior) {
            if *args != old
                && let Err(err) = self.send(path, args.clone())
            {
                self.stop_pose();
                return Err(err);
            }
        }
        self.posing.active.as_mut().unwrap().values = values;
        self.ui_last = Instant::now();
        Ok(Value::Null)
    }

    pub(super) fn forget_pose(&mut self) {
        // /avatar/change means the previous avatar already disappeared.
        self.posing.active = None;
        if self.posing.rig.has_calibration() {
            self.posing.rig = Rig::default();
            self.posing.revision += 1;
        }
    }

    pub(super) fn stop_pose(&mut self) {
        if let Some(session) = self.posing.active.take() {
            match session.mode {
                // A zero position would pin everything to the floor. VRChat
                // releases trackers on its own after it stops hearing them.
                Output::Trackers => (),
                Output::Avatar => {
                    let _ = self.send(&parameter(ENABLE), vec![Arg::Bool(false)]);
                }
                Output::Emote => {
                    if self.params.get(EMOTE).is_some_and(|v| v == session.emote) {
                        let _ = self.send(&parameter(EMOTE), vec![Arg::Int(0)]);
                    }
                }
            }
        }
    }

    pub(super) fn stop_remote_pose(&mut self) {
        if self
            .posing
            .active
            .as_ref()
            .is_some_and(|p| matches!(p.owner, Owner::Mcp(_)))
        {
            self.stop_pose();
        }
    }

    pub(super) fn tick_pose(&mut self, now: Instant) {
        let Some(session) = self.posing.active.as_ref() else {
            return;
        };
        let expired = match session.owner {
            Owner::Panel => now.duration_since(self.ui_last) > Duration::from_millis(1500),
            Owner::Mcp(until) => now >= until,
        };
        if expired || self.check_pose_target(session.generation).is_err() {
            return self.stop_pose();
        }
        let period = if session.mode == Output::Trackers {
            Duration::from_millis(80)
        } else {
            HEARTBEAT
        };
        if now.duration_since(session.last) < period {
            return;
        }
        if !self.pose_writable(session.mode) {
            return self.stop_pose();
        }
        let port = self.port();
        let Some(socket) = self.socket.as_ref() else {
            return;
        };
        let session = self.posing.active.as_mut().unwrap();
        session.last = now;
        if session.mode == Output::Emote {
            return;
        }
        // Send unchanged frames directly, like gaze repeats. They shouldn't
        // consume the monitor or keep incrementing the MCP state stamp.
        if session.mode == Output::Trackers
            || now.duration_since(session.refreshed) >= Duration::from_secs(2)
        {
            for (path, args) in &session.values {
                if wire::transmit(socket, port, path, args.clone()).is_err() {
                    return self.stop_pose();
                }
            }
            session.refreshed = now;
        }
        if session.mode == Output::Avatar {
            session.beat = !session.beat;
            if wire::transmit(
                socket,
                port,
                &parameter(BEAT),
                vec![Arg::Bool(session.beat)],
            )
            .is_err()
            {
                self.stop_pose();
            }
        }
    }
}
