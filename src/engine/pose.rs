//! An explicit session owns either the OSC trackers or a prepared avatar.
//! Preview and file operations are pure with respect to OSC. Late pointer
//! events may update a live session, but can never start or resurrect one.
use super::*;
use crate::pose::{Frame, Rig, V, clip::Clip, output::*};
use serde::{Deserialize, Serialize};

const EMOTE: &str = "VRCEmote";
const TRACKER: &str = "/tracking/trackers/";
const PLAYBACK: Duration = Duration::from_millis(33);
const HEARTBEAT: Duration = Duration::from_millis(500);
/// VRChat has to see the parameter return to zero between two emotes. A body
/// pose hides the Action layer as it ends, which would also hide an emote
/// started at that moment.
const EMOTE_GAP: Duration = Duration::from_millis(200);
/// The camera follows once the height rests, as VRChat measures the head only once.
const VIEW_REST: Duration = Duration::from_millis(300);
/// The receiver reaches from the floor to about twice the standing height.
const MAX_SHIFT: f32 = 0.9;
/// These move the player, by button or by axis.
const WALK: [&str; 6] = [
    "/input/MoveForward",
    "/input/MoveBackward",
    "/input/MoveLeft",
    "/input/MoveRight",
    "/input/Vertical",
    "/input/Horizontal",
];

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
    /// Started with one click. It runs until stopped, even while the game
    /// covers the window and the page sleeps.
    Library,
    Mcp(Instant),
}

#[derive(Default)]
pub(super) struct Posing {
    serial: u64,
    active: Option<Session>,
    rig: Rig,
    revision: u64,
    /// Tracker count and height, once the panel sent to trackers.
    trackers: Option<(usize, f32)>,
    /// An emote waiting for VRChat to see the previous one end.
    queued: Option<(String, Instant)>,
    /// Moves the body in every pose, in shares of the hip height: to the
    /// avatar's right, up and forward.
    shift: V,
    shifted: Option<Instant>,
}

impl Posing {
    pub(super) fn active(&self) -> bool {
        self.active.is_some()
    }
}

struct Playback {
    name: String,
    clip: Option<Clip>,
    started: Instant,
    sent: Instant,
    /// Ends after this many rounds, or never at zero.
    times: u8,
}

impl Playback {
    fn finished(&self, now: Instant) -> bool {
        self.times > 0
            && self.clip.as_ref().is_some_and(|clip| {
                now.duration_since(self.started).as_millis()
                    >= u128::from(clip.duration()) * u128::from(self.times)
            })
    }

    fn position(&self, now: Instant) -> u32 {
        let elapsed = now.duration_since(self.started).as_millis();
        self.clip
            .as_ref()
            .map_or(0, |clip| (elapsed % u128::from(clip.duration())) as u32)
    }
}

struct Session {
    playback: Option<Playback>,
    generation: u64,
    /// The slots of the receiver that this avatar has.
    channels: Vec<usize>,
    owner: Owner,
    mode: Output,
    count: usize,
    height: f32,
    emote: i32,
    values: Vec<(String, Vec<Arg>)>,
    /// The pose before the height is added.
    frame: Frame,
    /// The last value of VIEW, and the place it was sent for.
    view: (i32, V),
    beat: bool,
    /// Sync: stays on while the page sleeps, until it is turned off.
    keep: bool,
    /// The avatar walks by itself, and takes the pose again when it stops.
    walking: bool,
    last: Instant,
    refreshed: Instant,
}

fn parameter(name: &str) -> String {
    format!("{PREFIX}{name}")
}

impl Session {
    fn packets(&self, rig: &Rig, frame: &Frame, shift: V) -> Vec<(String, Vec<Arg>)> {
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
                // Another program states the exact pose it wants.
                let shift = if matches!(self.owner, Owner::Mcp(_)) {
                    V::default()
                } else {
                    shift
                };
                let m = rig.channels(frame, shift);
                self.channels
                    .iter()
                    .map(|&i| (format!("{PREFIX}{RECEIVER}{i}"), vec![Arg::Float(m[i])]))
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
            && !self.pose_groups().is_empty()
    }

