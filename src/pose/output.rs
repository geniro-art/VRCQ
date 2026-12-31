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
// Only a receiver built with Global has synced values. The avatar fills
// them itself, so VRCQ sends the same parameters either way.
pub(crate) const SHARED: &str = "VRCQ/Pose/Sync/Value0";
pub(crate) const BEAT: &str = "VRCQ/Pose/Beat";
/// Zero leaves the camera in the game alone. Any change between 1 and 2 moves it to the head.
pub(crate) const VIEW: &str = "VRCQ/Pose/View";

// Same slots as the optional Unity editor helper. Leave eye look and
// visemes to VRChat. Slots 95+ drive RootT and RootQ.
/// The parts an avatar was built to receive, and where their slots start and end. Toes come after their leg.
pub(crate) const GROUPS: [(&str, &[(usize, usize)]); 10] = [
    ("body", &[(0, 9), (95, 105)]),
    ("head", &[(9, 15)]),
    ("leftLeg", &[(21, 28)]),
    ("leftToes", &[(28, 29)]),
    ("rightLeg", &[(29, 36)]),
    ("rightToes", &[(36, 37)]),
    ("leftArm", &[(37, 46)]),
    ("rightArm", &[(46, 55)]),
    ("leftFingers", &[(55, 75)]),
    ("rightFingers", &[(75, 95)]),
];
/// A receiver built with Global has this if others see every finger joint too.
pub(crate) const JOINTS: &str = "VRCQ/Pose/Joints";
/// Comes before the name of each part that only the wearer sees, in a receiver built with Global.
pub(crate) const HIDDEN: &str = "VRCQ/Pose/Hidden/";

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

    /// `shift` moves the whole body by shares of the hip height.
    pub fn channels(&self, frame: &Frame, shift: V) -> [f32; 105] {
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
            m[start..start + 8].copy_from_slice(&leg_muscles(self, frame, bones));
            let V(thumb, index, middle) = frame[fingers];
            let V(ring, little, spread) = frame[grip];
            let V(a, b, c) = frame[bones.spreads[0]];
            let V(d, e, _) = frame[bones.spreads[1]];
            let apart = [a, b, c, d, e];
            for (i, flex) in [thumb, index, middle, ring, little].into_iter().enumerate() {
                let own = frame[bones.digits[i]].array().map(|v| v * -0.02);
                let k = 55 + side * 20 + i * 4;
                let stretch = |base: f32| (1. + base) * (1. - flex / 100.) - 1.;
                // The same numbers are in ui/pose-model.ts.
                let (joints, fan) = if i == 0 {
                    ([-0.68, 0.25, 0.51], spread * 0.01)
                } else {
                    ([0.67, 0.81, 0.81], spread * 0.015 - 0.5)
                };
                let curve = [
                    stretch(joints[0]) + own[0],
                    fan + apart[i] * 0.02,
                    stretch(joints[1]) + own[1],
                    stretch(joints[2]) + own[2],
                ];
                m[k..k + 4].copy_from_slice(&curve);
            }
        }
        // Humanoid's neutral arm is already raised by 38.6 degrees. An
        // overhead reach can exceed one muscle unit. PoseBuild.Motion uses
        // twice the amplitude on the body curves to keep OSC in [-1, 1].
        for value in &mut m[..55] {
            *value *= 0.5;
        }
        let mut bones = self.bones(frame);
        for bone in bones.values_mut() {
            bone.p = bone.p + shift * self.0[&Hips].1;
        }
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
    swing_angles(swing, neutral.inverse() * a, neutral.inverse() * b, twist)
}

fn swing_angles(swing: Q, a: V, b: V, twist: f32) -> V {
    let angle = |axis: V| {
        let value = swing.vector().dot(axis);
        2. * (value * swing.3.signum()).atan2(swing.3.abs()).to_degrees()
    };
    V(angle(a), angle(b), twist)
}

/// The reverse of `decompose`.
fn compose(V(a, b, twist): V, axes: [V; 3], rest: [f32; 2]) -> Q {
    let half = |v: f32| (v * 0.5).to_radians().tan();
    let swing = |x: V, y: V, a: f32, b: f32| {
        let v = x * half(a) + y * half(b);
        Q(v.0, v.1, v.2, 1.).normalized()
    };
    let neutral = swing(axes[0], axes[1], rest[0], rest[1]);
    let back = neutral.inverse();
    let [x, y, t] = axes.map(|v| back * v);
    swing(x, y, a, b) * Q::axis(t, twist) * back
}

