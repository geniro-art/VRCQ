//! Moves an animation between the joints of a frame and the bones of a
//! motion file. Files keep plain rotations over a T-pose, right-handed with
//! +X at the wearer's left. Only the solver here knows the anatomical angles.
use super::clip::Clip;
use super::*;
use std::collections::BTreeSet;

/// The height of the hips in the T-pose that files are written with.
pub(super) const HIPS: f32 = 0.925;
/// The end of the longest clip, and the most keys that one can have.
pub(super) const LONGEST: u32 = 60000;
pub(super) const MOST_KEYS: usize = 500;
/// Files hold a pose this often, because their players turn between two
/// poses along another path than VRCQ.
const RATE: f32 = 30.;
const DIGITS: [&str; 5] = ["Thumb", "Index", "Middle", "Ring", "Little"];

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Slot {
    Body(Part),
    /// Side, digit and joint, counted from the thumb and the palm.
    Finger(usize, usize, usize),
}

pub(super) struct Joint {
    pub slot: Slot,
    pub parent: Option<usize>,
    /// The names in VRM and in the usual BVH skeleton.
    pub vrm: String,
    pub bvh: String,
    /// Where it is in the T-pose, in metres.
    pub p: V,
}

/// Unity's space is the mirror image of the one in files.
pub(super) fn flip(V(x, y, z): V) -> V {
    V(-x, y, z)
}

pub(super) fn flip_turn(Q(x, y, z, w): Q) -> Q {
    Q(x, -y, -z, w)
}

/// The skeleton of the doll. Every parent comes before its children.
pub(super) fn skeleton() -> Vec<Joint> {
    let rig = Rig::default();
    let mut list: Vec<Joint> = vec![];
    let mut add = |slot, parent, vrm: String, bvh: String, p| {
        list.push(Joint {
            slot,
            parent,
            vrm,
            bvh,
            p,
        });
        list.len() - 1
    };
    let mut parent = None;
    let mut trunk = vec![];
    for (part, vrm, bvh) in [
        (Hips, "hips", "Hips"),
        (Spine, "spine", "Spine"),
        (Chest, "chest", "Spine1"),
        (Neck, "neck", "Neck"),
        (Head, "head", "Head"),
    ] {
        let index = add(
            Slot::Body(part),
            parent,
            vrm.into(),
            bvh.into(),
            rig.0[&part],
        );
        trunk.push(index);
        parent = Some(index);
    }
    for (n, side) in SIDES.into_iter().enumerate() {
        let (vrm, bvh) = [("left", "Left"), ("right", "Right")][n];
        let [shoulder, arm, elbow, hand, ..] = side.arm;
        let [leg, knee, foot] = side.leg;
        let mut parent = trunk[2];
        for (part, a, b) in [
            (shoulder, "Shoulder", "Shoulder"),
            (arm, "UpperArm", "Arm"),
            (elbow, "LowerArm", "ForeArm"),
            (hand, "Hand", "Hand"),
        ] {
            parent = add(
                Slot::Body(part),
                Some(parent),
                format!("{vrm}{a}"),
                format!("{bvh}{b}"),
                rig.0[&part],
            );
        }
        let wrist = rig.0[&hand];
        // The same lengths are in `fingers` of ui/pose-model.ts.
        for (i, digit) in DIGITS.into_iter().enumerate() {
            let s = side.sign;
            let z = [0.029, 0.031, 0.011, -0.01, -0.03][i];
            let (axis, mut p) = if i == 0 {
                (V(0.74 * s, -0.21, 0.64), V(s * 0.037, -0.007, z))
            } else {
                (V(s, 0., (2.45 - i as f32) * 0.05), V(s * 0.091, 0., z))
            };
            p = p + wrist;
            let mut parent = parent;
            for (j, length) in [0.036, 0.026, 0.022].into_iter().enumerate() {
                let joint = if i == 0 {
                    ["Metacarpal", "Proximal", "Distal"][j]
                } else {
                    ["Proximal", "Intermediate", "Distal"][j]
                };
                let short = if i == 4 { "Pinky" } else { digit };
                parent = add(
                    Slot::Finger(n, i, j),
                    Some(parent),
                    format!("{vrm}{digit}{joint}"),
                    format!("{bvh}Hand{short}{}", j + 1),
                    p,
                );
                p = p + axis * ([0.84, 1., 1.09, 1., 0.79][i] * length);
            }
        }
        let mut parent = trunk[0];
        for (part, a, b, p) in [
            (leg, "UpperLeg", "UpLeg", rig.0[&leg]),
            (knee, "LowerLeg", "Leg", rig.0[&knee]),
            (foot, "Foot", "Foot", rig.0[&foot]),
            (
                side.toes,
                "Toes",
                "ToeBase",
                rig.0[&foot] + V(0., -0.066, 0.09),
            ),
        ] {
            parent = add(
                Slot::Body(part),
                Some(parent),
                format!("{vrm}{a}"),
                format!("{bvh}{b}"),
                p,
            );
        }
    }
    list
}

