//! Built-in animations. Each lists only the joints it moves, over the relaxed
//! pose, and ends where it begins so it can loop.
use super::*;

type Patch = Vec<(Part, V)>;

fn both(joint: usize, value: V) -> Patch {
    SIDES.map(|side| (side.arm[joint], value)).to_vec()
}

const ARM: usize = 1;
const ELBOW: usize = 2;
const HAND: usize = 3;
const FINGERS: usize = 4;
const GRIP: usize = 5;

/// Bends the knees with flat feet, and leans the legs as the hips move sideways.
fn legs(bend: f32, sway: f32) -> Patch {
    let lean = (sway / 81.4).asin().to_degrees();
    let drop = 81.4 * (1. - (bend - 3.).to_radians().cos());
    let mut patch = vec![(Offset, V(sway, -drop, 0.))];
    for side in SIDES {
        let [leg, knee, foot] = side.leg;
        patch.extend([
            (leg, V(bend, 4. - side.sign * lean, 6.)),
            (knee, V(bend * 2., 0., 0.)),
            (foot, V(-bend, 0., -4. + side.sign * lean)),
        ]);
    }
    patch
}

fn wave(bend: f32, tilt: f32) -> Patch {
    vec![
        (RightArm, V(-22., 22., -83.)),
        (RightElbow, V(bend, 27., 0.)),
        (RightHand, V(-2., tilt, 0.)),
        (RightFingers, V::ZERO),
        (RightGrip, V(0., 0., 62.)),
        (Head, V(0., -7., -9.)),
    ]
}

fn clap(open: bool) -> Patch {
    let (arm, elbow, hand) = if open {
        (V(-94.8, 16.4, 0.5), 91.6, -20.)
    } else {
        (V(-100., 23.9, 25.8), 78.4, -27.)
    };
    [
        both(ARM, arm),
        both(ELBOW, V(elbow, 0., 0.)),
        both(HAND, V(hand, 0., 0.)),
        both(FINGERS, V::ZERO),
        both(GRIP, V(0., 0., 10.)),
        vec![(Head, V(6., 0., 0.))],
    ]
    .concat()
}

fn cheer(up: f32, bend: f32) -> Patch {
    [
        both(ARM, V(up, 10., -30.)),
        both(ELBOW, V(95. - up, 0., 0.)),
        both(FINGERS, V(70., 100., 100.)),
        both(GRIP, V(100., 100., 0.)),
        vec![(Head, V(-10., 0., 0.))],
        legs(bend, 0.),
    ]
    .concat()
}

fn dance(to: f32, bend: f32) -> Patch {
    let mut patch = [
        legs(bend, to * 6.),
        both(FINGERS, V(50., 85., 90.)),
        both(GRIP, V(95., 95., 0.)),
    ]
    .concat();
    patch.extend([
        (Hips, V(0., to * 8., 0.)),
        (Spine, V(0., 0., to * 5.)),
        (Chest, V(4., to * -14., to * 4.)),
        (Head, V(0., to * 8., to * -7.)),
    ]);
    for side in SIDES {
        let raised = to * side.sign > 0.;
        let (arm, elbow) = if raised { (-28., 105.) } else { (-58., 80.) };
        patch.extend([
            (side.arm[ARM], V(arm, 34., -30.)),
            (side.arm[ELBOW], V(elbow, 0., 0.)),
        ]);
    }
    patch
}

fn bow(n: f32) -> Patch {
    let mut patch = [
        both(ARM, V(-78., -7. + n * 14., -22.)),
        both(ELBOW, V(12., 0., 0.)),
    ]
    .concat();
    patch.extend([
        (Hips, V(n * 28., 0., 0.)),
        (Spine, V(n * 14., 0., 0.)),
        (Chest, V(n * 10., 0., 0.)),
        (Neck, V(n * 8., 0., 0.)),
        (Offset, V(0., -n * 1.1, -n * 12.7)),
    ]);
    for side in SIDES {
        let [leg, knee, foot] = side.leg;
        patch.extend([
            (leg, V(3. + n * 38., 4., 6.)),
            (knee, V(6., 0., 0.)),
            (foot, V(-3. + n * 10., 0., -4.)),
        ]);
    }
    patch
}

