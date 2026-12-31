//! The editor, MCP and shot player use the same articulated body. Angles are
//! in degrees. Positions in a frame are centimetres, tracking space is metres.
mod anim;
mod bvh;
mod calibration;
pub(crate) mod clip;
mod fbx;
mod ik;
pub(crate) mod library;
mod math;
mod motion;
mod names;
pub(crate) mod output;
mod vrma;

use crate::model::Res;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;

use Part::*;
use math::Q;
pub(crate) use math::V;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Part {
    Offset,
    Hips,
    Spine,
    Chest,
    Neck,
    Head,
    LeftShoulder,
    LeftArm,
    LeftElbow,
    LeftHand,
    LeftFingers,
    LeftGrip,
    RightShoulder,
    RightArm,
    RightElbow,
    RightHand,
    RightFingers,
    RightGrip,
    LeftLeg,
    LeftKnee,
    LeftFoot,
    LeftToes,
    LeftThumb,
    LeftIndex,
    LeftMiddle,
    LeftRing,
    LeftLittle,
    LeftSpread,
    LeftSpreadEnd,
    RightLeg,
    RightKnee,
    RightFoot,
    RightToes,
    RightThumb,
    RightIndex,
    RightMiddle,
    RightRing,
    RightLittle,
    RightSpread,
    RightSpreadEnd,
}

pub(crate) const PARTS: [Part; 40] = [
    Offset,
    Hips,
    Spine,
    Chest,
    Neck,
    Head,
    LeftShoulder,
    LeftArm,
    LeftElbow,
    LeftHand,
    LeftFingers,
    LeftGrip,
    RightShoulder,
    RightArm,
    RightElbow,
    RightHand,
    RightFingers,
    RightGrip,
    LeftLeg,
    LeftKnee,
    LeftFoot,
    LeftToes,
    LeftThumb,
    LeftIndex,
    LeftMiddle,
    LeftRing,
    LeftLittle,
    LeftSpread,
    LeftSpreadEnd,
    RightLeg,
    RightKnee,
    RightFoot,
    RightToes,
    RightThumb,
    RightIndex,
    RightMiddle,
    RightRing,
    RightLittle,
    RightSpread,
    RightSpreadEnd,
];

#[derive(Clone, Copy)]
pub(crate) struct Side {
    pub sign: f32,
    pub arm: [Part; 6],
    pub leg: [Part; 3],
    pub toes: Part,
    /// Moves each of the three joints of a finger from where the curl puts it,
    /// in percent of its whole range. Positive bends.
    pub digits: [Part; 5],
    /// The same for the spread at the knuckles: thumb, index and middle, then ring and little.
    pub spreads: [Part; 2],
}

pub(crate) const SIDES: [Side; 2] = [
    Side {
        sign: -1.,
        arm: [
            LeftShoulder,
            LeftArm,
            LeftElbow,
            LeftHand,
            LeftFingers,
            LeftGrip,
        ],
        leg: [LeftLeg, LeftKnee, LeftFoot],
        toes: LeftToes,
        digits: [LeftThumb, LeftIndex, LeftMiddle, LeftRing, LeftLittle],
        spreads: [LeftSpread, LeftSpreadEnd],
    },
    Side {
        sign: 1.,
        arm: [
            RightShoulder,
            RightArm,
            RightElbow,
            RightHand,
            RightFingers,
            RightGrip,
        ],
        leg: [RightLeg, RightKnee, RightFoot],
        toes: RightToes,
        digits: [RightThumb, RightIndex, RightMiddle, RightRing, RightLittle],
        spreads: [RightSpread, RightSpreadEnd],
    },
];