/// The times in seconds at which a file holds the clip, and the poses.
pub(super) fn bake(clip: &Clip, keys: bool) -> Vec<(f32, Frame)> {
    let end = clip.duration();
    if clip.times().count() < 2 {
        return [0, end].map(|ms| (ms as f32 / 1000., clip.at(ms))).into();
    }
    let count = (end as f32 * RATE / 1000. - 0.01).ceil() as u32;
    let mut times: Vec<_> = (0..count)
        .map(|i| (i as f32 * 1000. / RATE).round() as u32)
        .collect();
    if keys {
        times.extend(clip.times().filter(|at| *at < end));
        times.push(end);
    } else {
        times.push((count as f32 * 1000. / RATE).round() as u32);
    }
    times.sort_unstable();
    times.dedup();
    times
        .into_iter()
        .map(|ms| (ms as f32 / 1000., clip.at(ms)))
        .collect()
}

/// The rotation of every joint of the skeleton in its parent, in the space of files.
pub(super) fn turns(rig: &Rig, frame: &Frame, joints: &[Joint]) -> Vec<Q> {
    let bones = rig.bones(frame);
    let fingers = [0, 1].map(|n| finger_turns(frame, SIDES[n]));
    joints
        .iter()
        .map(|joint| {
            flip_turn(match joint.slot {
                Slot::Finger(side, i, j) => fingers[side][i][j],
                Slot::Body(LeftToes) => Q::axis(V::X, frame[LeftToes].0),
                Slot::Body(RightToes) => Q::axis(V::X, frame[RightToes].0),
                Slot::Body(part) => match joint.parent.map(|i| joints[i].slot) {
                    Some(Slot::Body(parent)) => bones[&parent].q.inverse() * bones[&part].q,
                    _ => bones[&part].q,
                },
            })
        })
        .collect()
}

// How far each joint of a finger turns, in radians. The curl of the finger is
// the first number, and one unit of a muscle the second. The same numbers are
// in `posed` of ui/pose-model.ts.
const CURL: [[f32; 3]; 2] = [[0.8, 0.8, 0.8], [1.25, 1.52, 1.08]];
const BEND: [[f32; 3]; 2] = [[0.35, 0.65, 0.6], [0.75, 0.84, 0.6]];
const RANGE: [[f32; 3]; 2] = [[0.32, 1.25, 1.51], [1.67, 1.81, 1.81]];
const FAN: [f32; 5] = [0.44, 0.35, 0.13, 0.13, 0.35];

fn fan(i: usize) -> f32 {
    (i as f32 - 2.4) * 0.24
}

fn outward(i: usize) -> f32 {
    if i > 2 { 1. } else { -1. }
}

