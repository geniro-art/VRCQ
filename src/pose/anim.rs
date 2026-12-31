//! Animation clips of Unity for a Humanoid avatar. They hold muscles instead of
//! bones, so the reader rebuilds the rotations that `output` makes them from.
use super::clip::Clip;
use super::motion::*;
use super::*;
use std::fmt::Write;

/// The names in Unity's order of muscles. The missing ones move the eyes and the jaw.
const TRUNK: [&str; 15] = [
    "Spine Front-Back",
    "Spine Left-Right",
    "Spine Twist Left-Right",
    "Chest Front-Back",
    "Chest Left-Right",
    "Chest Twist Left-Right",
    "UpperChest Front-Back",
    "UpperChest Left-Right",
    "UpperChest Twist Left-Right",
    "Neck Nod Down-Up",
    "Neck Tilt Left-Right",
    "Neck Turn Left-Right",
    "Head Nod Down-Up",
    "Head Tilt Left-Right",
    "Head Turn Left-Right",
];
const LEG: [&str; 8] = [
    "Upper Leg Front-Back",
    "Upper Leg In-Out",
    "Upper Leg Twist In-Out",
    "Lower Leg Stretch",
    "Lower Leg Twist In-Out",
    "Foot Up-Down",
    "Foot Twist In-Out",
    "Toes Up-Down",
];
const ARM: [&str; 9] = [
    "Shoulder Down-Up",
    "Shoulder Front-Back",
    "Arm Down-Up",
    "Arm Front-Back",
    "Arm Twist In-Out",
    "Forearm Stretch",
    "Forearm Twist In-Out",
    "Hand Down-Up",
    "Hand In-Out",
];
const FINGERS: [&str; 5] = ["Thumb", "Index", "Middle", "Ring", "Little"];
const JOINTS: [&str; 4] = ["1 Stretched", "Spread", "2 Stretched", "3 Stretched"];
const ROOT: [&str; 7] = [
    "RootT.x", "RootT.y", "RootT.z", "RootQ.x", "RootQ.y", "RootQ.z", "RootQ.w",
];
/// The muscles, then where the body is and how it is turned.
const COUNT: usize = 95 + ROOT.len();

/// The name of a slot. Clips use other names for the fingers than Unity's menus.
fn name(i: usize) -> String {
    let side = |second: bool| if second { "Right" } else { "Left" };
    match i {
        0..15 => TRUNK[i].into(),
        15..21 => String::new(),
        21..37 => format!("{} {}", side(i >= 29), LEG[(i - 21) % 8]),
        37..55 => format!("{} {}", side(i >= 46), ARM[(i - 37) % 9]),
        55..95 => {
            let k = (i - 55) % 20;
            format!("{}Hand.{}.{}", side(i >= 75), FINGERS[k / 4], JOINTS[k % 4])
        }
        _ => ROOT[i - 95].into(),
    }
}

/// The values of every slot for a pose, as Unity counts them.
fn muscles(rig: &Rig, frame: &Frame) -> [f32; COUNT] {
    let m = rig.channels(frame, V::ZERO);
    let turn = Q(m[98] - m[99], m[100] - m[101], m[102] - m[103], m[104]).normalized();
    std::array::from_fn(|i| match i {
        0..55 => m[i] * 2.,
        96 => m[96] + 1.,
        98.. => [turn.0, turn.1, turn.2, turn.3][i - 98],
        _ => m[i],
    })
}