impl Part {
    /// At least as far as Humanoid's muscles go. Saved poses rely on these, so
    /// they can only grow.
    fn limits(self) -> (V, V) {
        match self {
            Offset => (V(-100., -100., -100.), V(100., 100., 100.)),
            Hips => (V(-90., -180., -180.), V(90., 180., 180.)),
            Spine | Chest => (V(-40., -40., -40.), V(40., 40., 40.)),
            Neck | Head => (V(-40., -60., -40.), V(40., 60., 40.)),
            LeftShoulder | RightShoulder => (V(-15., -15., 0.), V(30., 30., 0.)),
            LeftArm | RightArm => (V(-100., -70., -100.), V(100., 140., 100.)),
            LeftElbow | RightElbow => (V(0., -90., 0.), V(160., 101., 0.)),
            LeftHand | RightHand => (V(-80., -40., 0.), V(80., 40., 0.)),
            // Below zero the fingers bend back and cross, as far as Humanoid goes.
            LeftFingers | RightFingers => (V(-20., -20., -20.), V(100., 100., 100.)),
            LeftGrip | RightGrip => (V(-20., -20., -30.), V(100., 100., 100.)),
            LeftLeg | RightLeg => (V(-45., -60., -60.), V(120., 70., 60.)),
            LeftKnee | RightKnee => (V(0., -90., 0.), V(160., 90., 0.)),
            LeftFoot | RightFoot => (V(-50., -35., -30.), V(60., 35., 30.)),
            LeftToes | RightToes => (V(-50., 0., 0.), V(50., 0., 0.)),
            LeftSpreadEnd | RightSpreadEnd => (V(-100., -100., 0.), V(100., 100., 0.)),
            // The digits and their spreads.
            _ => (V(-100., -100., -100.), V(100., 100., 100.)),
        }
    }

    fn bound(self, V(x, y, z): V) -> V {
        let (a, b) = self.limits();
        V(x.clamp(a.0, b.0), y.clamp(a.1, b.1), z.clamp(a.2, b.2))
    }

    fn opposite(self) -> Self {
        for (a, b) in SIDES[0]
            .arm
            .into_iter()
            .zip(SIDES[1].arm)
            .chain(SIDES[0].leg.into_iter().zip(SIDES[1].leg))
            .chain([(SIDES[0].toes, SIDES[1].toes)])
            .chain(SIDES[0].digits.into_iter().zip(SIDES[1].digits))
            .chain(SIDES[0].spreads.into_iter().zip(SIDES[1].spreads))
        {
            if a == self {
                return b;
            }
            if b == self {
                return a;
            }
        }
        self
    }

    pub fn schema() -> Value {
        Value::Array(
            PARTS
                .map(|p| {
                    let (min, max) = p.limits();
                    json!({"id":p,"min":min,"max":max})
                })
                .into(),
        )
    }
}

/// Joints use anatomical directions, so a left/right copy doesn't have to
/// invert any of the limb angles. A partial frame starts at the relaxed pose.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(transparent)]
pub(crate) struct Frame(BTreeMap<Part, V>);

impl std::ops::Index<Part> for Frame {
    type Output = V;
    fn index(&self, p: Part) -> &V {
        &self.0[&p]
    }
}

impl Default for Frame {
    fn default() -> Self {
        let mut pose = Self(PARTS.map(|p| (p, V::ZERO)).into());
        for side in SIDES {
            let [_, arm, elbow, hand, fingers, grip] = side.arm;
            pose.set(arm, V(-76., -7., -22.));
            pose.set(elbow, V(21., 0., 0.));
            pose.set(hand, V(5., 0., 0.));
            pose.set(fingers, V(20., 14., 20.));
            pose.set(grip, V(27., 33., 16.));
            let [leg, knee, foot] = side.leg;
            pose.set(leg, V(3., 4., 6.));
            pose.set(knee, V(6., 0., 0.));
            pose.set(foot, V(-3., 0., -4.));
        }
        pose
    }
}

impl Frame {
    fn set(&mut self, p: Part, v: V) {
        self.0.insert(p, p.bound(v));
    }

    pub fn parse(value: &Value) -> Res<Self> {
        let mut pose = Self::default();
        pose.patch(value)?;
        Ok(pose)
    }

    pub fn patch(&mut self, value: &Value) -> Res<()> {
        let input: BTreeMap<Part, V> =
            serde_json::from_value(value.clone()).map_err(|e| e.to_string())?;
        for (p, v) in input {
            if p.bound(v) != v {
                return Err(format!("Out of range: {p:?}"));
            }
            self.set(p, v);
        }
        Ok(())
    }