fn finger_turns(frame: &Frame, side: Side) -> [[Q; 3]; 5] {
    let s = side.sign;
    let V(thumb, index, middle) = frame[side.arm[4]];
    let V(ring, little, spread) = frame[side.arm[5]];
    let V(a, b, c) = frame[side.spreads[0]];
    let V(d, e, _) = frame[side.spreads[1]];
    let spread = spread / 100.;
    let limit = |v: f32| v.clamp(-1., 1.);
    std::array::from_fn(|i| {
        let flex = [thumb, index, middle, ring, little][i] / 100.;
        let k = usize::from(i > 0);
        let own = frame[side.digits[i]].array();
        let bend: [f32; 3] = std::array::from_fn(|j| {
            let curl = RANGE[k][j] * (1. - flex) - 1.;
            flex * CURL[k][j] + (curl - limit(curl - own[j] * 0.02)) * BEND[k][j]
        });
        let base = if i > 0 { spread * 1.5 - 0.5 } else { spread };
        let apart = (limit(base + [a, b, c, d, e][i] * 0.02) - base.max(-1.)) * FAN[i];
        let turn = |axis, radians: f32| Q::axis(axis, s * radians.to_degrees());
        if i == 0 {
            let open = 0.26 * spread * (1. - 0.8 * flex) + apart;
            [
                turn(V::Z, -bend[0]) * turn(V::Y, 0.64 * flex - open),
                turn(V::Y, bend[1]),
                turn(V::Y, bend[2]),
            ]
        } else {
            [
                turn(V::Y, fan(i) * spread + outward(i) * apart) * turn(V::Z, -bend[0]),
                turn(V::Z, -bend[1]),
                turn(V::Z, -bend[2]),
            ]
        }
    })
}

/// How far a muscle is from what the values of its own joint can reach, once
/// the whole finger puts it at `base`.
fn missing(base: f32, own: f32) -> f32 {
    let end = (base - own * 0.02).clamp(-1., 1.);
    (base - end - own * 0.02).abs() + (own.abs() - 100.).max(0.) * 0.02
}

/// The reverse of `finger_turns`. What the curl and the spread of the whole
/// hand don't explain goes to the values of each joint. Those have limits, so
/// look for another curl or spread if the obvious one asks for too much.
fn read_fingers(frame: &mut Frame, side: Side, turns: [[Q; 3]; 5]) {
    let s = side.sign;
    let mut bends = [[0f32; 3]; 5];
    let mut open = [0f32; 5];
    for (i, joints) in turns.iter().enumerate() {
        let (base, out, next, sign) = if i == 0 {
            let [z, y, _] = joints[0].split([V::Z, V::Y, V::X]);
            (z, y, V::Y, s)
        } else {
            let [y, z, _] = joints[0].split([V::Y, V::Z, V::X]);
            (z, y, V::Z, -s)
        };
        open[i] = s * out.to_radians();
        bends[i] = [
            -s * base,
            sign * joints[1].twist(next),
            sign * joints[2].twist(next),
        ]
        .map(f32::to_radians);
    }
    let own_bend = |i: usize, flex: f32| -> [f32; 3] {
        let k = usize::from(i > 0);
        std::array::from_fn(|j| (bends[i][j] - flex * CURL[k][j]) / BEND[k][j] * 50.)
    };
    let bend_cost = |i: usize, flex: f32| {
        let own = own_bend(i, flex);
        let ranges = RANGE[usize::from(i > 0)];
        (0..3)
            .map(|j| missing(ranges[j] * (1. - flex) - 1., own[j]))
            .sum::<f32>()
    };
    let own_open = |i: usize, spread: f32, thumb: f32| {
        let rest = if i == 0 {
            0.64 * thumb - open[0] - 0.26 * spread * (1. - 0.8 * thumb)
        } else {
            (open[i] - fan(i) * spread) * outward(i)
        };
        rest / FAN[i] * 50.
    };
    let open_cost = |i: usize, spread: f32, thumb: f32| {
        let base = if i > 0 { spread * 1.5 - 0.5 } else { spread };
        missing(-base.max(-1.), own_open(i, spread, thumb))
    };
    let steps = |from: f32, to: f32| {
        let count = ((to - from) / 0.05).round() as i32;
        (0..=count).map(move |i| from + i as f32 * 0.05)
    };
    let mut flex: [f32; 5] = std::array::from_fn(|i| {
        let k = usize::from(i > 0);
        // The base of the thumb hardly follows its curl in the game.
        let used = 1 - k..3;
        let whole = CURL[k][used.clone()].iter().map(|c| c * c).sum::<f32>();
        (used.map(|j| CURL[k][j] * bends[i][j]).sum::<f32>() / whole).clamp(-0.2, 1.)
    });
    let whole = (1..5).map(|i| fan(i) * fan(i)).sum::<f32>();
    let mut spread = ((1..5).map(|i| fan(i) * open[i]).sum::<f32>() / whole).clamp(-0.3, 1.);
    const NEAR: f32 = 0.005;
    for (i, flex) in flex.iter_mut().enumerate().skip(1) {
        let mut best = (bend_cost(i, *flex), *flex);
        if best.0 > NEAR {
            for v in steps(-0.2, 1.) {
                let cost = bend_cost(i, v);
                if cost < best.0 {
                    best = (cost, v);
                }
            }
            *flex = best.1;
        }
    }
    let hand_cost = |spread: f32, thumb: f32| {
        bend_cost(0, thumb) + (0..5).map(|i| open_cost(i, spread, thumb)).sum::<f32>()
    };
    let mut best = (hand_cost(spread, flex[0]), spread, flex[0]);
    if best.0 > NEAR {
        for a in steps(-0.3, 1.) {
            for b in steps(-0.2, 1.) {
                let cost = hand_cost(a, b);
                if cost < best.0 {
                    best = (cost, a, b);
                }
            }
        }
        (_, spread, flex[0]) = best;
    }
    let own = |v: f32| if v.abs() < 0.5 { 0. } else { v };
    for (i, part) in side.digits.into_iter().enumerate() {
        let [a, b, c] = own_bend(i, flex[i]).map(own);
        frame.set(part, V(a, b, c));
    }
    let apart: [f32; 5] = std::array::from_fn(|i| own(own_open(i, spread, flex[0])));
    let [thumb, index, middle, ring, little] = flex.map(|v| v * 100.);
    frame.set(side.arm[4], V(thumb, index, middle));
    frame.set(side.arm[5], V(ring, little, spread * 100.));
    frame.set(side.spreads[0], V(apart[0], apart[1], apart[2]));
    frame.set(side.spreads[1], V(apart[3], apart[4], 0.));
}