    /// The parts that the avatar was built to receive. Each comes with all its slots.
    fn pose_groups(&self) -> Vec<(&'static str, Vec<usize>)> {
        GROUPS
            .iter()
            .map(|(name, slots)| {
                (
                    *name,
                    slots.iter().flat_map(|&(a, b)| a..b).collect::<Vec<_>>(),
                )
            })
            .filter(|(_, slots)| {
                slots.iter().all(|i| {
                    let name = format!("{RECEIVER}{i}");
                    self.access.writable.contains(&name)
                        && self.observed.get(&name).is_some_and(Value::is_f64)
                })
            })
            .collect()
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
            "shared":self.access.writable.contains(SHARED),
            "parts":self.pose_groups().into_iter().map(|(name, _)| name).collect::<Vec<_>>(),
            "hidden":GROUPS.iter().map(|(name, _)| *name)
                .filter(|name| self.access.writable.contains(&format!("{HIDDEN}{name}"))).collect::<Vec<_>>(),
            "joints":!self.access.writable.contains(SHARED) || self.access.writable.contains(JOINTS),
            "trackers":self.pose_writable(Output::Trackers),
            "emote":self.pose_writable(Output::Emote),
            "externalEmote":self.external_emote(),
            "mode":live.map(|p|p.mode),
            "session":live.map(|_|self.posing.serial),
            "clip":live.and_then(|p|p.playback.as_ref()).map(|p|&p.name),
            "position":live.and_then(|p|p.playback.as_ref()).map(|p|p.position(Instant::now())),
            "shift":self.posing.shift, "maxShift":MAX_SHIFT, "view":self.view_writable(),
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

    /// VRChat can restore a saved emote without restoring a VRCQ session.
    /// It can coexist with a body pose, which must keep running on reset.
    fn external_emote(&self) -> Option<u8> {
        let number = self.params.get(EMOTE)?.as_u64()?;
        if !(1..=8).contains(&number)
            || self.access.unknown.contains(EMOTE)
            || !self.pose_writable(Output::Emote)
            || self.studio.playing()
            || self
                .posing
                .active
                .as_ref()
                .is_some_and(|p| p.mode == Output::Emote || matches!(p.owner, Owner::Mcp(_)))
        {
            return None;
        }
        Some(number as u8)
    }

    /// Only an explicit press on the matching emote may clear an external value.
    pub(super) fn reset_emote(&mut self, generation: u64, number: u8) -> Res<()> {
        self.check_pose_target(generation)?;
        if self.external_emote() != Some(number) {
            return Err("Emote unavailable or changed".into());
        }
        self.send(&parameter(EMOTE), vec![Arg::Int(0)])?;
        self.posing.queued = None;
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
        let mut channels: Vec<_> = self
            .pose_groups()
            .into_iter()
            .flat_map(|(_, slots)| slots)
            .collect();
        channels.sort_unstable();
        let mut session = Session {
            playback: None,
            generation: self.generation,
            channels,
            owner,
            mode,
            count: count as usize,
            height,
            emote: emote as i32,
            values: Vec::new(),
            frame: frame.clone(),
            view: (0, V::default()),
            beat: false,
            keep: request["keep"] == true,
            walking: false,
            last: now,
            refreshed: now,
        };
        session.values = session.packets(&self.posing.rig, &frame, self.posing.shift);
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
        if mode == Output::Trackers && !matches!(owner, Owner::Mcp(_)) {
            self.posing.trackers = Some((session.count, height));
        }
        self.posing.shifted = Some(now);
        self.posing.serial += 1;
        self.posing.active = Some(session);
        Ok(self.pose_status())
    }

    /// Loops a clip, or holds an emote. Switching clips keeps the output running.
    pub(super) fn play_pose(&mut self, request: &Value) -> Res<Value> {
        let name = request["name"]
            .as_str()
            .filter(|name| !name.is_empty() && name.len() <= 300)
            .ok_or("Missing name")?
            .to_owned();
        let mode: Output =
            serde_json::from_value(request["mode"].clone()).map_err(|e| e.to_string())?;
        let clip = match mode {
            Output::Emote => None,
            _ => Some(Clip::parse(&request["clip"])?),
        };
        self.check_pose_target(request["generation"].as_u64().ok_or("Missing generation")?)?;
        let running = self.posing.active.as_ref().map(|p| (p.owner, p.mode));
        if matches!(running, Some((Owner::Mcp(_), _))) {
            return Err("Stop the current pose first".into());
        }
        if !self.pose_writable(mode) {
            return Err(
                "This avatar or play mode does not support the selected pose output".into(),
            );
        }
        if clip.is_none() || !running.is_some_and(|(_, active)| active == mode) {
            self.stop_pose();
            let mut start = request.clone();
            if let Some(clip) = &clip {
                start["frame"] = json!(clip.at(0));
            }
            self.begin_pose(&start, Owner::Library)?;
        } else {
            self.posing.serial += 1;
        }
        let now = Instant::now();
        let session = self.posing.active.as_mut().ok_or("Pose session ended")?;
        session.owner = Owner::Library;
        session.playback = Some(Playback {
            name,
            clip,
            started: now,
            sent: now,
            times: request["times"]
                .as_u64()
                .and_then(|n| n.try_into().ok())
                .unwrap_or(0),
        });
        Ok(self.pose_status())
    }

    /// Sync holds the last frame until the panel sends the next one.
    fn end_clip(&mut self) {
        match self.posing.active.as_mut() {
            Some(session) if session.keep && session.mode != Output::Emote => {
                session.playback = None;
                session.owner = Owner::Panel;
                self.posing.serial += 1;
            }
            _ => self.stop_pose(),
        }
    }

    /// A key plays an animation as a click in the list does, and stops it again.
    /// With a number of times, another press starts it over.
    pub(super) fn toggle_pose(&mut self, name: String, times: u8) -> Res<()> {
        self.posing.queued = None;
        let live = self.posing.active.as_ref();
        if live.is_some_and(|p| matches!(p.owner, Owner::Mcp(_))) {
            return Err("Stop the current pose first".into());
        }
        let running = live.map(|p| p.mode);
        if live
            .and_then(|p| p.playback.as_ref())
            .is_some_and(|p| p.name == name && (times == 0 || p.clip.is_none()))
        {
            self.end_clip();
            return Ok(());
        }
        let mut request = json!({"name":name,"generation":self.generation,"times":times});
        let body = matches!(running, Some(Output::Avatar | Output::Trackers))
            || self.pose_writable(Output::Avatar)
            || self.posing.trackers.is_some() && self.pose_writable(Output::Trackers);
        let emote = match name.strip_prefix("e-") {
            Some(number) => number.parse().ok(),
            None if body => None,
            None => name
                .strip_prefix("b-")
                .and_then(crate::pose::library::emote),
        };
        if let Some(number) = emote {
            if running != Some(Output::Emote) && self.params.get(EMOTE).is_some_and(|v| v != 0) {
                return self.reset_emote(self.generation, number);
            }
            if matches!(running, Some(Output::Emote | Output::Avatar)) {
                self.stop_pose();
                self.posing.queued = Some((name, Instant::now() + EMOTE_GAP));
                return Ok(());
            }
            request["mode"] = json!(Output::Emote);
            request["emote"] = json!(number);
        } else {
            // Trackers need calibration in the game, so the panel comes first.
            let mode = match running {
                Some(mode @ (Output::Avatar | Output::Trackers)) => mode,
                _ if self.pose_writable(Output::Avatar) => Output::Avatar,
                _ => Output::Trackers,
            };
            if mode == Output::Trackers {
                let (count, height) = self.posing.trackers.ok_or("Trackers are not set up")?;
                request["count"] = json!(count);
                request["height"] = json!(height);
            }
            request["mode"] = json!(mode);
            request["clip"] = json!(Clip::named(&self.root, &name)?);
        }
        self.play_pose(&request).map(|_| ())
    }

    /// Sends the next frame of a clip. Like repeats, it bypasses the monitor.
    fn advance_pose(&mut self, now: Instant) -> bool {
        let port = self.port();
        let (Some(session), Some(socket)) = (self.posing.active.as_mut(), self.socket.as_ref())
        else {
            return true;
        };
        let Some(playback) = session.playback.as_mut() else {
            return true;
        };
        let Some(clip) = &playback.clip else {
            return true;
        };
        if now.duration_since(playback.sent) < PLAYBACK {
            return true;
        }
        playback.sent = now;
        let frame = clip.at(playback.position(now));
        let values = session.packets(&self.posing.rig, &frame, self.posing.shift);
        session.frame = frame;
        let sent = values
            .iter()
            .zip(&session.values)
            .filter(|((_, args), (_, old))| args != old)
            .all(|((path, args), _)| wire::transmit(socket, port, path, args.clone()).is_ok());
        session.values = values;
        sent
    }

    pub(super) fn pose_update(&mut self, request: &Value) -> Res<Value> {
        let frame = self.posing.rig.solve(request)?;
        let session = self
            .posing
            .active
            .as_ref()
            .filter(|p| {
                matches!(p.owner, Owner::Panel | Owner::Library)
                    && p.mode != Output::Emote
                    && request["session"].as_u64() == Some(self.posing.serial)
            })
            .ok_or("Pose session ended")?;
        self.check_pose_target(session.generation)?;
        if !self.pose_writable(session.mode) {
            self.stop_pose();
            return Err("Pose output no longer available".into());
        }
        self.pose_changed(frame)?;
        let session = self.posing.active.as_mut().unwrap();
        // An edit in the panel takes over from the clip.
        session.owner = Owner::Panel;
        session.playback = None;
        self.ui_last = Instant::now();
        Ok(Value::Null)
    }

    /// Sends what differs from the last packets of the running session.
    fn pose_changed(&mut self, frame: Frame) -> Res<()> {
        let Some(session) = self.posing.active.as_mut() else {
            return Ok(());
        };
        let values = session.packets(&self.posing.rig, &frame, self.posing.shift);
        session.frame = frame;
        let prior = std::mem::replace(&mut session.values, values.clone());
        for ((path, args), (_, old)) in values.iter().zip(prior) {
            if *args != old
                && let Err(err) = self.send(path, args.clone())
            {
                self.stop_pose();
                return Err(err);
            }
        }
        Ok(())
    }

    /// Moves the body in every pose. The camera follows in `tick_view`.
    pub(super) fn shift_pose(&mut self, request: &Value) -> Res<Value> {
        let shift = V::deserialize(&request["value"]).map_err(|e| e.to_string())?;
        let reach = -MAX_SHIFT..=MAX_SHIFT;
        if !shift.array().iter().all(|n| reach.contains(n)) {
            return Err("Position out of range".into());
        }
        if shift != self.posing.shift {
            self.posing.shift = shift;
            self.posing.shifted = Some(Instant::now());
            if let Some(session) = self
                .posing
                .active
                .as_ref()
                .filter(|p| p.mode == Output::Avatar)
            {
                let frame = session.frame.clone();
                self.pose_changed(frame)?;
            }
        }
        Ok(self.pose_status())
    }

    /// Avatars built before the height control have no such parameter.
    fn view_writable(&self) -> bool {
        self.access.writable.contains(VIEW) && self.observed.get(VIEW).is_some_and(Value::is_i64)
    }

    fn tick_view(&mut self, now: Instant) {
        let shift = self.posing.shift;
        let rested = self
            .posing
            .shifted
            .is_some_and(|at| now.duration_since(at) >= VIEW_REST);
        let Some(session) = self.posing.active.as_ref().filter(|p| {
            rested
                && p.mode == Output::Avatar
                && !matches!(p.owner, Owner::Mcp(_))
                && p.view.1 != shift
        }) else {
            return;
        };
        if !self.view_writable() {
            return;
        }
        let step = match session.view.0 {
            _ if shift == V::default() => 0,
            1 => 2,
            _ => 1,
        };
        if self.send(&parameter(VIEW), vec![Arg::Int(step)]).is_ok()
            && let Some(session) = self.posing.active.as_mut()
        {
            session.view = (step, shift);
        }
    }

    /// A pose covers the whole body, so its legs would slide along. Let go of
    /// the avatar while the player moves. True while there is nothing to send.
    fn walk_pose(&mut self, now: Instant) -> Res<bool> {
        let walking = WALK.iter().any(|path| self.held.contains_key(*path));
        let Some(session) = self.posing.active.as_mut().filter(|p| {
            p.mode == Output::Avatar
                    && !matches!(p.owner, Owner::Mcp(_))
                    // Fingers alone are not in the way.
                    && p.channels.iter().any(|&i| !(55..95).contains(&i))
        }) else {
            return Ok(false);
        };
        if session.walking == walking {
            return Ok(walking);
        }
        session.walking = walking;
        if walking {
            let view = std::mem::take(&mut session.view);
            if view.0 != 0 {
                self.send(&parameter(VIEW), vec![Arg::Int(0)])?;
            }
            self.send(&parameter(ENABLE), vec![Arg::Bool(false)])?;
            return Ok(true);
        }
        session.beat = false;
        session.last = now;
        session.refreshed = now;
        for (path, args) in session.values.clone() {
            self.send(&path, args)?;
        }
        self.send(&parameter(BEAT), vec![Arg::Bool(false)])?;
        self.send(&parameter(ENABLE), vec![Arg::Bool(true)])?;
        self.posing.shifted = Some(now);
        Ok(false)
    }

    pub(super) fn forget_pose(&mut self) {
        // /avatar/change means the previous avatar already disappeared.
        self.posing.queued = None;
        self.posing.active = None;
        if self.posing.rig.has_calibration() {
            self.posing.rig = Rig::default();
            self.posing.revision += 1;
        }
    }

    pub(super) fn stop_pose(&mut self) {
        self.posing.queued = None;
        if let Some(session) = self.posing.active.take() {
            match session.mode {
                // A zero position would pin everything to the floor. VRChat
                // releases trackers on its own after it stops hearing them.
                Output::Trackers => (),
                Output::Avatar => {
                    if session.view.0 != 0 {
                        let _ = self.send(&parameter(VIEW), vec![Arg::Int(0)]);
                    }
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
        if self
            .posing
            .queued
            .as_ref()
            .is_some_and(|(_, at)| now >= *at)
            && let Some((name, _)) = self.posing.queued.take()
            // An emote that arrived during the gap was never pressed to stop it.
            && self.params.get(EMOTE).is_some_and(|v| v == 0)
        {
            // Only emotes wait here, and they are not counted.
            let _ = self.toggle_pose(name, 0);
        }
        let Some(session) = self.posing.active.as_ref() else {
            return;
        };
        let expired = match session.owner {
            Owner::Panel => {
                !session.keep && now.duration_since(self.ui_last) > Duration::from_millis(1500)
            }
            Owner::Library => false,
            Owner::Mcp(until) => now >= until,
        };
        if expired || self.check_pose_target(session.generation).is_err() {
            return self.stop_pose();
        }
        if (session.playback.as_ref()).is_some_and(|playback| playback.finished(now)) {
            self.end_clip();
            if self.posing.active.is_none() {
                return;
            }
        }
        match self.walk_pose(now) {
            Ok(false) => (),
            Ok(true) => return,
            Err(_) => return self.stop_pose(),
        }
        if !self.advance_pose(now) {
            return self.stop_pose();
        }
        self.tick_view(now);
        let Some(session) = self.posing.active.as_ref() else {
            return;
        };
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