/// The reverse of `tip`, where the roll comes last.
fn untip(V(a, b, roll): V, [x, y, t]: [V; 3]) -> Q {
    Q::axis(t, roll) * compose(V(a, b, 0.), [x, y, t], [0., 0.])
}

// The Humanoid elbow and knee hinges can be tilted in the T-pose. Match
// the projected length along the upper bone, then turn the bend plane
// around it. Fade that turn near full extension where the plane is unstable.
fn joint_bend(t: V, hinge: V, limb: V, lower: Q, bend: f32) -> (Q, f32, Q) {
    // Muscle axes follow handedness. Use the inward direction on both
    // sides when selecting the positive bend from the cosine.
    let t = if t.dot(limb) > 0. { t * -1. } else { t };
    let target = lower * limb;
    let radial = limb.reject(hinge);
    let x = -t.dot(radial);
    let y = t.dot(hinge.cross(radial));
    let influence = (bend / 12.).min(1.);
    let mut angle = bend;
    let radius = x.hypot(y);
    if radius > 1e-5 && influence > 0. {
        let cos = (t.dot(limb - radial) - t.dot(target)) / radius;
        let adjusted = (y.atan2(x) + cos.clamp(-1., 1.).acos()).to_degrees();
        angle += influence * (adjusted.clamp(0., 160.) - angle);
    }
    let folded = Q::axis(hinge, -angle);
    let actual = (folded * limb).reject(t);
    let target = target.reject(t);
    let correction = actual
        .cross(target)
        .dot(t)
        .atan2(actual.dot(target))
        .to_degrees();
    let turn = Q::axis(t, correction * influence);
    (turn, angle, (turn * folded).inverse() * lower)
}

// Roll precedes wrist or ankle swing. The shin can be tilted relative to
// the sole. Choose the roll that puts the residual in the swing plane.
fn tip(rotation: Q, [a, b, t]: [V; 3]) -> V {
    let normal = a.cross(b);
    let v = rotation.vector();
    let sin = normal.dot(v);
    let cos = normal.dot(t * rotation.3 + t.cross(v));
    let roll = (2. * sin.atan2(cos).to_degrees() + 180.).rem_euclid(360.) - 180.;
    swing_angles(Q::axis(t, -roll) * rotation, a, b, roll)
}

/// The axes that the muscles of an arm turn about.
struct ArmAxes {
    up: V,
    back: V,
    t: V,
    hinge: V,
    wrist: V,
}

impl ArmAxes {
    fn of(rig: &Rig, side: Side, axes: Option<&calibration::Arm>) -> Self {
        if let Some(axes) = axes {
            let t = axes.up.cross(axes.back).normalized();
            return Self {
                up: axes.up,
                back: t.cross(axes.up),
                t,
                hinge: axes.hinge,
                wrist: axes.roll,
            };
        }
        let s = side.sign;
        let [_, arm, elbow, hand, ..] = side.arm;
        let t = (rig.0[&arm] - rig.0[&elbow]).normalized() * s;
        let wrist = (rig.0[&hand] - rig.0[&elbow]).normalized() * -s;
        let up = (V::Z - V::Y * 0.065).reject(t).normalized() * s;
        Self {
            up,
            back: t.cross(up),
            t,
            hinge: (V::Y + V::Z * 0.193).reject(wrist).normalized() * s,
            wrist,
        }
    }
}

