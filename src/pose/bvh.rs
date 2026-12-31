//! BVH, the plain text format of motion capture.
use super::clip::Clip;
use super::motion::*;
use super::names::Skeleton;
use super::*;
use std::fmt::Write;

/// Frames in a second.
const RATE: f32 = 30.;

pub(super) fn write(clip: &Clip) -> String {
    let rig = Rig::default();
    let joints = skeleton();
    let mut text = String::from("HIERARCHY\n");
    let mut order = vec![];
    branch(&mut text, &joints, 0, 0, &mut order);
    let mut poses = bake(clip, false);
    if clip.times().count() < 2 {
        // A still pose has a frame at each end, whatever its length.
        poses.truncate(2);
    }
    let step = if poses.len() == 2 {
        poses[1].0
    } else {
        1. / RATE
    };
    let _ = write!(
        text,
        "MOTION\nFrames: {}\nFrame Time: {step:.7}\n",
        poses.len()
    );
    for (_, frame) in &poses {
        let V(x, y, z) = flip(rig.0[&Hips] * 100. + frame[Offset]);
        let _ = write!(text, "{x:.4} {y:.4} {z:.4}");
        let turns = turns(&rig, frame, &joints);
        for &i in &order {
            let [z, x, y] = turns[i].split([V::Z, V::X, V::Y]);
            let _ = write!(text, " {z:.4} {x:.4} {y:.4}");
        }
        text.push('\n');
    }
    text
}

fn branch(text: &mut String, joints: &[Joint], i: usize, depth: usize, order: &mut Vec<usize>) {
    order.push(i);
    let joint = &joints[i];
    let pad = "\t".repeat(depth);
    let (kind, p, channels) = match joint.parent {
        Some(p) => ("JOINT", joint.p - joints[p].p, "3"),
        None => ("ROOT", V::ZERO, "6 Xposition Yposition Zposition"),
    };
    let offset = |p: V| {
        let V(x, y, z) = flip(p) * 100.;
        format!("OFFSET {x:.4} {y:.4} {z:.4}")
    };
    let _ = write!(
        text,
        "{pad}{kind} {}\n{pad}{{\n{pad}\t{}\n{pad}\tCHANNELS {channels} Zrotation Xrotation Yrotation\n",
        joint.bvh,
        offset(p)
    );
    let mut last = true;
    for (child, _) in joints
        .iter()
        .enumerate()
        .filter(|(_, j)| j.parent == Some(i))
    {
        branch(text, joints, child, depth + 1, order);
        last = false;
    }
    if last {
        let end = match joint.slot {
            Slot::Body(Head) => V(0., 0.175, 0.),
            // The tip of the shoe, on the floor.
            Slot::Body(_) => V(0., -joint.p.1, 0.07),
            _ => joint.p - joints[joint.parent.unwrap_or(i)].p,
        };
        let _ = write!(
            text,
            "{pad}\tEnd Site\n{pad}\t{{\n{pad}\t\t{}\n{pad}\t}}\n",
            offset(end)
        );
    }
    let _ = writeln!(text, "{pad}}}");
}

#[derive(Clone, Copy)]
enum Channel {
    Move(usize),
    Turn(V),
}

struct Bone {
    name: String,
    parent: Option<usize>,
    offset: V,
    channels: Vec<Channel>,
}

struct File {
    /// Tips of the last bones have an empty name.
    bones: Vec<Bone>,
    step: f32,
    /// One row of channel values for each frame.
    frames: Vec<Vec<f32>>,
}

fn number(word: &str) -> Option<f32> {
    word.parse().ok().filter(|v: &f32| v.is_finite())
}

