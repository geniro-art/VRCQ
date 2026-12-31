//! Files from motion capture and 3D programs have no standard names or rest
//! pose. Find the bones by the usual names and straighten the limbs.
use super::clip::Clip;
use super::motion::*;
use super::*;

/// From the hip joint to the ankle, for hips as high as `HIPS`.
const LEGS: f32 = 0.814;

/// The bones of a file, wherever it puts them before the animation.
pub(super) struct Skeleton {
    /// Empty for anything that is not a bone.
    pub names: Vec<String>,
    pub parents: Vec<Option<usize>>,
    pub rest: Vec<(V, Q)>,
    /// The rest pose stands where the motion takes place, not at the origin.
    pub placed: bool,
}

impl Skeleton {
    fn above(&self, mut i: usize, ancestor: usize) -> bool {
        while let Some(parent) = self.parents[i] {
            if parent == ancestor {
                return true;
            }
            i = parent;
        }
        false
    }

    /// Finds the bones by name. `LeftUpLeg`, `thigh.L`, `Bip01 L Thigh` and
    /// `J_Bip_L_UpperLeg` all mean the same.
    fn slots(&self) -> Option<BTreeMap<Slot, usize>> {
        let names: Vec<_> = self.names.iter().map(|name| words(name)).collect();
        let find_in = |inside: Option<usize>, side: Option<usize>, options: &[&str]| {
            options.iter().find_map(|option| {
                (0..names.len()).find(|i| {
                    names[*i] == (side, (*option).to_owned())
                        && inside.is_none_or(|hips| self.above(*i, hips))
                })
            })
        };
        let mut slots = BTreeMap::new();
        let hips = find_in(None, None, &["hips", "hip", "pelvis"])?;
        let find = |side, options: &[&str]| find_in(Some(hips), side, options);
        slots.insert(Slot::Body(Hips), hips);
        let head = find(None, &["head"]);
        let neck = find(None, &["neck", "neck1", "neck01"]);
        for (part, i) in [(Neck, neck), (Head, head)] {
            if let Some(i) = i {
                slots.insert(Slot::Body(part), i);
            }
        }
        // The spine has any number of bones. The first and the last matter.
        let mut trunk = vec![];
        let mut at = neck.or(head).and_then(|i| self.parents[i]);
        while let Some(i) = at.filter(|i| *i != hips) {
            trunk.push(i);
            at = self.parents[i];
        }
        if at.is_some() {
            if let Some(i) = trunk.last() {
                slots.insert(Slot::Body(Spine), *i);
            }
            if trunk.len() > 1 {
                slots.insert(Slot::Body(Chest), trunk[0]);
            }
        }
        for (n, side) in SIDES.into_iter().enumerate() {
            let [clavicle, arm, elbow, hand, ..] = side.arm;
            let [leg, knee, foot] = side.leg;
            // Older skeletons call the collar bone a collar, and the arm by its joints.
            let joints = find(Some(n), &["elbow"]).is_some();
            let (first, second): (&[&str], &[&str]) = if joints {
                (&["collar", "clavicle"], &["shoulder", "arm", "upperarm"])
            } else {
                (
                    &["shoulder", "collar", "clavicle"],
                    &["upperarm", "uparm", "arm", "shldr"],
                )
            };
            for (part, options) in [
                (clavicle, first),
                (arm, second),
                (elbow, &["forearm", "lowerarm", "lowarm", "elbow"][..]),
                (hand, &["hand", "wrist"]),
                (leg, &["upperleg", "upleg", "thigh", "hip"]),
                (knee, &["lowerleg", "lowleg", "leg", "shin", "calf", "knee"]),
                (foot, &["foot", "ankle"]),
                (side.toes, &["toes", "toe", "toebase", "toe0", "ball"]),
            ] {
                if let Some(i) = find(Some(n), options) {
                    slots.insert(Slot::Body(part), i);
                }
            }
            for part in [arm, elbow, hand, leg, knee, foot] {
                slots.get(&Slot::Body(part))?;
            }
            let wrist = slots[&Slot::Body(hand)];
            let digits = [
                &["thumb"][..],
                &["index"],
                &["middle", "mid"],
                &["ring"],
                &["pinky", "little"],
            ];
            for (i, digit) in digits.into_iter().enumerate() {
                (0..self.names.len())
                    .filter(|b| {
                        let name = &names[*b].1;
                        digit.iter().any(|d| name.contains(d))
                            // The bones inside the palm hardly move.
                            && (i == 0 || !name.contains("inhand") && !name.contains("metacarpal"))
                            && self.above(*b, wrist)
                    })
                    .take(3)
                    .enumerate()
                    .for_each(|(j, b)| {
                        slots.insert(Slot::Finger(n, i, j), b);
                    });
            }
        }
        Some(slots)
    }
    /// The axes of the wearer's left, up and front, which differ between programs.
    fn axes(&self, slots: &BTreeMap<Slot, usize>) -> Option<[V; 3]> {
        let at = |part| slots.get(&Slot::Body(part)).map(|i| self.rest[*i].0);
        let up = axis(at(Head).or(at(Neck)).or(at(Chest))? - at(Hips)?)?;
        let left = axis((at(LeftLeg)? - at(RightLeg)?).reject(up))?;
        Some([left, up, left.cross(up)])
    }