    pub fn preset(name: &str) -> Res<Self> {
        let mut p = Self::default();
        match name {
            "rest" => (),
            "t" => p = Self(PARTS.map(|p| (p, V::ZERO)).into()),
            "wave" => {
                p.set(RightArm, V(-22., 22., -83.));
                p.set(RightElbow, V(110., 27., 0.));
                p.set(RightHand, V(-2., -9., 0.));
                p.set(RightFingers, V::ZERO);
                p.set(RightGrip, V(0., 0., 62.));
                p.set(Head, V(0., -7., -9.));
            }
            "reach" => {
                p.set(RightArm, V(-23., 62., -32.));
                p.set(RightElbow, V(24., -25., 0.));
                p.set(RightFingers, V(70., 0., 92.));
                p.set(RightGrip, V(96., 100., 0.));
                p.set(Chest, V(6., -22., 0.));
                p.set(Head, V(0., 15., 0.));
            }
            "sit" => {
                p.set(Offset, V(0., -41., -22.));
                for Side {
                    arm: [_, arm, elbow, ..],
                    leg: [leg, knee, foot],
                    ..
                } in SIDES
                {
                    p.set(leg, V(90., 6., 0.));
                    p.set(knee, V(92., 0., 0.));
                    p.set(foot, V(-2., 0., 0.));
                    p.set(arm, V(-82., 10., -12.));
                    p.set(elbow, V(57., 0., 0.));
                }
            }
            _ => return Err("Unknown pose".into()),
        }
        Ok(p)
    }

    pub fn mirror(&self) -> Self {
        let mut result = self.clone();
        for (&part, &v) in &self.0 {
            let other = part.opposite();
            let value = if part == Offset {
                V(-v.0, v.1, v.2)
            } else if part == other {
                V(v.0, -v.1, -v.2)
            } else {
                v
            };
            result.set(other, value);
        }
        result
    }

    pub fn interpolate(&self, b: &Self, t: f32) -> Self {
        let mut pose = self.clone();
        for (&p, &v) in &self.0 {
            pose.set(p, v + (b[p] - v) * t);
        }
        pose
    }
}

// Only the T-pose pivots are passed to the 3D editor.
#[derive(Debug, Clone, Serialize)]
#[serde(transparent)]
pub(crate) struct Rig(
    BTreeMap<Part, V>,
    #[serde(skip)] Option<Box<calibration::Calibration>>,
);

impl Default for Rig {
    fn default() -> Self {
        let mut joints = BTreeMap::from([
            (Hips, V(0., 0.925, 0.)),
            (Spine, V(0., 1.04, 0.)),
            (Chest, V(0., 1.25, 0.)),
            (Neck, V(0., 1.465, 0.)),
            (Head, V(0., 1.525, 0.)),
        ]);
        for Side {
            sign: s,
            arm: [clavicle, arm, elbow, hand, ..],
            leg: [leg, knee, foot],
            ..
        } in SIDES
        {
            joints.extend([
                (clavicle, V(s * 0.062, 1.412, 0.)),
                (arm, V(s * 0.189, 1.402, 0.)),
                (elbow, V(s * 0.481, 1.402, 0.)),
                (hand, V(s * 0.731, 1.402, 0.)),
                (leg, V(s * 0.093, 0.896, 0.)),
                (knee, V(s * 0.093, 0.473, 0.)),
                (foot, V(s * 0.093, 0.082, 0.)),
            ]);
        }
        Self(joints, None)
    }
}

#[derive(Clone, Copy, Debug, Serialize)]
pub(crate) struct Bone {
    pub p: V,
    pub q: Q,
}

pub(crate) type Bones = BTreeMap<Part, Bone>;

impl Rig {
    fn child(&self, from: Part, parent: Bone, to: Part, rotation: Q) -> Bone {
        Bone {
            p: parent.p + parent.q * (self.0[&to] - self.0[&from]),
            q: parent.q * rotation,
        }
    }