/// The reverse of the fingers in `Rig::channels`, which has the same numbers.
fn read_muscles(frame: &mut Frame, side: Side, muscles: &[[f32; 4]; 5]) {
    let round = |v: f32| (v * 100.).round() / 100.;
    let flex: [f32; 5] = std::array::from_fn(|i| {
        let [_, _, b, c] = muscles[i];
        let [_, y, z] = RANGE[usize::from(i > 0)];
        round((1. - ((b + 1.) / y + (c + 1.) / z) / 2.).clamp(-0.2, 1.))
    });
    let whole = (1..5).map(|i| (muscles[i][1] + 0.5) / 1.5).sum::<f32>() / 4.;
    let spread = round(whole.clamp(-0.3, 1.));
    let mut apart = [0.; 5];
    for (i, [a, open, b, c]) in muscles.iter().enumerate() {
        let range = RANGE[usize::from(i > 0)];
        let own = |j: usize, v: f32| round((range[j] * (1. - flex[i]) - 1. - v) * 50.);
        frame.set(side.digits[i], V(own(0, *a), own(1, *b), own(2, *c)));
        let fan = if i > 0 { spread * 1.5 - 0.5 } else { spread };
        apart[i] = round((open - fan) * 50.);
    }
    let [thumb, index, middle, ring, little] = flex.map(|v| v * 100.);
    frame.set(side.arm[4], V(thumb, index, middle));
    frame.set(side.arm[5], V(ring, little, spread * 100.));
    frame.set(side.spreads[0], V(apart[0], apart[1], apart[2]));
    frame.set(side.spreads[1], V(apart[3], apart[4], 0.));
}

