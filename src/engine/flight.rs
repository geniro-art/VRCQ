//! The game shares movement axes between the avatar and the flying camera.
//! Never drive them until the game itself reports Flying=true.
use super::*;

const FLYING: &str = "/usercamera/Flying";
const INPUTS: [&str; 4] = [
    "/input/Vertical",
    "/input/Horizontal",
    "/input/LookHorizontal",
    "/input/LookVertical",
];

pub(super) struct Flight {
    generation: u64,
    restore: bool,
    ready: bool,
    started: Instant,
    last: Instant,
    axes: [f32; 4],
}

impl Engine {
    pub(super) fn flight_axis(&self, path: &str) -> bool {
        self.flight.is_some() && INPUTS.contains(&path)
    }

    fn flying(&self) -> Option<bool> {
        self.access.signal_bool(FLYING)
    }

    fn can_fly(&self) -> bool {
        self.online
            && self.wants_osc()
            && !self.paused
            && self.camera_open
            && !self.studio.playing()
            && self.access.extra.get(FLYING) == Some(&Kind::Toggle)
            && self.access.signal_bool("/usercamera/Streaming") != Some(false)
            && self.access.signal_bool("/dolly/Play") != Some(true)
    }

    pub(super) fn stop_flight(&mut self) {
        let Some(flight) = self.flight.take() else {
            return;
        };
        // Neutralize shared axes before giving control back to the avatar.
        for (path, value) in INPUTS.into_iter().zip(flight.axes) {
            if value != 0. {
                self.release_address(path);
            }
        }
        if flight.restore && self.send(FLYING, vec![Arg::Bool(false)]).is_ok() {
            // VRChat confirms this later. Starting again before that must not
            // mistake the old state for the wanted one.
            self.access.telemetry.insert(FLYING.into(), json!([false]));
        }
    }

    pub(super) fn tick_flight(&mut self, now: Instant) {
        let Some(flight) = &self.flight else { return };
        // Allow an idle WebView to stall while decoding a frame. Once an
        // input is held, use a much shorter deadline independent of UI polls.
        let timeout = if flight.axes == [0.; 4] {
            Duration::from_millis(1500)
        } else {
            Duration::from_millis(400)
        };
        if flight.generation != self.generation
            || !self.can_fly()
            || now.duration_since(flight.last) >= timeout
            || (flight.ready && self.flying() != Some(true))
            || (!flight.ready && now.duration_since(flight.started) >= Duration::from_secs(2))
        {
            self.stop_flight();
        }
    }

    pub(super) fn camera_flight(&mut self, request: &Value) -> Res<Value> {
        if request["action"] == "stop" {
            self.stop_flight();
            return Ok(Value::Null);
        }
        let now = Instant::now();
        self.tick_flight(now);
        if request["generation"].as_u64() != Some(self.generation) || !self.can_fly() {
            return Err("Camera unavailable".into());
        }
        if request["action"] == "start" {
            if self.flight.is_some() || INPUTS.iter().any(|path| self.held.contains_key(*path)) {
                return Err("Movement input is already in use".into());
            }
            let restore = !self.flying().ok_or("Unknown camera flying state")?;
            if restore {
                self.send(FLYING, vec![Arg::Bool(true)])?;
            }
            let ready = self.flying() == Some(true);
            self.flight = Some(Flight {
                generation: self.generation,
                restore,
                ready,
                started: now,
                last: now,
                axes: [0.; 4],
            });
            return Ok(json!(ready));
        }
        if request["action"] != "move" {
            return Err("Invalid camera flight action".into());
        }
        let axes: [f32; 4] = serde_json::from_value(request["axes"].clone())
            .map_err(|_| "Expected four camera axes")?;
        if !axes.iter().all(|v| (-1.0..=1.0).contains(v)) {
            return Err("Invalid camera input".into());
        }
        let ready = self.flying() == Some(true);
        let flight = self.flight.as_mut().ok_or("Camera flight stopped")?;
        flight.last = now;
        flight.ready = ready;
        if !ready {
            return Ok(json!(false));
        }
        let previous = flight.axes;
        for (i, path) in INPUTS.into_iter().enumerate() {
            if axes[i] != previous[i] {
                if let Err(e) =
                    self.set_held(path, Arg::Float(axes[i]), Arg::Float(0.), axes[i] != 0.)
                {
                    self.stop_flight();
                    return Err(e);
                }
                self.flight.as_mut().unwrap().axes[i] = axes[i];
            }
        }
        Ok(json!(true))
    }
}