    /// How close the rest pose is to a T-pose, to choose between several.
    pub fn likeness(&self) -> Option<f32> {
        let slots = self.slots()?;
        let [left, up, _] = self.axes(&slots)?;
        let at = |part| self.rest[slots[&Slot::Body(part)]].0;
        let mut sum = 0.;
        for side in SIDES {
            let [_, arm, elbow, hand, ..] = side.arm;
            let [leg, knee, foot] = side.leg;
            for (from, to, wanted) in [
                (arm, elbow, left * -side.sign),
                (elbow, hand, left * -side.sign),
                (leg, knee, up * -1.),
                (knee, foot, up * -1.),
            ] {
                sum += (at(to) - at(from)).normalized().dot(wanted);
            }
        }
        Some(sum)
    }

    /// Reads the animation. `at` gives the place of every bone at one of the times.
    pub fn clip(&self, times: &[u32], at: &dyn Fn(usize) -> Vec<(V, Q)>) -> Res<Clip> {
        let slots = self
            .slots()
            .ok_or("The bones in this file have unknown names")?;
        self.moments(&slots, times, at)
            .ok_or("The bones in this file have an unknown arrangement")
            .map_err(String::from)
            .and_then(assemble)
    }

    fn moments(
        &self,
        slots: &BTreeMap<Slot, usize>,
        times: &[u32],
        place: &dyn Fn(usize) -> Vec<(V, Q)>,
    ) -> Option<Vec<Moment>> {
        let rest = &self.rest;
        let root = slots[&Slot::Body(Hips)];
        let at = |part| slots.get(&Slot::Body(part)).map(|i| rest[*i].0);
        let [left, up, front] = self.axes(slots)?;
        let standard = |v: V| V(v.dot(left), v.dot(up), v.dot(front));
        let floor = (0..rest.len())
            .filter(|i| self.above(*i, root))
            .map(|i| rest[i].0.dot(up))
            .fold(f32::MAX, f32::min);
        let mut height = rest[root].0.dot(up) - floor;
        // The soles are lower than the last bones of the feet. Some files have
        // no T-pose on the floor and start in the middle of the motion. The
        // legs then tell the size, and the hips are where they are.
        let (mut legs, mut standing) = (0., self.placed && floor.abs() < height * 0.12);
        if standing {
            height += floor;
        }
        for [leg, knee, foot] in SIDES.map(|side| side.leg) {
            for (from, to) in [(leg, knee), (knee, foot)] {
                let along = at(to)? - at(from)?;
                legs += along.length() / 2.;
                standing &= along.normalized().dot(up) < -0.9;
            }
        }
        if self.placed && !standing {
            height = legs * HIPS / LEGS;
        }
        if height <= 1e-3 {
            return None;
        }
        let scale = HIPS / height;
        // Turn the limbs of any rest pose to where the T-pose has them.
        let mut straight = BTreeMap::new();
        for (n, side) in SIDES.into_iter().enumerate() {
            let [_, arm, elbow, hand, ..] = side.arm;
            let [leg, knee, foot] = side.leg;
            let out = V::X * -side.sign;
            for (from, to, wanted) in [
                (arm, elbow, out),
                (elbow, hand, out),
                (leg, knee, V::Y * -1.),
                (knee, foot, V::Y * -1.),
            ] {
                let along = standard(at(to)? - at(from)?);
                if along.length() * scale < 0.01 {
                    return None;
                }
                straight.insert(Slot::Body(from), Q::between(wanted, along));
            }
            let forearm = straight[&Slot::Body(elbow)];
            straight.insert(Slot::Body(hand), forearm);
            for (i, j) in (0..5).flat_map(|i| (0..3).map(move |j| (i, j))) {
                straight.insert(Slot::Finger(n, i, j), forearm);
            }
        }
        let moments = times.iter().enumerate().map(|(i, ms)| {
            let world = place(i);
            let turns = slots
                .iter()
                .map(|(slot, b)| {
                    let q = world[*b].1 * rest[*b].1.inverse();
                    let V(x, y, z) = standard(q.vector());
                    let own = straight.get(slot).copied().unwrap_or(Q::ID);
                    (*slot, Q(x, y, z, q.3) * own)
                })
                .collect();
            let hips = if standing {
                standard(world[root].0 - rest[root].0) * scale
            } else {
                standard(world[root].0) * scale - V(0., HIPS, 0.)
            };
            Moment {
                ms: *ms,
                turns,
                hips,
                fingers: None,
            }
        });
        Some(moments.collect())
    }
}