pub(super) fn write(clip: &Clip) -> String {
    let rig = Rig::default();
    let mut rows: Vec<(f32, [f32; COUNT])> = vec![];
    for (at, frame) in bake(clip, true) {
        let mut row = muscles(&rig, &frame);
        // Unity blends the four numbers of a turn one by one.
        if let Some((_, old)) = rows.last()
            && (98..COUNT).map(|i| old[i] * row[i]).sum::<f32>() < 0.
        {
            row[98..].iter_mut().for_each(|v| *v = -*v);
        }
        rows.push((at, row));
    }
    let end = rows[rows.len() - 1].0;
    let mut text = String::from(
        "%YAML 1.1\n%TAG !u! tag:unity3d.com,2011:\n--- !u!74 &7400000\nAnimationClip:\n\
         \x20 m_ObjectHideFlags: 0\n  m_CorrespondingSourceObject: {fileID: 0}\n\
         \x20 m_PrefabInstance: {fileID: 0}\n  m_PrefabAsset: {fileID: 0}\n  m_Name: VRCQ\n\
         \x20 serializedVersion: 7\n  m_Legacy: 0\n  m_Compressed: 0\n  m_UseHighQualityCurve: 1\n\
         \x20 m_RotationCurves: []\n  m_CompressedRotationCurves: []\n  m_EulerCurves: []\n\
         \x20 m_PositionCurves: []\n  m_ScaleCurves: []\n  m_FloatCurves:\n",
    );
    for i in (0..COUNT).filter(|i| !(15..21).contains(i)) {
        let values: Vec<_> = rows.iter().map(|(at, row)| (*at, row[i])).collect();
        curve(&mut text, &name(i), &values);
    }
    let _ = write!(
        text,
        "  m_PPtrCurves: []\n  m_SampleRate: 60\n  m_WrapMode: 0\n\
         \x20 m_Bounds:\n    m_Center: {{x: 0, y: 0, z: 0}}\n    m_Extent: {{x: 0, y: 0, z: 0}}\n\
         \x20 m_ClipBindingConstant:\n    genericBindings: []\n    pptrCurveMapping: []\n\
         \x20 m_AnimationClipSettings:\n    serializedVersion: 2\n\
         \x20   m_AdditiveReferencePoseClip: {{fileID: 0}}\n    m_AdditiveReferencePoseTime: 0\n\
         \x20   m_StartTime: 0\n    m_StopTime: {end}\n    m_OrientationOffsetY: 0\n    m_Level: 0\n\
         \x20   m_CycleOffset: 0\n    m_HasAdditiveReferencePose: 0\n    m_LoopTime: 1\n\
         \x20   m_LoopBlend: 0\n    m_LoopBlendOrientation: 1\n    m_LoopBlendPositionY: 1\n\
         \x20   m_LoopBlendPositionXZ: 1\n    m_KeepOriginalOrientation: 1\n\
         \x20   m_KeepOriginalPositionY: 1\n    m_KeepOriginalPositionXZ: 1\n\
         \x20   m_HeightFromFeet: 0\n    m_Mirror: 0\n  m_EditorCurves: []\n\
         \x20 m_EulerEditorCurves: []\n  m_HasGenericRootTransform: 0\n\
         \x20 m_HasMotionFloatCurves: 0\n  m_Events: []\n"
    );
    text
}

fn curve(text: &mut String, name: &str, values: &[(f32, f32)]) {
    let mut keys = vec![];
    straight(values, 0, values.len() - 1, &mut keys);
    keys.push(values.len() - 1);
    let slope = |a: usize, b: usize| (values[b].1 - values[a].1) / (values[b].0 - values[a].0);
    text.push_str(
        "  - serializedVersion: 2\n    curve:\n      serializedVersion: 2\n      m_Curve:\n",
    );
    for (n, &i) in keys.iter().enumerate() {
        let into = if n > 0 { slope(keys[n - 1], i) } else { 0. };
        let out = keys.get(n + 1).map_or(0., |next| slope(i, *next));
        let (at, value) = values[i];
        let _ = write!(
            text,
            "      - serializedVersion: 3\n        time: {at}\n        value: {value}\n\
             \x20       inSlope: {into}\n        outSlope: {out}\n        tangentMode: 69\n\
             \x20       weightedMode: 0\n        inWeight: 0.33333334\n        outWeight: 0.33333334\n"
        );
    }
    let _ = write!(
        text,
        "      m_PreInfinity: 2\n      m_PostInfinity: 2\n      m_RotationOrder: 4\n\
         \x20   attribute: {name}\n    path: \n    classID: 95\n    script: {{fileID: 0}}\n    flags: 0\n"
    );
}

/// Leaves out the points on a straight line. The last one is up to the caller.
fn straight(values: &[(f32, f32)], a: usize, b: usize, keys: &mut Vec<usize>) {
    let ((from, x), (to, y)) = (values[a], values[b]);
    let error = |i: usize| (x + (y - x) * (values[i].0 - from) / (to - from) - values[i].1).abs();
    match (a + 1..b).max_by(|i, j| error(*i).total_cmp(&error(*j))) {
        Some(i) if error(i) > 0.0005 => {
            straight(values, a, i, keys);
            straight(values, i, b, keys);
        }
        _ => keys.push(a),
    }
}

