//! Bounded desktop sidestep declared by a profile. The avatar bends first, then
//! compensates its feet using lateral speed reported by the client.
use std::time::{Duration, Instant};

pub const AXIS: &str = "/input/Horizontal";
const BEND: Duration = Duration::from_millis(160);
const LIMIT: Duration = Duration::from_millis(280);
const BRAKE: Duration = Duration::from_millis(56);

/// Metres: the distance an offset of 1 stands for, and how far to go.
#[derive(Clone, Copy)]
pub struct Stride {
    pub range: f32,
    pub reach: f32,
}

#[derive(Default, PartialEq, Clone, Copy, Debug)]
pub struct Output {
    pub axis: f32,
    pub offset: f32,
}

#[derive(Default, PartialEq, Clone, Copy)]
enum Phase {
    #[default]
    Idle,
    Bend,
    Out,
    Hold,
    Back,
    Settle,
    Blocked,
}

#[derive(Default)]
pub struct Step {
    phase: Phase,
    since: Option<Instant>,
    last: Option<Instant>,
    side: i8,
    distance: f32,
    pub sent: Output,
}

impl Step {
    fn enter(&mut self, phase: Phase, now: Instant) {
        self.phase = phase;
        self.since = Some(now);
    }
    pub fn cancel(&mut self) {
        self.phase = Phase::Blocked;
    }
    pub fn update(
        &mut self,
        now: Instant,
        direction: i8,
        speed: f32,
        stride: Stride,
        manual: bool,
    ) -> Output {
        use Phase::*;
        let dt = self
            .last
            .replace(now)
            .map_or(0., |last| (now - last).as_secs_f32());
        let age = self.since.map_or(Duration::ZERO, |start| now - start);
        // A long stall or a manual movement transfers control immediately.
        // Require a release before another automatic step can start.
        if manual || (self.phase != Idle && dt > 0.1) || speed.abs() > 2.0 {
            self.cancel();
        }
        if self.phase == Blocked && direction == 0 {
            self.phase = Idle;
        }
        if self.phase == Idle && direction != 0 {
            self.distance = 0.;
            self.side = direction;
            self.enter(Bend, now);
            return Output::default();
        }
        let side = self.side as f32;
        let v = speed * side;
        let held = direction == self.side;
        let mut axis = 0.;
        // Never infer a displacement from the key duration. A wall can
        // absorb the whole pulse. Keep sampling briefly after sending zero.
        if matches!(self.phase, Out | Back | Settle) || self.phase == Hold && age <= BRAKE {
            self.distance = (self.distance + v * dt).clamp(0., stride.range);
        }
        match self.phase {
            Idle | Blocked => return Output::default(),
            Bend => {
                if !held || speed.abs() > 0.06 {
                    self.phase = if held { Blocked } else { Idle };
                    return Output::default();
                }
                if age < BEND {
                    return Output::default();
                }
                self.enter(Out, now);
                axis = 0.46;
            }
            Out => {
                let remaining = stride.reach - self.distance;
                if !held || age >= LIMIT || remaining <= 0.002 + v.max(0.) * 0.010 {
                    self.enter(Hold, now);
                } else {
                    axis = if remaining < 0.04 { 0.22 } else { 0.46 };
                }
            }
            Hold => {
                if age >= BRAKE {
                    if self.distance < 0.005 || speed.abs() > 0.1 {
                        self.cancel();
                        return Output::default();
                    }
                    if !held {
                        self.enter(Back, now);
                        axis = if self.distance < 0.04 { -0.22 } else { -0.46 };
                    }
                }
            }
            Back => {
                if age >= LIMIT || self.distance <= 0.002 + (-v).max(0.) * 0.008 {
                    self.enter(Settle, now);
                } else {
                    axis = if self.distance < 0.04 { -0.22 } else { -0.46 };
                }
            }
            Settle if age >= BRAKE => {
                self.phase = Idle;
                return Output::default();
            }
            Settle => {}
        }
        // The first nonzero synced float suppresses the walk cycle, even
        // before the first horizontal velocity sample reaches the app.
        Output {
            axis: side * axis,
            offset: side * (self.distance / stride.range * 127.).round().max(1.) / 127.,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RANGE: f32 = 0.16;
    const TALL: Stride = Stride {
        range: RANGE,
        reach: 0.153,
    };
    const LOW: Stride = Stride {
        range: RANGE,
        reach: 0.116,
    };

    fn walk(side: i8, wall: f32, release: usize, speed: f32, stride: Stride) -> (f32, f32, bool) {
        let mut step = Step::default();
        let now = Instant::now();
        let (mut x, mut v, mut max_x, mut returning) = (0f32, 0f32, 0f32, false);
        let sign = side as f32;
        for tick in 0..180 {
            let input = if tick < release { side } else { 0 };
            let out = step.update(
                now + Duration::from_millis(8 * tick as u64),
                input,
                v,
                stride,
                false,
            );
            if !(20..=140).contains(&tick) {
                assert_eq!(out, Output::default());
            }
            assert!(out.axis.abs() <= 0.46 && out.offset.abs() <= 1.);
            if tick < release {
                assert!(out.axis * sign >= 0.);
                assert!((out.offset * RANGE - x).abs() < 0.003);
            }
            returning |= out.axis * sign < 0.;
            let next = ((x + out.axis * speed * 0.008) * sign).min(wall) * sign;
            v = (next - x) / 0.008;
            x = next;
            max_x = max_x.max(x.abs());
        }
        (max_x, x.abs(), returning)
    }

    #[test]
    fn steps_both_ways_and_only_returns_distance_travelled() {
        for direction in [-1, 1] {
            for speed in [1.0, 2., 3.0] {
                let (reach, drift, returned) = walk(direction, 1., 90, speed, TALL);
                assert!(returned && (0.11..=0.16).contains(&reach) && drift < 0.016);
                let (reach, drift, returned) = walk(direction, 1., 90, speed, LOW);
                assert!(returned && (0.096..=0.12).contains(&reach) && drift < 0.016);
                let (reach, drift, returned) = walk(direction, 0.045, 90, speed, TALL);
                assert!(returned && reach == 0.045 && drift < 0.016);
                let (reach, drift, returned) = walk(direction, 1., 26, speed, TALL);
                assert!(returned && reach < 0.08 && drift < 0.016);
            }
            assert_eq!(walk(direction, 0., 90, 2., TALL), (0., 0., false));
            assert_eq!(walk(direction, 1., 10, 2., TALL), (0., 0., false));
        }
    }

    #[test]
    fn manual_input_or_stall_aborts_until_key_release() {
        for stall in [false, true] {
            let mut step = Step::default();
            let now = Instant::now();
            for i in 0..=20 {
                step.update(now + Duration::from_millis(8 * i), 1, 0., TALL, false);
            }
            assert!(step.phase == Phase::Out);
            let end = if stall { 360 } else { 168 };
            for t in (end..end + 500).step_by(8) {
                assert_eq!(
                    step.update(
                        now + Duration::from_millis(t),
                        1,
                        0.,
                        TALL,
                        !stall && t == end
                    ),
                    Output::default()
                );
            }
        }
    }
}
