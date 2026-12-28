//! A single, staged shot. Wall time gates the start. All cues then run on
//! the OSC worker's monotonic clock, even if the MCP client disconnects.
mod design;

use super::*;
use crate::mcp::Action;
use design::Plan;
use std::sync::Arc;
use time::{OffsetDateTime, format_description::well_known::Rfc3339};

#[derive(Default)]
pub(super) struct Studio {
    plan: Option<Arc<Plan>>,
    run: Option<Run>,
    phase: Option<&'static str>,
    error: String,
    revision: u64,
    photo: Option<(Instant, u64)>,
}

struct Run {
    plan: Arc<Plan>,
    schedule: Option<(OffsetDateTime, String)>,
    ready_at: Option<Instant>,
    start: Option<Instant>,
    next: usize,
    preview: bool,
    restore: BTreeMap<String, Arg>,
}

impl Studio {
    fn phase(&mut self, phase: &'static str) {
        self.phase = Some(phase);
        self.revision += 1;
    }
    pub(super) fn playing(&self) -> bool {
        self.run.is_some()
    }
    pub(super) fn revision(&self) -> (u64, u64) {
        let clock = self
            .run
            .as_ref()
            .and_then(|r| r.start)
            .map_or(0, |s| s.elapsed().as_millis() as u64 / 100);
        (self.revision, clock)
    }
    pub(super) fn status(&self) -> Value {
        let plan = self.plan.as_deref();
        let run = self.run.as_ref();
        json!({
            "id":plan.map(|p| &p.id), "phase":self.phase.unwrap_or("idle"),
            "generation":plan.map(|p|p.generation),
            "duration_ms":plan.map(|p|p.duration), "events":plan.map(|p|p.cues.len()),
            "recording":plan.map(|p|&p.recording), "camera":plan.is_some_and(|p|p.dolly.is_some()),
            "start_at":run.and_then(|r|r.schedule.as_ref().map(|(_,s)|s)),
            "preview":run.is_some_and(|r|r.preview),
            "elapsed_ms":run.and_then(|r|r.start).map(|s|s.elapsed().as_millis()),
            "executed":run.map(|r|r.next), "error":self.error,
            "photo_seconds":self.photo.map(|(due,_)|due.saturating_duration_since(Instant::now()).as_millis().div_ceil(1000)),
            "busy":self.playing()
        })
    }
}

impl Engine {
    pub fn shot_in_progress(&self) -> bool {
        self.studio.playing() || self.studio.photo.is_some()
    }

    // VRChat's CaptureDelayed takes no duration. Schedule the ordinary shutter
    // on the OSC worker so the countdown also works in a minimized WebView.
    pub(super) fn photo_timer(&mut self, value: &Value) -> Res<Value> {
        if value.is_null() {
            self.studio.photo = None;
            return Ok(Value::Null);
        }
        let seconds = value
            .as_u64()
            .filter(|s| *s <= 10)
            .ok_or("Expected a delay of 0–10 seconds")?;
        self.check_shot()?;
        if self.studio.playing()
            || self.studio.photo.is_some()
            || self.access.extra.get("/usercamera/Capture") != Some(&Kind::Hold)
        {
            return Err("Photo capture unavailable".into());
        }
        if seconds == 0 {
            return self.camera_command("vrc_camera_capture", &json!({}));
        }
        self.studio.photo = Some((
            Instant::now() + Duration::from_secs(seconds),
            self.generation,
        ));
        self.studio.revision += 1;
        Ok(Value::Null)
    }
    fn tick_photo(&mut self) {
        let Some((due, generation)) = self.studio.photo else {
            return;
        };
        if self.generation != generation || self.check_shot().is_err() || self.studio.playing() {
            self.studio.photo = None;
        } else if Instant::now() >= due {
            self.studio.photo = None;
            if due.elapsed() < Duration::from_millis(500)
                && let Err(error) = self.camera_command("vrc_camera_capture", &json!({}))
            {
                self.studio.error = error;
            }
        }
    }