#[derive(Default)]
struct Key {
    at: f32,
    value: f32,
    into: f32,
    out: f32,
}

fn sample(keys: &[Key], time: f32) -> f32 {
    let next = keys.partition_point(|k| k.at <= time);
    if next == 0 || next == keys.len() {
        return keys[next.saturating_sub(1)].value;
    }
    let (a, b) = (&keys[next - 1], &keys[next]);
    // An endless slope marks a step.
    if !a.out.is_finite() || !b.into.is_finite() {
        return a.value;
    }
    if a.value == b.value && a.out == 0. && b.into == 0. {
        return a.value;
    }
    let length = b.at - a.at;
    hermite(
        a.value,
        a.out * length,
        b.value,
        b.into * length,
        (time - a.at) / length,
    )
}

/// Reads the curves with a name that is known. Unity writes one field on each line.
fn parse(text: &str) -> Option<BTreeMap<usize, Vec<Key>>> {
    let names: BTreeMap<_, _> = (0..COUNT).map(|i| (name(i), i)).collect();
    let mut curves = BTreeMap::new();
    let mut keys: Vec<Key> = vec![];
    let mut inside = false;
    for line in text.lines() {
        // The next field of the clip has the same indent as this one.
        if line.starts_with("  m_") {
            // Clips repeat their curves for the editor.
            inside = line.starts_with("  m_FloatCurves:")
                || curves.is_empty() && line.starts_with("  m_EditorCurves:");
            keys.clear();
        }
        if !inside {
            continue;
        }
        let line = line.trim_start().trim_start_matches("- ");
        let Some((field, value)) = line.split_once(':') else {
            continue;
        };
        let value = value.trim();
        let number = || -> Option<f32> {
            match value {
                "Infinity" | ".inf" => Some(f32::INFINITY),
                "-Infinity" | "-.inf" => Some(f32::NEG_INFINITY),
                _ => value.parse().ok(),
            }
        };
        match field {
            "time" => {
                let at = number().filter(|v| v.is_finite())?;
                if keys.last().is_some_and(|k| k.at >= at) {
                    return None;
                }
                keys.push(Key {
                    at,
                    ..Key::default()
                });
            }
            "value" => {
                if let Some(key) = keys.last_mut() {
                    key.value = number().filter(|v| v.is_finite())?;
                }
            }
            "inSlope" => {
                if let Some(key) = keys.last_mut() {
                    key.into = number()?;
                }
            }
            "outSlope" => {
                if let Some(key) = keys.last_mut() {
                    key.out = number()?;
                }
            }
            "attribute" => {
                let keys = std::mem::take(&mut keys);
                if let Some(i) = names.get(value.trim_matches(['\'', '"']))
                    && !value.is_empty()
                    && !keys.is_empty()
                {
                    curves.entry(*i).or_insert(keys);
                }
            }
            _ => (),
        }
    }
    Some(curves)
}

pub(super) fn read(bytes: &[u8]) -> Res<Clip> {
    let text = String::from_utf8_lossy(bytes);
    if !text.contains("AnimationClip:") {
        return Err("Expected a Unity animation saved as text".into());
    }
    let curves = parse(&text).ok_or("Unsupported or damaged animation file")?;
    if curves.is_empty() {
        return Err("This animation has no Humanoid muscles".into());
    }
    let own: Vec<_> = curves.values().flatten().map(|k| k.at).collect();
    let start = own.iter().copied().fold(f32::MAX, f32::min);
    let rig = Rig::default();
    let fingers = curves.keys().any(|i| (55..95).contains(i));
    let moments = sample_times(own.iter().map(|t| t - start))
        .into_iter()
        .map(|ms| {
            let time = start + ms as f32 / 1000.;
            // A curve that is missing leaves its muscle in the middle.
            let m: [f32; COUNT] = std::array::from_fn(|i| match curves.get(&i) {
                Some(keys) => sample(keys, time),
                None => f32::from(i == 96 || i == 101),
            });
            moment(&rig, ms, &m, fingers)
        })
        .collect();
    assemble(moments)
}