fn arm_muscles(rig: &Rig, frame: &Frame, side: Side, axes: Option<&calibration::Arm>) -> [f32; 9] {
    let s = side.sign;
    let [clavicle, arm, elbow, hand, ..] = side.arm;
    let V(lift, swing, _) = frame[clavicle];
    let V(x, y, z) = frame[arm];
    let V(bend, twist, _) = frame[elbow];
    let V(curl, tilt, _) = frame[hand];
    let forearm = (rig.0[&hand] - rig.0[&elbow]).normalized();
    let ArmAxes {
        up,
        back,
        t,
        hinge,
        wrist: wrist_axis,
    } = ArmAxes::of(rig, side, axes);
    // The clavicle has only two swing axes. Carry the residual rotation
    // into the upper arm so the elbow follows the intended orientation.
    let direction = (rig.0[&clavicle] - rig.0[&arm]).normalized() * s;
    let vertical = V::Z.reject(direction).normalized() * s;
    let shoulder = Q::axis(V::Z, s * lift) * Q::axis(V::Y, -s * swing);
    let V(raise, back_swing, residual) = decompose(
        shoulder,
        [vertical, direction.cross(vertical), direction],
        [0., 0.],
    );
    let upper = Q::axis(direction, residual)
        * Q::axis(V::Z, s * x)
        * Q::axis(V::Y, -s * y)
        * Q::axis(V::X, z);
    let lower = Q::axis(V::Y, -s * bend) * Q::axis(V::X, twist);
    let (adjusted, bend, hand_rotation) = joint_bend(t, hinge, forearm, lower, bend);
    let V(a, b, c) = decompose(upper * adjusted, [up, back, t], [38.6, 31.2]);
    let up = V::Z.reject(wrist_axis).normalized() * s;
    let V(flex, side_bend, roll) = tip(
        hand_rotation * Q::axis(V::Z, -s * curl) * Q::axis(V::Y, -s * tilt),
        [up, wrist_axis.cross(up), wrist_axis],
    );
    [
        raise / if raise < 0. { 15. } else { 30. },
        back_swing / 15.,
        a / if a < 0. { 60. } else { 100. },
        b / 100.,
        -0.065 + c / 90.,
        1. - bend / 80.,
        0.122 + roll / 90.,
        flex / 80.,
        side_bend / 40.,
    ]
}

fn leg_muscles(rig: &Rig, frame: &Frame, side: Side) -> [f32; 8] {
    let s = side.sign;
    let [leg, knee, foot] = side.leg;
    let V(x, y, z) = frame[leg];
    let V(bend, twist, _) = frame[knee];
    let V(pitch, turn, tilt) = frame[foot];
    let V(toes, ..) = frame[side.toes];
    let upper = Q::axis(V::X, -x) * Q::axis(V::Z, s * y) * Q::axis(V::Y, s * z);
    let lower = Q::axis(V::X, bend) * Q::axis(V::Y, s * twist);
    let t = (rig.0[&leg] - rig.0[&knee]).normalized() * s;
    let shin = (rig.0[&foot] - rig.0[&knee]).normalized();
    let ankle = shin * -s;
    let hinge = V::X.reject(ankle).normalized() * -1.;
    let (adjusted, bend, foot_rotation) = joint_bend(t, hinge, shin, lower, bend);
    let axis = V::X.reject(t).normalized();
    let V(a, b, c) = decompose(upper * adjusted, [axis, axis.cross(t), t], [30., 0.]);
    let V(pitch, tilt, roll) = tip(
        foot_rotation * Q::angles(V(pitch, s * turn, s * tilt)),
        [V::X, V::Z * s, ankle],
    );
    [
        a / if a < 0. { 90. } else { 50. },
        b / 60.,
        c / 60.,
        1. - bend / 80.,
        roll / 90.,
        pitch / 50.,
        tilt / 30.,
        toes / 50.,
    ]
}

