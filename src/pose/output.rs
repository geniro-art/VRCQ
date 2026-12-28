//! Convert a solved pose to VRChat's two input formats. A tracker id is a
//! physical device, NOT a bone id. VRChat associates it during calibration.
use super::*;

pub(crate) const TRACKERS: [(Part, Part); 8] = [
    (Hips, Hips),
    (LeftFoot, LeftFoot),
    (RightFoot, RightFoot),
    (Chest, Chest),
    (LeftKnee, LeftLeg),
    (RightKnee, RightLeg),
    (LeftElbow, LeftArm),
    (RightElbow, RightArm),
];

pub(crate) const RECEIVER: &str = "VRCQ/Pose/";
pub(crate) const ENABLE: &str = "VRCQ/Pose/On";
pub(crate) const BEAT: &str = "VRCQ/Pose/Beat";

// Same slots as the optional Unity editor helper. Leave eye look and
// visemes to VRChat. Slots 95+ drive RootT and RootQ.
pub(crate) fn channels() -> impl Iterator<Item = usize> {
    (0..15).chain(21..105)
}

impl Rig {
    pub fn trackers(&self, frame: &Frame, count: usize, height: f32) -> Vec<(V, V)> {
        let bones = self.bones(frame);
        let scale = height / (self.0[&Head].1 + 0.175);
        let mut values = vec![];
        for &(joint, bone) in TRACKERS.iter().take(count) {
            let mut p = bones[&joint].p;
            // Place virtual arm and thigh straps slightly above the bend.
            if joint != bone {
                p = p + (bones[&bone].p - p) * 0.14;
            }
            values.push((p * scale, bones[&bone].q.euler()));
        }
        values
    }

    pub fn channels(&self, frame: &Frame) -> [f32; 105] {
        let mut m = [0.; 105];
        for (p, next, i) in [
            (Spine, Chest, 0),
            (Chest, Neck, 3),
            (Neck, Head, 9),
            (Head, Head, 12),
        ] {
            let mut up = (self.0[&next] - self.0[&p]).normalized();
            if up.1 < 0.2 {
                up = V::Y;
            }
            let right = V::X.reject(up).normalized();
            let axes = [right * -1., up.cross(right), up];
            let torso = decompose(Q::angles(frame[p]), axes, [0., 0.]);
            m[i..i + 3].copy_from_slice(&(torso * 0.025).array());
        }
        for (side, bones) in SIDES.into_iter().enumerate() {
            let [_, _, _, _, fingers, grip] = bones.arm;
            let start = 37 + side * 9;
            m[start..start + 9].copy_from_slice(&arm_muscles(
                self,
                frame,
                bones,
                self.1.as_ref().map(|c| &c.arms[side]),
            ));
            let start = 21 + side * 8;
            m[start..start + 8].copy_from_slice(&leg_muscles(frame, bones));
            let V(thumb, index, middle) = frame[fingers];
            let V(ring, little, spread) = frame[grip];
            for (i, flex) in [thumb, index, middle, ring, little].into_iter().enumerate() {
                let k = 55 + side * 20 + i * 4;
                let stretch = |base: f32| (1. + base) * (1. - flex / 100.) - 1.;
                let curve = if i == 0 {
                    [stretch(-0.68), spread * 0.01, stretch(0.25), stretch(0.51)]
                } else {
                    [
                        stretch(0.67),
                        spread * 0.015 - 0.5,
                        stretch(0.81),
                        stretch(0.81),
                    ]
                };
                m[k..k + 4].copy_from_slice(&curve);
            }
        }
        let bones = self.bones(frame);
        let offset = self.root_motion(&bones);
        let Q(x, y, z, w) = self.root_rotation(&bones);
        m[95..98].copy_from_slice(&offset.array());
        // A Direct tree can only mix nonnegative weights. Pick the
        // hemisphere with positive W and blend six signed axes and identity.
        let norm = (x.abs() + y.abs() + z.abs() + w.abs()).copysign(w);
        for (dst, v) in m[98..].iter_mut().zip([x, -x, y, -y, z, -z, w]) {
            *dst = (v / norm).max(0.);
        }
        m.map(|v| v.clamp(-1., 1.))
    }
}

