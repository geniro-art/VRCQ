//! Move the in-game camera by writing its pose.
//! OSCQuery calls the pose read-only and leaves it at zero, but VRChat accepts
//! it over OSC and reports every movement. It is in world space, so nothing is
//! sent until VRChat has reported where the camera is.
use super::*;

const POSE: &str = "/usercamera/Pose";
/// Reports trail behind what was just sent. Following them would pull the camera back.
const ECHO: Duration = Duration::from_millis(250);
/// Metres and degrees per second.
const MAX_SPEED: f32 = 3.;
const MAX_TURN: f32 = 120.;
/// Seconds to cover most of a change in speed.
const EASE: f32 = 0.07;
/// The panel repeats a held speed far more often than this.
const SILENCE: Duration = Duration::from_millis(400);
const MAX_GAP: Duration = Duration::from_millis(60);

/// X, Y and Z in metres, then pitch, yaw and roll in degrees.
type Pose = [f32; 6];

#[derive(Default)]
pub(super) struct Viewpoint {
    pose: Option<Pose>,
    sent: Option<Instant>,
    motion: Option<Motion>,
}

struct Motion {
    generation: u64,
    target: Pose,
    speed: Pose,
    heard: Instant,
    last: Instant,
}

/// Move along the ground as seen by the camera, and straight up. Tilting the
/// camera, or holding it upright for a portrait, doesn't change the directions.
fn step(pose: Pose, [right, up, forward, pitch, yaw, roll]: Pose) -> Pose {
    let wrap = |angle: f32| (angle + 180.).rem_euclid(360.) - 180.;
    let (sin, cos) = pose[4].to_radians().sin_cos();
    // Stop short of straight up and down, where yaw and roll become the same.
    let level = wrap(pose[3]);
    let limit = level.abs().max(89.);
    [
        pose[0] + right * cos + forward * sin,
        pose[1] + up,
        pose[2] + forward * cos - right * sin,
        (level + pitch).clamp(-limit, limit),
        wrap(pose[4] + yaw),
        wrap(pose[5] + roll),
    ]
}

impl Engine {
    pub(super) fn viewpoint(&self) -> Option<Pose> {
        self.viewpoint.pose.or_else(|| {
            let simulated = self
                .access
                .telemetry
                .get(POSE)
                .filter(|_| self.simulation)?;
            serde_json::from_value(simulated.clone()).ok()
        })
    }

    pub(super) fn viewpoint_reported(&mut self, args: &[Arg]) {
        if self.viewpoint.sent.is_some_and(|at| at.elapsed() < ECHO) {
            return;
        }
        let values: Option<Vec<f32>> = args
            .iter()
            .map(|arg| match arg {
                Arg::Float(value) if value.is_finite() => Some(*value),
                _ => None,
            })
            .collect();
        if let Some(pose) = values.and_then(|values| values.try_into().ok()) {
            self.viewpoint.pose = Some(pose);
        }
    }

    pub(super) fn rest_viewpoint(&mut self) {
        self.viewpoint.motion = None;
    }

    /// Whether the worker should tick faster than usual.
    pub fn moving_viewpoint(&self) -> bool {
        self.viewpoint.motion.is_some()
    }

    fn can_move_viewpoint(&self, generation: u64) -> bool {
        generation == self.generation
            && self.connected()
            && self.wants_osc()
            && !self.paused
            && self.camera_open
            && self.flight.is_none()
            && !self.studio.playing()
            && self.access.signal_bool("/dolly/Play") != Some(true)
    }

    /// The panel only says how fast to go, and repeats it while a handle is held.
    pub(super) fn move_viewpoint(&mut self, request: &Value) -> Res<Value> {
        let generation = request["generation"].as_u64().ok_or("Missing generation")?;
        if !self.can_move_viewpoint(generation) {
            return Err("Camera unavailable".into());
        }
        let target: Pose = serde_json::from_value(request["speed"].clone())
            .map_err(|_| "Expected six camera speeds")?;
        let within = |values: &[f32], max: f32| values.iter().all(|v| v.abs() <= max);
        if !within(&target[..3], MAX_SPEED) || !within(&target[3..], MAX_TURN) {
            return Err("Invalid camera speed".into());
        }
        let pose = self
            .viewpoint()
            .ok_or("VRChat has not reported the camera position")?;
        let now = Instant::now();
        if let Some(motion) = &mut self.viewpoint.motion {
            motion.target = target;
            motion.heard = now;
        } else if target != [0.; 6] {
            self.viewpoint.motion = Some(Motion {
                generation,
                target,
                speed: [0.; 6],
                heard: now,
                last: now,
            });
        }
        Ok(json!(pose))
    }

    pub(super) fn tick_viewpoint(&mut self, now: Instant) {
        let Some(motion) = &self.viewpoint.motion else {
            return;
        };
        let allowed = self.can_move_viewpoint(motion.generation);
        let Some(pose) = self.viewpoint().filter(|_| allowed) else {
            return self.rest_viewpoint();
        };
        let motion = self.viewpoint.motion.as_mut().unwrap();
        if now.duration_since(motion.heard) >= SILENCE {
            motion.target = [0.; 6];
        }
        // Follow the clock, not the number of ticks, so a late one doesn't show.
        let seconds = now.duration_since(motion.last).min(MAX_GAP).as_secs_f32();
        if seconds == 0. {
            return;
        }
        motion.last = now;
        let blend = 1. - (-seconds / EASE).exp();
        for (speed, target) in motion.speed.iter_mut().zip(motion.target) {
            *speed += (target - *speed) * blend;
        }
        let resting = motion.target == [0.; 6]
            && motion.speed[..3].iter().all(|v| v.abs() < 0.005)
            && motion.speed[3..].iter().all(|v| v.abs() < 0.2);
        let next = step(pose, motion.speed.map(|v| v * seconds));
        let args = next.map(Arg::Float).to_vec();
        // Only the last step goes through the monitor. The others would fill
        // it, and wake every MCP client.
        let sent = if resting {
            self.rest_viewpoint();
            self.send(POSE, args)
        } else if let Some(socket) = &self.socket {
            wire::transmit(socket, self.port(), POSE, args)
        } else {
            Err("OSC is off".into())
        };
        if sent.is_err() {
            return self.rest_viewpoint();
        }
        self.viewpoint.pose = Some(next);
        self.viewpoint.sent = Some(now);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(actual: Pose, expected: Pose) {
        for (a, e) in actual.into_iter().zip(expected) {
            assert!((a - e).abs() < 1e-4, "{actual:?} is not {expected:?}");
        }
    }

    #[test]
    fn steps_follow_the_yaw_and_keep_the_roll() {
        let east = [1., 2., 3., 0., 90., 90.];
        near(
            step(east, [0., 0., 0.5, 0., 0., 0.]),
            [1.5, 2., 3., 0., 90., 90.],
        );
        near(
            step(east, [0.5, 0.25, 0., 0., 0., 0.]),
            [1., 2.25, 2.5, 0., 90., 90.],
        );
    }

    #[test]
    fn angles_wrap_and_pitch_stops_before_vertical() {
        let pose = [0., 0., 0., 357., 179., -179.];
        near(
            step(pose, [0., 0., 0., 5., 2., -2.]),
            [0., 0., 0., 2., -179., 179.],
        );
        near(
            step([0., 0., 0., 85., 0., 0.], [0., 0., 0., 15., 0., 0.]),
            [0., 0., 0., 89., 0., 0.],
        );
    }
}