/// Rebuilds the bones from the muscles, and the hips from the whole body.
fn moment(rig: &Rig, ms: u32, m: &[f32; COUNT], fingers: bool) -> Moment {
    let mut turns = output::unwind(rig, m[..55].try_into().unwrap_or(&[0.; 55]));
    let mut bones: Bones = BTreeMap::from([(
        Hips,
        Bone {
            p: rig.0[&Hips],
            q: Q::ID,
        },
    )]);
    let chain = |bones: &mut Bones, list: &[Part]| {
        for pair in list.windows(2) {
            let parent = bones[&pair[0]];
            let q = turns[&pair[1]];
            let p = parent.p + parent.q * (rig.0[&pair[1]] - rig.0[&pair[0]]);
            bones.insert(pair[1], Bone { p, q });
        }
    };
    chain(&mut bones, &[Hips, Spine, Chest, Neck, Head]);
    for side in SIDES {
        let [a, b, c, d, ..] = side.arm;
        chain(&mut bones, &[Chest, a, b, c, d]);
        let [a, b, c] = side.leg;
        chain(&mut bones, &[Hips, a, b, c]);
    }
    let body = Q(m[98], m[99], m[100], m[101]).normalized();
    let hips = body * rig.root_rotation(&bones).inverse();
    let middle = rig.0[&Hips];
    for bone in bones.values_mut() {
        bone.p = middle + hips * (bone.p - middle);
    }
    for q in turns.values_mut() {
        *q = hips * *q;
    }
    turns.insert(Hips, hips);
    let moved = (V(m[95], m[96] - 1., m[97]) - rig.root_motion(&bones)) * rig.human_scale();
    let hand = |n: usize| {
        std::array::from_fn(|i| std::array::from_fn(|j| m[55 + n * 20 + i * 4 + j].clamp(-1., 1.)))
    };
    Moment {
        ms,
        turns: turns
            .into_iter()
            .map(|(part, q)| (Slot::Body(part), flip_turn(q)))
            .collect(),
        hips: flip(moved),
        fingers: fingers.then(|| [hand(0), hand(1)]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn muscles_come_back_from_a_file() {
        let rig = Rig::default();
        for id in ["t", "sit", "wave", "bow", "clap", "cheer", "dance", "point"] {
            let clip = Clip::named(std::path::Path::new(""), &format!("b-{id}")).unwrap();
            let again = read(write(&clip).as_bytes()).unwrap();
            for ms in (0..=clip.duration()).step_by(70) {
                let (a, b) = (muscles(&rig, &clip.at(ms)), muscles(&rig, &again.at(ms)));
                for i in 0..COUNT {
                    // A turn and its negative are the same.
                    let error = (a[i] - b[i])
                        .abs()
                        .min((a[i] + b[i]).abs() + f32::from(i < 98));
                    assert!(error < 0.03, "{id} {ms} {} {} {}", name(i), a[i], b[i]);
                }
            }
        }
    }

    #[test]
    fn steps_smooth_curves_and_missing_muscles_are_read() {
        let key = |time: f32, value: f32, slope: &str| {
            format!(
                "      - serializedVersion: 3\n        time: {time}\n        value: {value}\n        \
                 inSlope: {slope}\n        outSlope: {slope}\n"
            )
        };
        let file = |slope: &str| {
            format!(
                "AnimationClip:\n  m_FloatCurves:\n  - curve:\n      m_Curve:\n{}{}    attribute: \
                 Head Turn Left-Right\n  m_PPtrCurves: []\n  m_EditorCurves:\n  - curve:\n{}    \
                 attribute: Head Nod Down-Up\n",
                key(0., 0., slope),
                key(1., 1., slope),
                key(0., 1., "0")
            )
        };
        let turn = |slope: &str, ms| read(file(slope).as_bytes()).unwrap().at(ms)[Head].1.abs();
        assert!((turn("1", 250) - 10.).abs() < 0.2);
        assert!((turn("0", 250) - 40. * 0.15625).abs() < 0.2);
        assert!(turn("Infinity", 900) < 0.1);
        let clip = read(file("0").as_bytes()).unwrap();
        // The copy for the editor is left out, and there are no fingers.
        assert!(clip.at(0)[Head].0.abs() < 0.1);
        assert_eq!(clip.at(0)[LeftFingers], Frame::default()[LeftFingers]);
        assert!(read(b"AnimationClip:\n  m_FloatCurves: []\n").is_err());
        assert!(read(file("nothing").as_bytes()).is_err());
        assert!(read(b"\x00\x01").is_err());
    }
}