// Unity's swing coordinates are the half-angle tangents on two axes.
// The rest pose is already offset from Humanoid's zero-muscle posture.
// Remove that offset before splitting swing and twist.
fn decompose(rotation: Q, axes: [V; 3], rest: [f32; 2]) -> V {
    let [a, b, t] = axes;
    let v = a * (rest[0] * 0.5).to_radians().tan() + b * (rest[1] * 0.5).to_radians().tan();
    let r = (1. + v.dot(v)).sqrt().recip();
    let neutral = Q(v.0 * r, v.1 * r, v.2 * r, r);
    let relative = rotation * neutral;
    let twist = relative.twist(neutral.inverse() * t);
    let swing = relative * Q::axis(neutral.inverse() * t, -twist);
    let angle = |axis: V| {
        let value = swing.vector().dot(neutral.inverse() * axis);
        2. * (value * swing.3.signum()).atan2(swing.3.abs()).to_degrees()
    };
    V(angle(a), angle(b), twist)
}

// Use bone directions in the imported T-pose. The elbow hinge is slightly
// tilted in a Humanoid arm. Reorient the upper arm to keep the wrist on the
// desired side of the elbow, compensating at the wrist for that extra twist.
fn arm_muscles(rig: &Rig, frame: &Frame, side: Side, axes: Option<&calibration::Arm>) -> [f32; 9] {
    let s = side.sign;
    let [clavicle, arm, elbow, hand, ..] = side.arm;
    let V(lift, swing, _) = frame[clavicle];
    let V(x, y, z) = frame[arm];
    let V(bend, twist, _) = frame[elbow];
    let V(curl, tilt, _) = frame[hand];
    let forearm = (rig.0[&hand] - rig.0[&elbow]).normalized();
    let (up, back, t, hinge, wrist_axis) = if let Some(axes) = axes {
        let t = axes.up.cross(axes.back).normalized();
        (axes.up, t.cross(axes.up), t, axes.hinge, axes.roll)
    } else {
        let t = (rig.0[&arm] - rig.0[&elbow]).normalized() * s;
        let wrist_axis = forearm * (-s);
        let up = (V::Z - V::Y * 0.065).reject(t).normalized() * s;
        let hinge = (V::Y + V::Z * 0.193).reject(wrist_axis).normalized() * s;
        (up, t.cross(up), t, hinge, wrist_axis)
    };
    let upper = Q::axis(V::Z, s * x) * Q::axis(V::Y, -s * y) * Q::axis(V::X, z);
    let lower = Q::axis(V::Y, -s * bend) * Q::axis(V::X, twist);
    let folded = Q::axis(hinge, -bend);
    let actual = (folded * forearm).reject(t);
    let target = (lower * forearm).reject(t);
    let correction = actual
        .cross(target)
        .dot(t)
        .atan2(actual.dot(target))
        .to_degrees()
        * (bend / 12.).min(1.);
    let adjusted = Q::axis(t, correction);
    let V(a, b, c) = decompose(upper * adjusted, [up, back, t], [38.6, 31.2]);
    let roll = ((adjusted * folded).inverse() * lower).twist(wrist_axis);
    [
        lift / if lift < 0. { 15. } else { 30. },
        -swing / 15.,
        a / if a < 0. { 60. } else { 100. },
        b / 100.,
        -0.065 + c / 90.,
        1. - bend / 80.,
        0.122 + roll / 90.,
        -curl / 80.,
        -tilt / 40.,
    ]
}

fn leg_muscles(frame: &Frame, side: Side) -> [f32; 8] {
    let s = side.sign;
    let [leg, knee, foot] = side.leg;
    let V(x, y, z) = frame[leg];
    let V(bend, twist, _) = frame[knee];
    let V(pitch, turn, tilt) = frame[foot];
    let upper = Q::axis(V::X, -x) * Q::axis(V::Z, s * y) * Q::axis(V::Y, s * z);
    let V(a, b, c) = decompose(upper, [V::X, V::Z * s, V::Y * s], [30., 0.]);
    [
        a / if a < 0. { 90. } else { 50. },
        b / 60.,
        c / 60.,
        1. - bend / 80.,
        (twist + turn) / 90.,
        pitch / 50.,
        tilt / 30.,
        0.,
    ]
}