    pub(super) fn camera_command(&mut self, name: &str, args: &Value) -> Res<Value> {
        if !name.starts_with("vrc_camera_")
            && !name.starts_with("vrc_dolly_")
            && !matches!(
                name,
                "timeline_create"
                    | "timeline_set_recording"
                    | "timeline_preview"
                    | "timeline_schedule"
                    | "timeline_play"
                    | "timeline_stop"
            )
        {
            return Err("Unknown Camera operation".into());
        }
        let tools = self.mcp_tools();
        let result = self.call_tool(tools.resolve(name, args)?, args)?;
        if name == "vrc_camera_close" || (name == "vrc_camera_mode" && args["value"] == 0) {
            self.studio.photo = None;
        }
        Ok(result)
    }

    fn check_shot(&self) -> Res<()> {
        if !self.wants_osc() || self.socket.is_none() || !self.connected() || self.paused {
            return Err("VRChat is disconnected, off or paused".into());
        }
        Ok(())
    }

    pub(super) fn studio_command(&mut self, name: &str, args: &Value) -> Res<Value> {
        match name {
            "camera_create_path" => return design::path(&args["points"]),
            "timeline_status" => return Ok(self.studio.status()),
            "timeline_stop" => {
                self.stop_studio();
                return Ok(self.studio.status());
            }
            _ => {}
        }
        let review = name == "timeline_preview" && args["live"] != true;
        if !review && self.studio.playing() {
            return Err("Stop the current shot first".into());
        }
        match name {
            "timeline_create" => {
                let plan = Plan::compile(self, args)?;
                self.studio.plan = Some(Arc::new(plan));
                self.studio.error.clear();
                self.studio.phase("ready");
            }
            "timeline_play"
            | "timeline_schedule"
            | "timeline_preview"
            | "timeline_set_recording" => {
                let plan = self
                    .studio
                    .plan
                    .clone()
                    .filter(|p| args["id"] == p.id)
                    .ok_or("Unknown or replaced plan id")?;
                let preview = name == "timeline_preview";
                let available = self.access.dolly_import
                    && self.access.extra.get("/dolly/Play") == Some(&Kind::Toggle);
                if review {
                    return Ok(json!({"id":plan.id,"plan":plan.source,
                        "dolly":plan.dolly.as_deref().map(|s|serde_json::from_str::<Value>(s).unwrap()),
                        "dollyAvailable":available,"simulation":self.simulation,"sent":false}));
                }
                if self.generation != plan.generation {
                    return Err("Avatar or controls changed. Create a new timeline.".into());
                }
                if name == "timeline_set_recording" {
                    let mut revised = plan.source.clone();
                    revised["recording"] = args["recording"].clone();
                    return self.studio_command("timeline_create", &revised);
                }
                self.check_shot()?;
                if plan.dolly.is_some() && !available && !self.simulation {
                    return Err(
                        "VRChat did not advertise Dolly Import and Play. Check OSCQuery and VRC+."
                            .into(),
                    );
                }
                if plan.cues.iter().any(|cue| match &cue.action {
                    Action::Vector(path, _)
                    | Action::Parameter(path, _)
                    | Action::Hold(path, ..) => self.pose_busy(path),
                    Action::Control(i) | Action::Shortcut(i, _) => {
                        self.pose_busy(&self.active[*i].control.address)
                    }
                    _ => false,
                }) {
                    return Err("The timeline would overwrite an active pose".into());
                }
                if !self.timed.is_empty() {
                    return Err("Release outstanding MCP inputs first".into());
                }
                let schedule = if name == "timeline_schedule" {
                    let text = args["start_at"].as_str().unwrap();
                    let time = OffsetDateTime::parse(text, &Rfc3339)
                        .map_err(|_| "Expected RFC 3339 with timezone")?;
                    if time <= OffsetDateTime::now_utc() {
                        return Err("Schedule must be in the future".into());
                    }
                    Some((time, text.into()))
                } else {
                    None
                };
                self.studio.phase(if schedule.is_some() {
                    "scheduled"
                } else {
                    "preparing"
                });
                self.studio.error.clear();
                self.studio.run = Some(Run {
                    plan,
                    schedule,
                    ready_at: None,
                    start: None,
                    next: 0,
                    preview,
                    restore: BTreeMap::new(),
                });
            }
            _ => return Err("Unknown studio command".into()),
        }
        Ok(self.studio.status())
    }