/// The rotation of every bone for the muscles of a body, with the hips at
/// rest. The reverse of the body in `Rig::channels`, in whole muscles.
pub(super) fn unwind(rig: &Rig, m: &[f32; 55]) -> BTreeMap<Part, Q> {
    let at = |p: Part| rig.0[&p];
    let mut turns = BTreeMap::new();
    let mut parent = Q::ID;
    // Unity's upper chest bends with the chest of the doll.
    for (part, next, i) in [
        (Spine, Chest, 0),
        (Chest, Neck, 3),
        (Chest, Neck, 6),
        (Neck, Head, 9),
        (Head, Head, 12),
    ] {
        let mut up = (at(next) - at(part)).normalized();
        if up.1 < 0.2 {
            up = V::Y;
        }
        let right = V::X.reject(up).normalized();
        let axes = [right * -1., up.cross(right), up];
        parent = parent * compose(V(m[i], m[i + 1], m[i + 2]) * 40., axes, [0., 0.]);
        turns.insert(part, parent);
    }
    for (n, side) in SIDES.into_iter().enumerate() {
        let s = side.sign;
        let scale = |v: f32, below: f32, above: f32| v * if v < 0. { below } else { above };
        let [clavicle, arm, elbow, hand, ..] = side.arm;
        let m_arm = &m[37 + n * 9..46 + n * 9];
        let ArmAxes {
            up,
            back,
            t,
            hinge,
            wrist,
        } = ArmAxes::of(rig, side, None);
        let direction = (at(clavicle) - at(arm)).normalized() * s;
        let vertical = V::Z.reject(direction).normalized() * s;
        let shoulder = turns[&Chest]
            * compose(
                V(scale(m_arm[0], 15., 30.), m_arm[1] * 15., 0.),
                [vertical, direction.cross(vertical), direction],
                [0., 0.],
            );
        let upper = shoulder
            * compose(
                V(
                    scale(m_arm[2], 60., 100.),
                    m_arm[3] * 100.,
                    (m_arm[4] + 0.065) * 90.,
                ),
                [up, back, t],
                [38.6, 31.2],
            );
        let lower = upper * Q::axis(hinge, (m_arm[5] - 1.) * 80.);
        let up = V::Z.reject(wrist).normalized() * s;
        let wrist = untip(
            V(m_arm[7] * 80., m_arm[8] * 40., (m_arm[6] - 0.122) * 90.),
            [up, wrist.cross(up), wrist],
        );
        turns.extend([
            (clavicle, shoulder),
            (arm, upper),
            (elbow, lower),
            (hand, lower * wrist),
        ]);

        let [leg, knee, foot] = side.leg;
        let m_leg = &m[21 + n * 8..29 + n * 8];
        let t = (at(leg) - at(knee)).normalized() * s;
        let ankle = (at(foot) - at(knee)).normalized() * -s;
        let hinge = V::X.reject(ankle).normalized() * -1.;
        let axis = V::X.reject(t).normalized();
        let upper = compose(
            V(scale(m_leg[0], 90., 50.), m_leg[1] * 60., m_leg[2] * 60.),
            [axis, axis.cross(t), t],
            [30., 0.],
        );
        let lower = upper * Q::axis(hinge, (m_leg[3] - 1.) * 80.);
        let sole = lower
            * untip(
                V(m_leg[5] * 50., m_leg[6] * 30., m_leg[4] * 90.),
                [V::X, V::Z * s, ankle],
            );
        turns.extend([
            (leg, upper),
            (knee, lower),
            (foot, sole),
            (side.toes, sole * Q::axis(V::X, m_leg[7] * 50.)),
        ]);
    }
    turns
}

impl Rig {
    /// Unity's unit of length for a body: the height of its center of mass.
    pub(super) fn human_scale(&self) -> f32 {
        let raised = self.0.iter().map(|(part, p)| {
            let p = *p + V::Y;
            (*part, Bone { p, q: Q::ID })
        });
        self.root_motion(&raised.collect()).1.recip()
    }

    // Humanoid's body frame follows both hip and shoulder pivots. A chest
    // turn changes that frame even when the pelvis should stay still.
    pub(super) fn root_rotation(&self, bones: &Bones) -> Q {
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
    pub(super) fn root_motion(&self, bones: &Bones) -> V {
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
            let m = rig.channels(&pose, V::default());
            assert!(m[98..].iter().all(|v| *v >= 0.));
            assert!((m[98..].iter().sum::<f32>() - 1.).abs() < 1e-5);
            let q = Q(m[98] - m[99], m[100] - m[101], m[102] - m[103], m[104]);
            let goal = Q::angles(pose[Hips]);
            let dot = q.vector().dot(goal.vector()) + q.3 * goal.3;
            assert!((dot.abs() - (q.vector().dot(q.vector()) + q.3 * q.3).sqrt()).abs() < 1e-5);
        }
    }

    #[test]
    fn ankle_roll_follows_the_shin_on_both_sides() {
        for s in [-1., 1.] {
            let axis = V(0.02, 1., 0.12).normalized() * s;
            let angle = Q::axis(axis, 37.) * Q::axis(V::Z, -19. * s);
            let values = tip(angle, [V::X, V::Z * s, axis]);
            assert!((values - V(0., -19., 37.)).length() < 1e-4);
        }
    }