    pub fn bones(&self, pose: &Frame) -> Bones {
        let hips = Bone {
            p: self.0[&Hips] + pose[Offset] * 0.01,
            q: Q::angles(pose[Hips]),
        };
        let mut bones = BTreeMap::from([(Hips, hips)]);
        let mut parent = Hips;
        for part in [Spine, Chest, Neck, Head] {
            let bone = self.child(parent, bones[&parent], part, Q::angles(pose[part]));
            bones.insert(part, bone);
            parent = part;
        }
        for side in SIDES {
            let s = side.sign;
            let [clavicle, arm, elbow, hand, ..] = side.arm;
            let V(lift, swing, _) = pose[clavicle];
            let root = self.child(
                Chest,
                bones[&Chest],
                clavicle,
                Q::axis(V::Z, s * lift) * Q::axis(V::Y, -s * swing),
            );
            bones.insert(clavicle, root);
            for (chain, base, source) in
                [([arm, elbow, hand], clavicle, root), (side.leg, Hips, hips)]
            {
                let a = chain[0];
                let upper = self.child(base, source, a, Q::ID);
                let limb = self.limb(pose, side, chain, upper);
                bones.extend(chain.into_iter().zip(limb));
            }
        }
        bones
    }

    fn limb(&self, pose: &Frame, side: Side, [a, b, c]: [Part; 3], root: Bone) -> [Bone; 3] {
        let s = side.sign;
        let V(x, y, z) = pose[a];
        let V(bend, twist, _) = pose[b];
        let V(i, j, k) = pose[c];
        let (upper, lower, end) = if a == side.arm[1] {
            (
                Q::axis(V::Z, s * x) * Q::axis(V::Y, -s * y) * Q::axis(V::X, z),
                Q::axis(V::Y, -s * bend) * Q::axis(V::X, twist),
                Q::axis(V::Z, -s * i) * Q::axis(V::Y, -s * j),
            )
        } else {
            (
                Q::axis(V::X, -x) * Q::axis(V::Z, s * y) * Q::axis(V::Y, s * z),
                Q::axis(V::X, bend) * Q::axis(V::Y, s * twist),
                Q::angles(V(i, s * j, s * k)),
            )
        };
        let upper = Bone {
            p: root.p,
            q: root.q * upper,
        };
        let lower = self.child(a, upper, b, lower);
        [upper, lower, self.child(b, lower, c, end)]
    }
}

/// An edit is pure, even while another preview is being played. Dispatch to
/// the transport is a separate, explicitly armed operation.
impl Rig {
    pub fn solve(&self, request: &Value) -> Res<Frame> {
        if request.get("rig").is_some() {
            return Err("Skeleton supplied by the current avatar".into());
        }
        let mut pose = match request.get("frame") {
            Some(frame) => Frame::parse(frame)?,
            None => Frame::preset(request["preset"].as_str().unwrap_or("rest"))?,
        };
        let pin = request["pin"] == true;
        if let Some(next) = request.get("next") {
            let blend = request["blend"]
                .as_f64()
                .filter(|v| (0.0..=1.).contains(v))
                .ok_or("Expected a blend from zero to one")? as f32;
            pose = pose.interpolate(&Frame::parse(next)?, blend);
        }
        if let Some(edit) = request.get("edit") {
            let previous = pose.clone();
            pose.patch(edit)?;
            if pin && (pose[Hips] != previous[Hips] || pose[Offset] != previous[Offset]) {
                self.pin_feet(&previous, &mut pose)?;
            }
        }
        if let Some(target) = request.get("target") {
            let part: Part = request.get("part").map_or(Ok(RightHand), |part| {
                serde_json::from_value(part.clone()).map_err(|e| e.to_string())
            })?;
            let point = serde_json::from_value(target.clone()).map_err(|e| e.to_string())?;
            self.move_to(&mut pose, part, point, request["mirror"] == true, pin)?;
        } else if request["mirror"] == true {
            pose = pose.mirror();
        }
        Ok(pose)
    }

    pub fn preview(&self, request: &Value, revision: u64) -> Res<Value> {
        let pose = self.solve(request)?;
        let mut result = json!({"frame":pose,"bones":self.bones(&pose)});
        if request["info"] == true {
            result["rig"] = json!(self);
            result["rigRevision"] = json!(revision);
            result["parts"] = Part::schema();
        }
        Ok(result)
    }
}