fn parse(text: &str) -> Option<File> {
    let mut bones: Vec<Bone> = vec![];
    let mut open: Vec<usize> = vec![];
    let mut lines = text.lines().map(str::trim).filter(|l| !l.is_empty());
    for line in lines.by_ref() {
        // Some programs keep the brace on the line of the name.
        let line = line.trim_end_matches('{').trim_end();
        let (word, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
        match word.to_ascii_uppercase().as_str() {
            "HIERARCHY" | "" => (),
            "ROOT" | "JOINT" | "END" => {
                let name = if word.eq_ignore_ascii_case("end") {
                    ""
                } else {
                    rest.trim()
                };
                bones.push(Bone {
                    name: name.into(),
                    parent: open.last().copied(),
                    offset: V::ZERO,
                    channels: vec![],
                });
                open.push(bones.len() - 1);
                if bones.len() > 2048 {
                    return None;
                }
            }
            "OFFSET" => {
                let v: Vec<_> = rest.split_whitespace().map(number).collect::<Option<_>>()?;
                let [x, y, z] = v.try_into().ok()?;
                bones.last_mut()?.offset = V(x, y, z);
            }
            "CHANNELS" => {
                bones.last_mut()?.channels = rest
                    .split_whitespace()
                    .skip(1)
                    .map(|name| {
                        Some(match name.to_ascii_lowercase().as_str() {
                            "xposition" => Channel::Move(0),
                            "yposition" => Channel::Move(1),
                            "zposition" => Channel::Move(2),
                            "xrotation" => Channel::Turn(V::X),
                            "yrotation" => Channel::Turn(V::Y),
                            "zrotation" => Channel::Turn(V::Z),
                            _ => return None,
                        })
                    })
                    .collect::<Option<_>>()?;
            }
            "}" => {
                open.pop()?;
            }
            "MOTION" => break,
            _ => return None,
        }
    }
    let mut value = |label: &str| {
        let line = lines.next()?.to_ascii_lowercase();
        number(line.strip_prefix(label)?.trim())
    };
    value("frames:")?;
    let step = value("frame time:").filter(|v| *v > 0.)?;
    let width: usize = bones.iter().map(|b| b.channels.len()).sum();
    // Frames beyond the longest clip are not needed.
    let most = (LONGEST as f32 / 1000. / step) as usize + 1;
    let frames = lines
        .take(most)
        .map(|line| {
            let row: Vec<_> = line.split_whitespace().map(number).collect::<Option<_>>()?;
            (row.len() == width).then_some(row)
        })
        .collect::<Option<Vec<_>>>()?;
    (width > 0 && !frames.is_empty()).then_some(File {
        bones,
        step,
        frames,
    })
}

impl File {
    fn place(&self, row: Option<&[f32]>) -> Vec<(V, Q)> {
        let mut world: Vec<(V, Q)> = vec![];
        let mut values = row.into_iter().flatten().copied();
        for bone in &self.bones {
            let mut p = bone.offset.array();
            let mut q = Q::ID;
            if row.is_some() {
                for channel in &bone.channels {
                    let v = values.next().unwrap_or(0.);
                    match channel {
                        Channel::Move(axis) => p[*axis] = v,
                        Channel::Turn(axis) => q = q * Q::axis(*axis, v),
                    }
                }
            }
            let (a, b) = bone.parent.map_or((V::ZERO, Q::ID), |i| world[i]);
            world.push((a + b * V(p[0], p[1], p[2]), (b * q).normalized()));
        }
        world
    }
}

pub(super) fn read(bytes: &[u8]) -> Res<Clip> {
    let text = String::from_utf8_lossy(bytes);
    let file =
        parse(text.trim_start_matches('\u{feff}')).ok_or("Unsupported or damaged BVH file")?;
    let bones = Skeleton {
        names: file.bones.iter().map(|b| b.name.clone()).collect(),
        parents: file.bones.iter().map(|b| b.parent).collect(),
        rest: file.place(None),
        placed: false,
    };
    // Skip frames of fast recordings, but not the last one.
    let skip = ((1. / RATE / file.step) + 0.01).floor().max(1.) as usize;
    let last = file.frames.len() - 1;
    let (mut times, mut frames) = (vec![], vec![]);
    for i in (0..last).step_by(skip).chain([last]) {
        let ms = (i as f32 * file.step * 1000.).round().min(LONGEST as f32) as u32;
        if times.last().is_none_or(|at| *at < ms) {
            times.push(ms);
            frames.push(&file.frames[i]);
        }
    }
    bones.clip(&times, &|i| file.place(Some(frames[i])))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Z is up, the arms hang in an A-pose, and the size is in metres.
    #[test]
    fn another_rest_pose_and_other_axes_still_read() {
        let limb = |side: &str, x: f32| {
            format!(
                "JOINT clavicle.{side} {{\nOFFSET {} 0 0.3\nCHANNELS 3 Xrotation Yrotation Zrotation\n\
                 JOINT upper_arm.{side}\n{{\nOFFSET {} 0 0\nCHANNELS 3 Xrotation Yrotation Zrotation\n\
                 JOINT forearm.{side}\n{{\nOFFSET {} 0 -0.2\nCHANNELS 3 Xrotation Yrotation Zrotation\n\
                 JOINT hand.{side}\n{{\nOFFSET {} 0 -0.2\nCHANNELS 3 Xrotation Yrotation Zrotation\n\
                 End Site\n{{\nOFFSET 0 0 -0.1\n}}\n}}\n}}\n}}\n}}\n",
                x * 0.05,
                x * 0.12,
                x * 0.2,
                x * 0.2
            )
        };
        let leg = |side: &str, x: f32| {
            format!(
                "JOINT thigh.{side}\n{{\nOFFSET {} 0 0\nCHANNELS 3 Xrotation Yrotation Zrotation\n\
                 JOINT shin.{side}\n{{\nOFFSET 0 0 -0.45\nCHANNELS 3 Xrotation Yrotation Zrotation\n\
                 JOINT foot.{side}\n{{\nOFFSET 0 0 -0.45\nCHANNELS 3 Xrotation Yrotation Zrotation\n\
                 End Site\n{{\nOFFSET 0 -0.1 -0.1\n}}\n}}\n}}\n}}\n",
                x * 0.1
            )
        };
        // Blender: the wearer's left is +X and the front is -Y.
        let text = format!(
            "HIERARCHY\nROOT hips\n{{\nOFFSET 0 0 1\n\
             CHANNELS 6 Xposition Yposition Zposition Xrotation Yrotation Zrotation\n\
             JOINT spine\n{{\nOFFSET 0 0 0.1\nCHANNELS 3 Xrotation Yrotation Zrotation\n\
             JOINT chest\n{{\nOFFSET 0 0 0.2\nCHANNELS 3 Xrotation Yrotation Zrotation\n\
             JOINT neck\n{{\nOFFSET 0 0 0.3\nCHANNELS 3 Xrotation Yrotation Zrotation\n\
             JOINT head\n{{\nOFFSET 0 0 0.1\nCHANNELS 3 Xrotation Yrotation Zrotation\n\
             End Site\n{{\nOFFSET 0 0 0.2\n}}\n}}\n}}\n{}{}}}\n}}\n{}{}}}\n\
             MOTION\nFrames: 1\nFrame Time: 0.01\n",
            limb("L", 1.),
            limb("R", -1.),
            leg("L", 1.),
            leg("R", -1.)
        );
        let count = text.matches("CHANNELS 3").count() * 3;
        // The hips turn 30 degrees to the left, seen from above.
        let row = format!("0 0 1 0 0 30{}\n", " 0".repeat(count));
        let clip = read((text + &row).as_bytes()).unwrap();
        let frame = clip.at(0);
        let near = |a: V, b: V| (a - b).length() < 0.1;
        assert!(near(frame[Hips], V(0., -30., 0.)), "{:?}", frame[Hips]);
        assert!(near(frame[Offset], V::ZERO), "{:?}", frame[Offset]);
        // Both arms hang 45 degrees below the T-pose.
        for arm in [LeftArm, RightArm] {
            assert!((frame[arm].0 + 45.).abs() < 0.1, "{:?}", frame[arm]);
        }
        assert!(near(frame[LeftLeg], V::ZERO), "{:?}", frame[LeftLeg]);
        // There are no fingers in the file.
        assert_eq!(frame[LeftFingers], Frame::default()[LeftFingers]);
    }

    #[test]
    fn damaged_files_are_refused() {
        let clip = Clip::named(std::path::Path::new(""), "b-nod").unwrap();
        let text = write(&clip);
        assert!(read(text.as_bytes()).is_ok());
        for (from, to) in [
            ("HIERARCHY", "}"),
            ("CHANNELS 3 Z", "CHANNELS 3 Q"),
            ("OFFSET", "OFFSET nan"),
            ("Frame Time: 0", "Frame Time: -1"),
            ("LeftForeArm", "Something"),
            ("Frames:", "Frame:"),
        ] {
            assert!(
                read(text.replacen(from, to, 1).as_bytes()).is_err(),
                "{from}"
            );
        }
        assert!(read(&text.as_bytes()[..text.len() - 40]).is_err());
        assert!(read(b"").is_err());
    }
}