fn head(pitch: f32, yaw: f32, neck: V) -> Patch {
    vec![(Head, V(pitch, yaw, 0.)), (Neck, neck)]
}

fn steps(id: &str) -> Option<Vec<(u32, Patch)>> {
    let rest = Patch::new;
    Some(match id {
        "idle" => {
            let breath = [
                vec![(Chest, V(-3., 0., 0.)), (Head, V(2., 3., 0.))],
                both(0, V(3., 0., 0.)),
                both(ARM, V(-74., -7., -22.)),
            ]
            .concat();
            vec![(0, rest()), (1700, breath), (3400, rest())]
        }
        "wave" => vec![
            (0, wave(92., -14.)),
            (380, wave(130., 14.)),
            (760, wave(92., -14.)),
        ],
        "nod" => vec![
            (0, rest()),
            (300, head(20., 0., V(7., 0., 0.))),
            (600, head(-3., 0., V::ZERO)),
            (900, head(16., 0., V(5., 0., 0.))),
            (1200, rest()),
            (1900, rest()),
        ],
        "refuse" => vec![
            (0, rest()),
            (260, head(4., 28., V(0., 9., 0.))),
            (640, head(4., -28., V(0., -9., 0.))),
            (1020, head(4., 24., V(0., 7., 0.))),
            (1320, rest()),
            (1900, rest()),
        ],
        "bow" => [(0, 0.), (700, 1.), (1400, 1.), (2200, 0.), (3000, 0.)]
            .map(|(at, n)| (at, bow(n)))
            .into(),
        "clap" => vec![(0, clap(true)), (170, clap(false)), (400, clap(true))],
        "cheer" => vec![
            (0, cheer(50., 20.)),
            (260, cheer(78., 3.)),
            (620, cheer(50., 20.)),
        ],
        "dance" => [
            (0, -1., 8.),
            (240, 0., 20.),
            (480, 1., 8.),
            (720, 0., 20.),
            (960, -1., 8.),
        ]
        .map(|(at, to, bend)| (at, dance(to, bend)))
        .into(),
        _ => return None,
    })
}

/// The standard VRChat emote closest to an entry. An avatar without a body
/// receiver can still play it. Keep in sync with `EMOTES` in ui/pose-clips.ts.
pub(crate) fn emote(id: &str) -> Option<u8> {
    Some(match id {
        "wave" => 1,
        "clap" => 2,
        "point" => 3,
        "cheer" => 4,
        "dance" => 5,
        _ => return None,
    })
}

/// The frames of a built-in entry. A pose held still has no keys.
pub(super) fn find(id: &str) -> Option<(Frame, Vec<(u32, Frame)>)> {
    let held = match id {
        "t" | "sit" => Some(id),
        "point" => Some("reach"),
        _ => None,
    };
    if let Some(preset) = held {
        return Some((Frame::preset(preset).ok()?, vec![]));
    }
    let frames: Vec<_> = steps(id)?
        .into_iter()
        .map(|(at, patch)| {
            let mut frame = Frame::default();
            for (part, value) in patch {
                frame.set(part, value);
            }
            (at, frame)
        })
        .collect();
    let mut keys = Vec::new();
    for (i, (at, frame)) in frames.iter().enumerate() {
        keys.push((*at, frame.clone()));
        // Playback is linear between keys, so ease each move with keys in between.
        if let Some((end, next)) = frames.get(i + 1).filter(|(_, next)| next != frame) {
            for x in [0.25f32, 0.5, 0.75] {
                let at = at + ((end - at) as f32 * x).round() as u32;
                keys.push((at, frame.interpolate(next, x * x * (3. - 2. * x))));
            }
        }
    }
    Some((frames[0].1.clone(), keys))
}