/// The side and the rest of a bone's name, without the prefix of its program.
fn words(name: &str) -> (Option<usize>, String) {
    let name = name.rsplit(':').next().unwrap_or(name);
    let mut words: Vec<String> = vec![];
    let mut before = ' ';
    for c in name.chars() {
        if !c.is_alphanumeric() {
            words.push(String::new());
        } else {
            if words.is_empty() || c.is_uppercase() && before.is_lowercase() {
                words.push(String::new());
            }
            if let Some(word) = words.last_mut() {
                word.extend(c.to_lowercase());
            }
        }
        before = c;
    }
    let mut side = None;
    words.retain(|word| {
        match word.as_str() {
            "left" | "l" => side = Some(0),
            "right" | "r" => side = Some(1),
            "j" | "c" | "bip" | "bip01" | "bip001" | "def" => (),
            _ => return !word.starts_with("mixamorig"),
        }
        false
    });
    let mut name = words.concat();
    if side.is_none() {
        for (n, prefix) in ["left", "right"].into_iter().enumerate() {
            if let Some(rest) = name.strip_prefix(prefix) {
                (side, name) = (Some(n), rest.to_owned());
                break;
            }
        }
    }
    (side, name)
}

/// The nearest axis to a direction.
fn axis(v: V) -> Option<V> {
    let [x, y, z] = v.array().map(f32::abs);
    let (axis, along) = if x >= y && x >= z {
        (V::X, v.0)
    } else if y >= z {
        (V::Y, v.1)
    } else {
        (V::Z, v.2)
    };
    (along != 0.).then(|| axis * along.signum())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn usual_bone_names_are_understood() {
        for (name, side, rest) in [
            ("mixamorig:LeftUpLeg", Some(0), "upleg"),
            ("Bip01 R UpperArm", Some(1), "upperarm"),
            ("J_Bip_L_LowerLeg", Some(0), "lowerleg"),
            ("thigh.R", Some(1), "thigh"),
            ("upper_arm.L", Some(0), "upperarm"),
            ("lCollar", Some(0), "collar"),
            ("LeftHandIndex1", Some(0), "handindex1"),
            ("Hips", None, "hips"),
            ("leftfoot", Some(0), "foot"),
            ("mixamorig1:RightHand", Some(1), "hand"),
            ("upperarm_l", Some(0), "upperarm"),
            ("neck_01", None, "neck01"),
        ] {
            assert_eq!(words(name), (side, rest.to_owned()), "{name}");
        }
    }
}
