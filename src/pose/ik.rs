//! Two-bone IK. Start with the bend implied by the reach, then solve the
//! remaining angles against the actual rig offsets (including A-pose rigs).
use super::*;

/// Solve (J Jᵀ + λ² I) v = error. Multiplying v by Jᵀ gives a damped
/// least-squares step, including near a fully extended elbow or knee.
fn step(columns: &[V], error: V) -> V {
    let mut a = V::X * 0.00012;
    let mut b = V::Y * 0.00012;
    let mut c = V::Z * 0.00012;
    for &d in columns {
        a = a + d * d.0;
        b = b + d * d.1;
        c = c + d * d.2;
    }
    let cross = b.cross(c);
    V(
        cross.dot(error),
        c.cross(a).dot(error),
        a.cross(b).dot(error),
    ) * a.dot(cross).recip()
}

impl Rig {
    fn reach(&self, pose: &mut Frame, part: Part, target: V, keep_foot: Option<Q>) -> Res<()> {
        let bones = self.bones(pose);
        for side in SIDES {
            let [clavicle, arm, elbow, hand, ..] = side.arm;
            for (base, chain) in [(clavicle, [arm, elbow, hand]), (Hips, side.leg)] {
                let [a, b, c] = chain;
                if part != b && part != c {
                    continue;
                }
                let root = Bone {
                    p: bones[&a].p,
                    q: bones[&base].q,
                };
                let index = if part == b { 1 } else { 2 };
                let point = |f: &Frame| self.limb(f, side, chain, root)[index].p;
                let V(x, y, z) = pose[a];
                let mut angles = [x, y, z, pose[b].0];
                let set = |p: &mut Frame, q: [f32; 4]| {
                    p.set(a, V(q[0], q[1], q[2]));
                    p.set(b, V(q[3], p[b].1, 0.));
                };
                let count = if part == b { 2 } else { 4 };
                let mut best = (pose.clone(), (target - point(pose)).length());
                if best.1 < 0.0001 {
                    return Ok(());
                }
                if part == c {
                    let h = (target - root.p).length();
                    let l = (bones[&a].p - bones[&b].p).length();
                    let r = (bones[&b].p - bones[&c].p).length();
                    angles[3] = ((h * h - l * l - r * r) / (2. * l * r))
                        .clamp(-1., 1.)
                        .acos()
                        .to_degrees()
                        .min(150.);
                    set(pose, angles);
                }
                for _ in 0..28 {
                    let p = point(pose);
                    let error = target - p;
                    if error.length() < best.1 {
                        best = (pose.clone(), error.length());
                    }
                    if best.1 < 0.0001 {
                        break;
                    }
                    let mut columns = [V::ZERO; 4];
                    for j in 0..count {
                        let mut test = angles;
                        test[j] += 0.1;
                        set(pose, test);
                        let forward = point(pose);
                        test[j] -= 0.2;
                        set(pose, test);
                        columns[j] = (forward - point(pose)) * 0.2f32.to_radians().recip();
                    }
                    let update = step(&columns[..count], error);
                    let increments = columns.map(|v| v.dot(update).to_degrees());
                    let largest = increments.iter().fold(18f32, |m, v| m.max(v.abs()));
                    for j in 0..count {
                        angles[j] += increments[j] * (18. / largest);
                    }
                    set(pose, angles);
                    let V(x, y, z) = pose[a];
                    angles = [x, y, z, pose[b].0];
                }
                *pose = best.0;
                if let Some(previous) = keep_foot {
                    let lower = self.limb(pose, side, chain, root)[1];
                    let V(i, j, k) = (lower.q.inverse() * previous).euler();
                    pose.set(c, V(i, j * side.sign, k * side.sign));
                }
                return Ok(());
            }
        }
        Err("Move a hand, elbow, foot, knee or hips".into())
    }

    /// Keep the soles where they were while shifting the pelvis. Out-of-reach
    /// targets are clipped to normal joint limits rather than stretching bones.
    pub fn pin_feet(&self, before: &Frame, after: &mut Frame) -> Res<()> {
        let bones = self.bones(before);
        for side in SIDES {
            let foot = side.leg[2];
            self.reach(after, foot, bones[&foot].p, Some(bones[&foot].q))?;
        }
        Ok(())
    }

    pub fn move_to(
        &self,
        pose: &mut Frame,
        part: Part,
        target: V,
        mirror: bool,
        pin: bool,
    ) -> Res<()> {
        if !(0. ..=10.).contains(&target.length()) {
            return Err("Invalid target position".into());
        }
        if part == Hips {
            let before = pose.clone();
            pose.set(Offset, (target - self.0[&Hips]) * 100.);
            if pin {
                self.pin_feet(&before, pose)?;
            }
            return Ok(());
        }
        self.reach(pose, part, target, None)?;
        if mirror {
            for side in SIDES {
                if let Some(group) = if side.arm.contains(&part) {
                    Some(&side.arm[..])
                } else if side.leg.contains(&part) {
                    Some(&side.leg[..])
                } else {
                    None
                } {
                    for &p in group {
                        pose.set(p.opposite(), pose[p]);
                    }
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn both_limbs_follow_reachable_targets_without_stretch() {
        let rig = Rig::default();
        for (part, delta) in [
            (RightHand, V(0.07, 0.19, 0.25)),
            (LeftHand, V(-0.12, 0.08, 0.1)),
            (RightFoot, V(0.09, 0.11, 0.13)),
            (LeftFoot, V(-0.05, 0.18, -0.12)),
        ] {
            let mut f = Frame::default();
            let target = rig.bones(&f)[&part].p + delta;
            rig.move_to(&mut f, part, target, true, false).unwrap();
            let bones = rig.bones(&f);
            assert!(
                (bones[&part].p - target).length() < 0.002,
                "{part:?} {target:?} {:?} {f:?}",
                bones[&part].p
            );
            let V(x, y, z) = bones[&part.opposite()].p;
            assert!((V(-x, y, z) - target).length() < 0.002);
            rig.move_to(&mut f, part, V(2.4, 0., 1.), false, false)
                .unwrap();
            assert_eq!(Frame::parse(&json!(f)).unwrap(), f);
            let after = rig.bones(&f);
            for side in SIDES {
                for [a, b, c] in [[side.arm[1], side.arm[2], side.arm[3]], side.leg] {
                    for (i, j) in [(a, b), (b, c)] {
                        let delta =
                            (after[&j].p - after[&i].p).length() - (rig.0[&i] - rig.0[&j]).length();
                        assert!(delta.abs() < 1e-5);
                    }
                }
            }
        }
    }

    #[test]
    fn feet_stay_planted_when_bending_knees() {
        let rig = Rig::default();
        let mut f = Frame::default();
        let before = rig.bones(&f);
        rig.move_to(
            &mut f,
            Hips,
            before[&Hips].p + V(0.02, -0.12, -0.08),
            false,
            true,
        )
        .unwrap();
        let after = rig.bones(&f);
        for foot in [LeftFoot, RightFoot] {
            assert!((after[&foot].p - before[&foot].p).length() < 0.001);
            assert!((after[&foot].q * V::Y - before[&foot].q * V::Y).length() < 0.01);
        }
    }
}