    #[test]
    fn overhead_reaches_remain_distinct_and_mirrorable() {
        let rig = Rig::default();
        let mut frame = Frame::preset("t").unwrap();
        let mut last = 0.;
        for lift in [68., 75., 86., 90.] {
            frame.set(LeftArm, V(lift, -6., -10.));
            let left = rig.channels(&frame, V::default());
            let right = rig.channels(&frame.mirror(), V::default());
            assert!(left[39] > last && left[39] < 1.);
            assert!((left[39] - right[48]).abs() < 1e-5);
            last = left[39];
        }
        assert!(last * 2. > 1.);
    }

    #[test]
    fn neutral_muscles_and_sit_compensate_for_humanoid_center_of_mass() {
        let rig = Rig::default();
        let m = rig.channels(&Frame::preset("t").unwrap(), V::default());
        assert!((m[48] * 2. - 0.386).abs() < 1e-5);
        assert!((m[49] * 2. - 0.312).abs() < 1e-5);
        assert!((m[21] * 2. - 0.6).abs() < 1e-5);
        assert!(m[95..98].iter().all(|v| v.abs() < 1e-6));
        let m = rig.channels(&Frame::preset("sit").unwrap(), V::default());
        assert!(m[96] < -0.25 && m[96] > -0.4);
        assert!(m[97] < -0.05 && m[97] > -0.2);
        for i in 0..9 {
            assert!((m[37 + i] - m[46 + i]).abs() < 1e-4);
        }
    }

    #[test]
    fn every_joint_reaches_the_ends_of_its_muscles() {
        let rig = Rig::default();
        let rest = Frame::preset("t").unwrap();
        for (part, first, count) in [
            (Spine, 0, 3),
            (Chest, 3, 3),
            (Neck, 9, 3),
            (Head, 12, 3),
            (LeftLeg, 21, 3),
            (LeftKnee, 24, 2),
            (LeftFoot, 26, 2),
            (LeftToes, 28, 1),
            (LeftShoulder, 37, 2),
            (LeftArm, 39, 3),
            (LeftElbow, 42, 2),
            (LeftHand, 44, 2),
        ] {
            let (min, max) = part.limits();
            let mut ends = [(0f32, 0f32); 3];
            for axis in 0..3 {
                for step in 0..=40 {
                    let at = step as f32 / 40.;
                    let mut angles = [0.; 3];
                    angles[axis] = min.array()[axis] + (max.array()[axis] - min.array()[axis]) * at;
                    let mut frame = rest.clone();
                    frame.set(part, V(angles[0], angles[1], angles[2]));
                    let values = rig.channels(&frame, V::default());
                    for (i, end) in ends[..count].iter_mut().enumerate() {
                        *end = (
                            end.0.min(values[first + i] * 2.),
                            end.1.max(values[first + i] * 2.),
                        );
                    }
                }
            }
            for (low, high) in &ends[..count] {
                assert!(*low < -0.98 && *high > 0.98, "{part:?} {ends:?}");
            }
        }
    }

    #[test]
    fn finger_joints_move_alone() {
        let rig = Rig::default();
        let mut frame = Frame::default();
        let rest = rig.channels(&frame, V::default());
        frame.set(LeftIndex, V(0., 60., 0.));
        frame.set(LeftSpreadEnd, V(0., 80., 0.));
        let moved = rig.channels(&frame, V::default());
        let changed: Vec<_> = (0..105).filter(|&i| moved[i] != rest[i]).collect();
        // The second joint of the index finger and the spread of the little one.
        assert_eq!(changed, [61, 72]);
        // Whatever the curl, every joint goes from one end to the other.
        for curl in [0., 100.] {
            for end in [-1f32, 1.] {
                let mut frame = Frame::default();
                frame.set(RightFingers, V(curl, curl, curl));
                frame.set(RightGrip, V(curl, curl, 0.));
                let all = V(end, end, end) * 100.;
                for part in SIDES[1].digits.into_iter().chain(SIDES[1].spreads) {
                    frame.set(part, all);
                }
                let values = rig.channels(&frame, V::default());
                for (i, value) in values[75..95].iter().enumerate() {
                    let wanted = if i % 4 == 1 { end } else { -end };
                    assert!((value - wanted).abs() < 1e-5, "{curl} {end} {i} {value}");
                }
            }
        }
    }
}