/// Two sets of angles make the same rotation. Take the one within the limits
/// of the joint, and then the one closer to the pose before.
fn choose(part: Part, before: V, order: impl Fn([f32; 3]) -> V, [a, b, c]: [f32; 3]) -> V {
    let mut best = (f32::MAX, V::ZERO);
    for angles in [[a, b, c], [a + 180., 180. - b, c + 180.]] {
        let turned = angles.map(|v| (v + 180.).rem_euclid(360.) - 180.);
        let (low, high) = part.limits();
        let [low, high, old, mut new] = [low, high, before, order(turned)].map(V::array);
        for i in 0..3 {
            let other = new[i] + 360f32.copysign(old[i] - new[i]);
            if (old[i] - new[i]).abs() > 180. && (low[i]..=high[i]).contains(&other) {
                new[i] = other;
            }
        }
        let value = V(new[0], new[1], new[2]);
        let cost = (part.bound(value) - value).length() * 100. + (value - before).length();
        if cost < best.0 {
            best = (cost, value);
        }
    }
    best.1
}

/// How far to roll an upper limb so that its hinge bends the lower one to
/// where it is. `off` and `along` are the direction of the lower limb across
/// the upper one, and it should have only the second.
fn roll(off: f32, along: f32) -> f32 {
    let bent = off.hypot(along);
    let angle = off.atan2(along).to_degrees();
    // A nearly straight limb has no clear direction, and may bend back a little.
    if bent < 1e-4 || bent < 0.3 && angle.abs() > 90. {
        return 0.;
    }
    angle * (bent / 0.1).min(1.)
}