    pub(crate) fn tick_studio(&mut self) {
        self.tick_photo();
        let Some(mut run) = self.studio.run.take() else {
            return;
        };
        match self.advance(&mut run) {
            Ok(false) => self.studio.run = Some(run),
            Ok(true) => self.finish_shot(run, "completed"),
            Err(error) => {
                self.studio.error = error;
                self.finish_shot(run, "error");
            }
        }
    }

    fn advance(&mut self, r: &mut Run) -> Res<bool> {
        self.check_shot()?;
        if self.generation != r.plan.generation {
            return Err("Avatar or controls changed".into());
        }
        if let Some((due, _)) = &r.schedule {
            let now = OffsetDateTime::now_utc();
            if now < *due {
                return Ok(false);
            }
            if now - *due > time::Duration::seconds(1) {
                return Err("Missed scheduled start".into());
            }
            r.schedule = None;
            self.studio.phase("preparing");
        }
        if r.ready_at.is_none() {
            let mut delay = Duration::ZERO;
            if let Some(path) = &r.plan.dolly {
                if self.access.signal_bool("/dolly/Play") == Some(true) {
                    return Err("Another Dolly is playing".into());
                }
                self.send("/dolly/Import", vec![Arg::String(path.clone())])?;
                // Import has no acknowledgement. Keep play out of the import frame.
                delay = Duration::from_millis(350);
            }
            r.ready_at = Some(Instant::now() + delay);
        }
        if Instant::now() < r.ready_at.unwrap() {
            return Ok(false);
        }
        if r.start.is_none() {
            if r.plan.dolly.is_some() {
                self.send("/dolly/Play", vec![Arg::Bool(true)])?;
            }
            r.start = Some(Instant::now());
            self.studio
                .phase(if r.preview { "rehearsing" } else { "playing" });
        }
        let elapsed = r.start.unwrap().elapsed().as_millis() as u64;
        if elapsed >= r.plan.duration {
            if r.next != r.plan.cues.len() {
                return Err("Missed events at end of shot".into());
            }
            return Ok(true);
        }
        while let Some(cue) = r.plan.cues.get(r.next).filter(|cue| cue.at <= elapsed) {
            if elapsed - cue.at > 250 {
                return Err(format!("Missed event {}", r.next));
            }
            // Remember real feedback, never a send echo, for reversible values.
            let binding = match &cue.action {
                Action::Control(i) => {
                    let c = &self.active[*i].control;
                    Some((&c.address, c.kind))
                }
                Action::Parameter(path, kind) => Some((path, *kind)),
                _ => None,
            };
            if let Some((path, kind)) = binding
                && !r.restore.contains_key(path)
            {
                let old = if let Some(p) = path.strip_prefix(PREFIX) {
                    self.observed
                        .get(p)
                        .filter(|_| !self.access.unknown.contains(p))
                } else {
                    self.access.signal(path)
                };
                if let Some(value) = old {
                    let arg = match kind {
                        Kind::Float => Arg::Float(wire::float(value)?),
                        Kind::Int => {
                            Arg::Int(value.as_i64().ok_or("Expected integer feedback")? as i32)
                        }
                        Kind::Toggle => {
                            Arg::Bool(value.as_bool().ok_or("Expected boolean feedback")?)
                        }
                        Kind::Hold => unreachable!(),
                    };
                    r.restore.insert(path.clone(), arg);
                }
            }
            self.call_tool(&cue.action, &cue.args)
                .map_err(|e| format!("Event {}: {e}", r.next))?;
            r.next += 1;
        }
        Ok(false)
    }

    fn finish_shot(&mut self, r: Run, phase: &'static str) {
        if r.start.is_some() {
            self.release_timed();
            if r.plan.dolly.is_some() {
                let _ = self.send("/dolly/Play", vec![Arg::Bool(false)]);
            }
            for (path, value) in r.restore {
                let _ = self.send(&path, vec![value]);
            }
        }
        self.studio.phase(phase);
    }

    pub(super) fn stop_studio(&mut self) {
        self.studio.photo = None;
        if let Some(r) = self.studio.run.take() {
            self.finish_shot(r, "stopped");
        }
    }
    pub(super) fn forget_avatar_values(&mut self) {
        // /avatar/change arrives after the game has already changed avatars.
        if let Some(run) = self.studio.run.as_mut() {
            run.restore.retain(|path, _| !path.starts_with(PREFIX));
        }
    }
}