impl Rig {
    // Humanoid's body frame follows both hip and shoulder pivots. A chest
    // turn changes that frame even when the pelvis should stay still.
    fn root_rotation(&self, bones: &Bones) -> Q {
        let orientation = |[a, b, c, d]: [V; 4]| {
            let up = (a + b - c - d).normalized();
            let right = (a - b + c - d).reject(up).normalized();
            if up.length() < 0.9 || right.length() < 0.9 {
                return None;
            }
            let axis = V::Y.cross(up);
            let tilt = if axis.length() > 1e-6 {
                Q::axis(axis.normalized(), axis.length().atan2(up.1).to_degrees())
            } else if up.1 < 0. {
                Q::axis(V::X, 180.)
            } else {
                Q::ID
            };
            let flat = tilt.inverse() * right;
            Some(tilt * Q::axis(V::Y, (-flat.2).atan2(flat.0).to_degrees()))
        };
        let pivots = [RightArm, LeftArm, RightLeg, LeftLeg];
        let bind = orientation(pivots.map(|p| self.0[&p]));
        let current = orientation(pivots.map(|p| bones[&p].p));
        current
            .zip(bind)
            .map(|(q, r)| q * r.inverse())
            .unwrap_or(bones[&Hips].q)
    }

    // RootT tracks the center of mass in units of humanScale. In particular,
    // raising the legs for a seated pose must not drive the pelvis backwards.
    // Approximate the Humanoid mass distribution with the pivots we have.
    fn root_motion(&self, bones: &Bones) -> V {
        let mut delta = V::ZERO;
        if let Some(avatar) = &self.1 {
            for (&part, &mass) in &avatar.mass {
                delta = delta + (bones[&part].p - self.0[&part]) * mass;
            }
            return delta * avatar.scale.recip();
        }
        let mut height = 0.;
        for (&part, &bind) in &self.0 {
            let mass = match part {
                Hips => 0.109,
                Chest | Neck => 0.1,
                Head => 0.055,
                LeftShoulder | RightShoulder => 0.06,
                LeftArm | RightArm => 0.02,
                LeftElbow | RightElbow => 0.017,
                LeftHand | RightHand => 0.015,
                LeftLeg | RightLeg => 0.085,
                LeftKnee | RightKnee => 0.084,
                LeftFoot | RightFoot => 0.037,
                _ => 0.,
            };
            delta = delta + (bones[&part].p - bind) * mass;
            height += mass * bind.1;
        }
        delta * height.max(0.1).recip()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn root_rotation_is_a_nonnegative_unit_sum_even_past_half_a_turn() {
        let rig = Rig::default();
        for yaw in [-180., -92., 12., 180.] {
            let mut pose = Frame::default();
            pose.set(Hips, V(53., yaw, 43.));
            let m = rig.channels(&pose);
            assert!(m[98..].iter().all(|v| *v >= 0.));
            assert!((m[98..].iter().sum::<f32>() - 1.).abs() < 1e-5);
            let q = Q(m[98] - m[99], m[100] - m[101], m[102] - m[103], m[104]);
            let goal = Q::angles(pose[Hips]);
            let dot = q.vector().dot(goal.vector()) + q.3 * goal.3;
            assert!((dot.abs() - (q.vector().dot(q.vector()) + q.3 * q.3).sqrt()).abs() < 1e-5);
        }
    }

    #[test]
    fn neutral_muscles_and_sit_compensate_for_humanoid_center_of_mass() {
        let rig = Rig::default();
        let m = rig.channels(&Frame::preset("t").unwrap());
        assert!((m[48] - 0.386).abs() < 1e-5);
        assert!((m[49] - 0.312).abs() < 1e-5);
        assert!((m[21] - 0.6).abs() < 1e-5);
        assert!(m[95..98].iter().all(|v| v.abs() < 1e-6));
        let m = rig.channels(&Frame::preset("sit").unwrap());
        assert!(m[96] < -0.25 && m[96] > -0.4);
        assert!(m[97] < -0.05 && m[97] > -0.2);
        for i in 0..9 {
            assert!((m[37 + i] - m[46 + i]).abs() < 1e-4);
        }
    }
}