/// Finds the joint values for the rotations of a file in Unity's space. Every
/// joint works from its solved parent, so a child makes up for a limit.
fn solve(turn: &dyn Fn(Slot) -> Option<Q>, offset: V, before: &Frame) -> Frame {
    let body = |part| turn(Slot::Body(part));
    let mut f = Frame(PARTS.map(|p| (p, V::ZERO)).into());
    f.set(Offset, offset);
    let angles = |q: Q, part: Part, s: f32| {
        let old = before[part];
        choose(
            part,
            old,
            |[y, x, z]| V(x, s * y, s * z),
            q.split([V::Y, V::X, V::Z]),
        )
    };
    let mut trunk = [Q::ID; 5];
    let mut parent = Q::ID;
    for (i, part) in [Hips, Spine, Chest, Neck, Head].into_iter().enumerate() {
        if let Some(q) = body(part) {
            f.set(part, angles(parent.inverse() * q, part, 1.));
        }
        parent = parent * Q::angles(f[part]);
        trunk[i] = parent;
    }
    for (n, side) in SIDES.into_iter().enumerate() {
        let s = side.sign;
        let [clavicle, arm, elbow, hand, ..] = side.arm;
        let mut base = trunk[2];
        if let Some(q) = body(clavicle) {
            let [z, y, _] = (base.inverse() * q).split([V::Z, V::Y, V::X]);
            f.set(clavicle, V(s * z, -s * y, 0.));
            base = base * Q::axis(V::Z, s * f[clavicle].0) * Q::axis(V::Y, -s * f[clavicle].1);
        }
        if let (Some(upper), Some(lower)) = (body(arm), body(elbow)) {
            let V(_, y, z) = upper.inverse() * lower * (V::X * s);
            let local = base.inverse() * upper * Q::axis(V::X, roll(-y, z));
            let order = |[z, y, x]: [f32; 3]| V(s * z, -s * y, x);
            f.set(
                arm,
                choose(arm, before[arm], order, local.split([V::Z, V::Y, V::X])),
            );
            let V(x, y, z) = f[arm];
            let upper = base * Q::axis(V::Z, s * x) * Q::axis(V::Y, -s * y) * Q::axis(V::X, z);
            let rest = upper.inverse() * lower;
            let V(x, _, z) = rest * (V::X * s);
            f.set(elbow, V(z.atan2(s * x).to_degrees(), 0., 0.));
            let folded = Q::axis(V::Y, -s * f[elbow].0);
            let mut twist = (folded.inverse() * rest).twist(V::X);
            if let Some(q) = body(hand) {
                // A wrist cannot roll, so the forearm does.
                let local = (upper * folded * Q::axis(V::X, twist)).inverse() * q;
                let [x, z, y] = local.split([V::X, V::Z, V::Y]);
                f.set(hand, V(-s * z, -s * y, 0.));
                twist = (twist + x + 180.).rem_euclid(360.) - 180.;
            }
            f.set(elbow, V(f[elbow].0, twist, 0.));
        }
        let [leg, knee, foot] = side.leg;
        if let (Some(upper), Some(lower)) = (body(leg), body(knee)) {
            let base = trunk[0];
            let V(x, _, z) = upper.inverse() * lower * (V::Y * -1.);
            let local = base.inverse() * upper * Q::axis(V::Y, roll(-x, -z));
            let order = |[x, z, y]: [f32; 3]| V(-x, s * z, s * y);
            f.set(
                leg,
                choose(leg, before[leg], order, local.split([V::X, V::Z, V::Y])),
            );
            let V(x, y, z) = f[leg];
            let upper = base * Q::axis(V::X, -x) * Q::axis(V::Z, s * y) * Q::axis(V::Y, s * z);
            let rest = upper.inverse() * lower;
            let V(_, y, z) = rest * (V::Y * -1.);
            let bend = (-z).atan2(-y).to_degrees();
            let bend = knee.bound(V(bend, 0., 0.)).0;
            let twist = s * (Q::axis(V::X, -bend) * rest).twist(V::Y);
            f.set(knee, V(bend, twist, 0.));
            if let Some(q) = body(foot) {
                let shin = upper * Q::axis(V::X, bend) * Q::axis(V::Y, s * f[knee].1);
                f.set(foot, angles(shin.inverse() * q, foot, s));
                if let Some(toes) = body(side.toes) {
                    f.set(side.toes, V((q.inverse() * toes).twist(V::X), 0., 0.));
                }
            }
        }
        // Without finger bones, a relaxed hand looks better than a stiff one.
        let known = (0..5).any(|i| turn(Slot::Finger(n, i, 0)).is_some());
        if let Some(wrist) = body(hand).filter(|_| known) {
            let turns = std::array::from_fn(|i| {
                let mut parent = wrist;
                std::array::from_fn(|j| {
                    let q = turn(Slot::Finger(n, i, j)).unwrap_or(parent);
                    std::mem::replace(&mut parent, q).inverse() * q
                })
            });
            read_fingers(&mut f, side, turns);
        } else {
            let relaxed = Frame::default();
            for part in &side.arm[4..] {
                f.set(*part, relaxed[*part]);
            }
        }
    }
    for v in f.0.values_mut() {
        let [x, y, z] = v.array().map(|n| (n * 100.).round() / 100.);
        *v = V(x, y, z);
    }
    f
}

/// One moment of a file: each bone's turn away from the T-pose and the way
/// of the hips from there in metres, both in the space of files.
pub(super) struct Moment {
    pub ms: u32,
    pub turns: BTreeMap<Slot, Q>,
    pub hips: V,
    /// Each finger's muscles, for a file that has them: the first joint, the
    /// spread and the other two joints.
    pub fingers: Option<[[[f32; 4]; 5]; 2]>,
}

/// A smooth blend. The slopes are for the whole way between the two values.
pub(super) fn hermite(a: f32, out: f32, b: f32, into: f32, t: f32) -> f32 {
    let (t2, t3) = (t * t, t * t * t);
    (2. * t3 - 3. * t2 + 1.) * a
        + (t3 - 2. * t2 + t) * out
        + (3. * t2 - 2. * t3) * b
        + (t3 - t2) * into
}

/// The times to read a file at: its own, and often enough to follow a turn.
pub(super) fn sample_times(own: impl Iterator<Item = f32>) -> Vec<u32> {
    let mut times = BTreeSet::from([0]);
    let mut end = 0;
    for t in own {
        let ms = (t * 1000.).round().clamp(0., LONGEST as f32) as u32;
        end = end.max(ms);
        if times.len() < 4000 {
            times.insert(ms);
        }
    }
    let grid = (0..).map(|i| (i as f32 * 1000. / RATE).round() as u32);
    times.extend(grid.take_while(|t| *t < end));
    times.insert(end);
    times.into_iter().collect()
}

pub(super) fn assemble(mut moments: Vec<Moment>) -> Res<Clip> {
    let first = moments.first().ok_or("No animation in this file")?;
    let start = V(first.hips.0, 0., first.hips.2);
    // A recording can begin anywhere in the room.
    if moments
        .iter()
        .any(|m| m.hips.0.abs() > 1. || m.hips.2.abs() > 1.)
    {
        for m in &mut moments {
            m.hips = m.hips - start;
        }
    }
    let end = moments.last().map_or(0, |m| m.ms);
    let still = moments.iter().all(|m| {
        (m.hips - moments[0].hips).length() < 1e-5
            && m.fingers == moments[0].fingers
            && m.turns
                .iter()
                .zip(&moments[0].turns)
                .all(|((_, a), (_, b))| (a.vector().dot(b.vector()) + a.3 * b.3).abs() > 1. - 1e-6)
    });
    if still {
        moments.truncate(1);
    }
    let mut samples: Vec<(u32, Frame)> = vec![];
    let mut before = Frame::default();
    for m in &moments {
        let turn = |slot| m.turns.get(&slot).map(|q| flip_turn(*q));
        let mut frame = solve(&turn, flip(m.hips) * 100., &before);
        for (side, muscles) in SIDES.into_iter().zip(m.fingers.iter().flatten()) {
            read_muscles(&mut frame, side, muscles);
        }
        if let Some((last, old)) = samples.last() {
            // The angles jump where a turn passes their limits, but the pose
            // doesn't. Don't blend the wrong way around.
            let jumps = [Hips, LeftArm, RightArm, LeftElbow, RightElbow]
                .into_iter()
                .any(|p| {
                    let [x, y, z] = (frame[p] - old[p]).array();
                    x.abs().max(y.abs()).max(z.abs()) > 90.
                });
            if jumps && m.ms > last + 1 {
                samples.push((m.ms - 1, old.clone()));
            }
        }
        before = frame.clone();
        samples.push((m.ms, frame));
    }
    if still {
        let length = if end == 0 { 1000 } else { end };
        return Ok(Clip::new(length, samples.remove(0).1, vec![]));
    }
    let keys = reduce(samples);
    let frame = keys[0].1.clone();
    Ok(Clip::new(end, frame, keys))
}

/// Keeps the poses that the others can be blended from.
fn reduce(samples: Vec<(u32, Frame)>) -> Vec<(u32, Frame)> {
    let values: Vec<Vec<f32>> = samples
        .iter()
        .map(|(_, frame)| frame.0.values().flat_map(|v| v.array()).collect())
        .collect();
    let mut allowed = 0.1;
    loop {
        let mut kept = vec![false; samples.len()];
        kept[0] = true;
        kept[samples.len() - 1] = true;
        let mut open = vec![(0, samples.len() - 1)];
        while let Some((a, b)) = open.pop() {
            let (from, to) = (samples[a].0 as f32, samples[b].0 as f32);
            let mut worst = (allowed, 0);
            for i in a + 1..b {
                let t = (samples[i].0 as f32 - from) / (to - from);
                for ((v, x), y) in values[i].iter().zip(&values[a]).zip(&values[b]) {
                    let error = (x + (y - x) * t - v).abs();
                    if error > worst.0 {
                        worst = (error, i);
                    }
                }
            }
            if worst.1 > 0 {
                kept[worst.1] = true;
                open.extend([(a, worst.1), (worst.1, b)]);
            }
        }
        if kept.iter().filter(|k| **k).count() <= MOST_KEYS {
            return samples
                .into_iter()
                .zip(kept)
                .filter_map(|(sample, keep)| keep.then_some(sample))
                .collect();
        }
        allowed *= 1.6;
    }
}
