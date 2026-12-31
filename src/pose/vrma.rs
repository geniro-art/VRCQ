//! VRM Animation 1.0: a binary glTF file whose nodes are named as humanoid bones.
//! Other binary glTF files open too, if their bones have usual names.
//! https://github.com/vrm-c/vrm-specification/tree/master/specification/VRMC_vrm_animation-1.0
use super::clip::Clip;
use super::motion::*;
use super::names::Skeleton;
use super::*;

const EXTENSION: &str = "VRMC_vrm_animation";
const MAGIC: u32 = 0x4654_6C67;
const JSON: u32 = 0x4E4F_534A;
const BIN: u32 = 0x004E_4942;
const FLOAT: u32 = 5126;

#[derive(Default)]
struct Buffer {
    bytes: Vec<u8>,
    views: Vec<Value>,
    accessors: Vec<Value>,
}

impl Buffer {
    fn add<const N: usize>(&mut self, rows: &[[f32; N]]) -> usize {
        let start = self.bytes.len();
        for v in rows.iter().flatten() {
            self.bytes.extend(v.to_le_bytes());
        }
        self.views
            .push(json!({"buffer":0,"byteOffset":start,"byteLength":self.bytes.len() - start}));
        let mut accessor = json!({"bufferView":self.views.len() - 1,"componentType":FLOAT,
            "count":rows.len(),"type":match N { 1 => "SCALAR", 3 => "VEC3", _ => "VEC4" }});
        if N == 1 {
            accessor["min"] = json!(rows[0].as_slice());
            accessor["max"] = json!(rows[rows.len() - 1].as_slice());
        }
        self.accessors.push(accessor);
        self.accessors.len() - 1
    }
}

pub(super) fn write(clip: &Clip) -> Res<Vec<u8>> {
    let rig = Rig::default();
    let joints = skeleton();
    let poses = bake(clip, true);
    let turns: Vec<_> = poses
        .iter()
        .map(|(_, frame)| turns(&rig, frame, &joints))
        .collect();
    let mut buffer = Buffer::default();
    let times: Vec<_> = poses.iter().map(|(at, _)| [*at]).collect();
    let every = buffer.add(&times);
    let ends = buffer.add(&[times[0], times[times.len() - 1]]);
    let mut samplers = vec![];
    let mut channels = vec![];
    let mut animate = |node: usize, path: &str, output: usize, still: bool| {
        channels.push(json!({"sampler":samplers.len(),"target":{"node":node,"path":path}}));
        samplers.push(json!({"input":if still { ends } else { every },
            "interpolation":"LINEAR","output":output}));
    };
    let hips: Vec<_> = poses
        .iter()
        .map(|(_, frame)| flip(rig.0[&Hips] + frame[Offset] * 0.01).array())
        .collect();
    animate(0, "translation", buffer.add(&hips), false);
    for i in 0..joints.len() {
        let mut row: Vec<[f32; 4]> = vec![];
        for turn in &turns {
            let Q(x, y, z, w) = turn[i].normalized();
            // Neighbors in the same hemisphere suit players that blend plainly.
            let flip = row
                .last()
                .is_some_and(|[a, b, c, d]| a * x + b * y + c * z + d * w < 0.);
            row.push([x, y, z, w].map(|v| if flip { -v } else { v }));
        }
        let still = row.iter().all(|q| *q == row[0]);
        if still {
            row.truncate(2);
        }
        animate(i, "rotation", buffer.add(&row), still);
    }
    let nodes: Vec<_> = joints
        .iter()
        .enumerate()
        .map(|(i, joint)| {
            let from = joint.parent.map_or(V::ZERO, |p| joints[p].p);
            let mut node = json!({"name":joint.vrm,"translation":flip(joint.p - from)});
            let children: Vec<_> = (0..joints.len())
                .filter(|c| joints[*c].parent == Some(i))
                .collect();
            if !children.is_empty() {
                node["children"] = json!(children);
            }
            node
        })
        .collect();
    let bones: BTreeMap<_, _> = joints
        .iter()
        .enumerate()
        .map(|(i, joint)| (&joint.vrm, json!({"node":i})))
        .collect();
    let document = json!({
        "asset":{"version":"2.0","generator":"VRCQ"},
        "scene":0, "scenes":[{"nodes":[0]}], "nodes":nodes,
        "animations":[{"name":"animation","channels":channels,"samplers":samplers}],
        "buffers":[{"byteLength":buffer.bytes.len()}],
        "bufferViews":buffer.views, "accessors":buffer.accessors,
        "extensionsUsed":[EXTENSION],
        "extensions":{EXTENSION:{"specVersion":"1.0","humanoid":{"humanBones":bones}}}
    });
    let mut text = serde_json::to_vec(&document).map_err(|e| e.to_string())?;
    text.resize(text.len().next_multiple_of(4), b' ');
    let length = 28 + text.len() + buffer.bytes.len();
    let mut file = Vec::with_capacity(length);
    for n in [MAGIC, 2, length as u32, text.len() as u32, JSON] {
        file.extend(n.to_le_bytes());
    }
    file.extend(text);
    for n in [buffer.bytes.len() as u32, BIN] {
        file.extend(n.to_le_bytes());
    }
    file.extend(buffer.bytes);
    Ok(file)
}

/// The JSON part and the binary part.
fn chunks(file: &[u8]) -> Option<(Value, &[u8])> {
    let word = |at: usize| {
        let bytes = file.get(at..at + 4)?;
        Some(u32::from_le_bytes(bytes.try_into().ok()?))
    };
    if word(0)? != MAGIC || word(4)? != 2 {
        return None;
    }
    let (mut document, mut data, mut at) = (None, &[][..], 12);
    while let (Some(length), Some(kind)) = (word(at), word(at + 4)) {
        let chunk = file.get(at + 8..(at + 8).checked_add(length as usize)?)?;
        match kind {
            JSON if document.is_none() => document = serde_json::from_slice(chunk).ok(),
            BIN if data.is_empty() => data = chunk,
            _ => (),
        }
        at += 8 + chunk.len();
    }
    Some((document?, data))
}

fn index(v: &Value) -> Option<usize> {
    v.as_u64()?.try_into().ok()
}

/// Reads an accessor as rows of numbers.
fn rows<const N: usize>(document: &Value, data: &[u8], accessor: &Value) -> Option<Vec<[f32; N]>> {
    let accessor = document["accessors"].get(index(accessor)?)?;
    let wanted = match N {
        1 => "SCALAR",
        3 => "VEC3",
        _ => "VEC4",
    };
    if accessor["type"] != wanted || accessor.get("sparse").is_some() {
        return None;
    }
    let view = document["bufferViews"].get(index(&accessor["bufferView"])?)?;
    if view["buffer"] != 0 {
        return None;
    }
    let optional = |v: &Value| if v.is_null() { Some(0) } else { index(v) };
    let kind = accessor["componentType"].as_u64()?;
    let width = match kind {
        5120 | 5121 => 1,
        5122 | 5123 => 2,
        5126 => 4,
        _ => return None,
    };
    let start = optional(&view["byteOffset"])?;
    let view_end = start.checked_add(index(&view["byteLength"])?)?;
    let data = data.get(start..view_end)?;
    let first = optional(&accessor["byteOffset"])?;
    let step = match optional(&view["byteStride"])? {
        0 => width * N,
        n => n,
    };
    let count = index(&accessor["count"])?;
    // Rows can overlap only in a broken file, which must not grow in memory.
    if step < width * N || count > data.len() {
        return None;
    }
    (0..count)
        .map(|i| {
            let row = data.get(first.checked_add(i.checked_mul(step)?)?..)?;
            let mut values = [0.; N];
            for (value, b) in values.iter_mut().zip(row.chunks_exact(width)) {
                *value = match kind {
                    5120 => f32::from(b[0] as i8) / 127.,
                    5121 => f32::from(b[0]) / 255.,
                    5122 => f32::from(i16::from_le_bytes([b[0], b[1]])) / 32767.,
                    5123 => f32::from(u16::from_le_bytes([b[0], b[1]])) / 65535.,
                    _ => f32::from_le_bytes([b[0], b[1], b[2], b[3]]),
                };
            }
            (row.len() >= width * N && values.iter().all(|v| v.is_finite())).then_some(values)
        })
        .collect()
}

fn numbers<const N: usize>(v: &Value, default: [f32; N]) -> Option<[f32; N]> {
    if v.is_null() {
        return Some(default);
    }
    let list: Vec<_> = v
        .as_array()?
        .iter()
        .map(Value::as_f64)
        .collect::<Option<_>>()?;
    let list: [f64; N] = list.try_into().ok()?;
    let list = list.map(|n| n as f32);
    list.iter().all(|n| n.is_finite()).then_some(list)
}

struct Track<const N: usize> {
    times: Vec<f32>,
    values: Vec<[f32; N]>,
    mode: Mode,
}

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Linear,
    Step,
    /// Each key has a tangent on both sides of its value.
    Cubic,
}

impl<const N: usize> Track<N> {
    fn read(document: &Value, data: &[u8], sampler: &Value) -> Option<Self> {
        let times: Vec<_> = rows::<1>(document, data, &sampler["input"])?
            .into_iter()
            .map(|[at]| at)
            .collect();
        let values = rows(document, data, &sampler["output"])?;
        let mode = match sampler["interpolation"].as_str() {
            None | Some("LINEAR") => Mode::Linear,
            Some("STEP") => Mode::Step,
            Some("CUBICSPLINE") => Mode::Cubic,
            _ => return None,
        };
        let each = if mode == Mode::Cubic { 3 } else { 1 };
        let ordered = times.windows(2).all(|t| t[0] < t[1]);
        (!times.is_empty() && ordered && values.len() == times.len() * each).then_some(Self {
            times,
            values,
            mode,
        })
    }

    fn at(&self, time: f32, blend: impl Fn([f32; N], [f32; N], f32) -> [f32; N]) -> [f32; N] {
        let next = self.times.partition_point(|t| *t <= time);
        let value = |i: usize| match self.mode {
            Mode::Cubic => self.values[i * 3 + 1],
            _ => self.values[i],
        };
        if next == 0 || next == self.times.len() {
            return value(next.saturating_sub(1));
        }
        let length = self.times[next] - self.times[next - 1];
        let t = (time - self.times[next - 1]) / length;
        let (a, b) = (value(next - 1), value(next));
        match self.mode {
            Mode::Linear => blend(a, b, t),
            Mode::Step => a,
            Mode::Cubic => {
                let (out, into) = (self.values[next * 3 - 1], self.values[next * 3]);
                std::array::from_fn(|i| hermite(a[i], out[i] * length, b[i], into[i] * length, t))
            }
        }
    }
}

struct Node {
    parent: Option<usize>,
    p: V,
    q: Q,
    scale: f32,
    moves: Option<Track<3>>,
    turns: Option<Track<4>>,
}

fn quaternion([x, y, z, w]: [f32; 4]) -> Q {
    Q(x, y, z, w).normalized()
}

/// Where the nodes are in the scene at a time, or at rest.
fn place(nodes: &[Node], order: &[usize], time: Option<f32>) -> Vec<(V, Q, f32)> {
    let mut world = vec![(V::ZERO, Q::ID, 1.); nodes.len()];
    for &i in order {
        let node = &nodes[i];
        let mut p = node.p;
        let mut q = node.q;
        if let Some(time) = time {
            if let Some(track) = &node.moves {
                let [x, y, z] = track.at(time, |a, b, t| {
                    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
                });
                p = V(x, y, z);
            }
            if let Some(track) = &node.turns {
                q = quaternion(track.at(time, |a, b, t| {
                    let Q(x, y, z, w) = quaternion(a).slerp(quaternion(b), t);
                    [x, y, z, w]
                }));
            }
        }
        let (a, b, scale) = node.parent.map_or((V::ZERO, Q::ID, 1.), |p| world[p]);
        world[i] = (
            a + b * (p * scale),
            (b * q).normalized(),
            scale * node.scale,
        );
    }
    world
}

pub(super) fn read(file: &[u8]) -> Res<Clip> {
    let (document, data) = chunks(file).ok_or("Not a binary glTF file")?;
    clip(&document, data).ok_or("Unsupported or damaged glTF file")?
}

fn clip(document: &Value, data: &[u8]) -> Option<Res<Clip>> {
    let mut nodes = document["nodes"]
        .as_array()?
        .iter()
        .map(|node| {
            if node.get("matrix").is_some() {
                let m = numbers(&node["matrix"], [0.; 16])?;
                let [x, y, z, p] = [0, 4, 8, 12].map(|i| V(m[i], m[i + 1], m[i + 2]));
                if x.cross(y).dot(z) <= 0. {
                    return None;
                }
                return Some(Node {
                    parent: None,
                    p,
                    q: Q::from_axes(x.normalized(), y.normalized(), z.normalized()),
                    scale: x.length(),
                    moves: None,
                    turns: None,
                });
            }
            let [x, y, z] = numbers(&node["translation"], [0.; 3])?;
            Some(Node {
                parent: None,
                p: V(x, y, z),
                q: quaternion(numbers(&node["rotation"], [0., 0., 0., 1.])?),
                scale: numbers(&node["scale"], [1.; 3])?[0],
                moves: None,
                turns: None,
            })
        })
        .collect::<Option<Vec<_>>>()?;
    if nodes.len() > 2048 {
        return None;
    }
    for (i, node) in document["nodes"].as_array()?.iter().enumerate() {
        for child in node["children"].as_array().into_iter().flatten() {
            let child = nodes.get_mut(index(child)?)?;
            if child.parent.replace(i).is_some() {
                return None;
            }
        }
    }
    // Parents first. Nodes in a loop never get a turn.
    let mut order: Vec<_> = (0..nodes.len())
        .filter(|i| nodes[*i].parent.is_none())
        .collect();
    let mut done = 0;
    while let Some(&i) = order.get(done) {
        for child in document["nodes"][i]["children"]
            .as_array()
            .into_iter()
            .flatten()
        {
            order.push(index(child)?);
        }
        done += 1;
    }
    if order.len() != nodes.len() {
        return None;
    }
    // The first animation is the one to play.
    let animation = document["animations"].get(0)?;
    for channel in animation["channels"].as_array()? {
        let sampler = animation["samplers"].get(index(&channel["sampler"])?)?;
        let Some(node) = index(&channel["target"]["node"]) else {
            continue;
        };
        let node = nodes.get_mut(node)?;
        match channel["target"]["path"].as_str()? {
            "translation" => node.moves = Some(Track::read(document, data, sampler)?),
            "rotation" => node.turns = Some(Track::read(document, data, sampler)?),
            _ => (),
        }
    }
    let rest = place(&nodes, &order, None);
    // Expressions and the gaze have tracks too. Only the nodes set the times.
    let times = sample_times(nodes.iter().flat_map(|node| {
        let moves = node.moves.iter().flat_map(|t| &t.times);
        moves
            .chain(node.turns.iter().flat_map(|t| &t.times))
            .copied()
    }));
    let humanoid = &document["extensions"][EXTENSION]["humanoid"]["humanBones"];
    if !humanoid.is_object() {
        let bones = Skeleton {
            names: document["nodes"]
                .as_array()?
                .iter()
                .map(|node| match node.get("mesh") {
                    Some(_) => String::new(),
                    None => node["name"].as_str().unwrap_or_default().to_owned(),
                })
                .collect(),
            parents: nodes.iter().map(|node| node.parent).collect(),
            rest: rest.iter().map(|(p, q, _)| (*p, *q)).collect(),
            placed: true,
        };
        return Some(bones.clip(&times, &|i| {
            let world = place(&nodes, &order, Some(times[i] as f32 / 1000.));
            world.into_iter().map(|(p, q, _)| (p, q)).collect()
        }));
    }
    let node = |name: &str| {
        let i = index(&humanoid[name]["node"])?;
        (i < nodes.len()).then_some(i)
    };
    let mut slots = BTreeMap::new();
    for joint in skeleton() {
        // VRCQ bends the chest as one part, which ends at the upper chest.
        let i = if joint.vrm == "chest" {
            node("upperChest").or_else(|| node("chest"))
        } else {
            node(&joint.vrm)
        };
        if let Some(i) = i {
            slots.insert(joint.slot, i);
        }
    }
    let hips = *slots.get(&Slot::Body(Hips))?;
    let height = rest[hips].0.1;
    if height < 0.01 {
        return None;
    }
    let moments = times
        .into_iter()
        .map(|ms| {
            let world = place(&nodes, &order, Some(ms as f32 / 1000.));
            Moment {
                ms,
                turns: slots
                    .iter()
                    .map(|(slot, i)| (*slot, world[*i].1 * rest[*i].1.inverse()))
                    .collect(),
                hips: (world[hips].0 - rest[hips].0) * (HIPS / height),
                fingers: None,
            }
        })
        .collect();
    Some(assemble(moments))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build(document: &Value, data: &[u8]) -> Vec<u8> {
        let mut text = serde_json::to_vec(document).unwrap();
        text.resize(text.len().next_multiple_of(4), b' ');
        let total = (28 + text.len() + data.len()) as u32;
        let mut file = vec![];
        for n in [MAGIC, 2, total, text.len() as u32, JSON] {
            file.extend(n.to_le_bytes());
        }
        file.extend(text);
        file.extend((data.len() as u32).to_le_bytes());
        file.extend(BIN.to_le_bytes());
        file.extend(data);
        file
    }

    fn wave() -> Clip {
        Clip::named(std::path::Path::new(""), "b-wave").unwrap()
    }

    #[test]
    fn files_follow_the_specification() {
        let file = write(&wave()).unwrap();
        assert_eq!(file.len() % 4, 0);
        assert_eq!(file[8..12], (file.len() as u32).to_le_bytes());
        let (document, data) = chunks(&file).unwrap();
        assert_eq!(document["extensions"][EXTENSION]["specVersion"], "1.0");
        assert_eq!(document["buffers"][0]["byteLength"], data.len());
        let bones = &document["extensions"][EXTENSION]["humanoid"]["humanBones"];
        for name in [
            "hips",
            "spine",
            "head",
            "leftUpperLeg",
            "leftLowerLeg",
            "leftFoot",
            "leftUpperArm",
            "leftLowerArm",
            "leftHand",
            "rightHand",
            "leftThumbMetacarpal",
            "rightLittleDistal",
        ] {
            assert!(bones[name]["node"].is_u64(), "{name}");
        }
        // The wearer faces +Z in the file, so the left hand is at +X.
        let left = bones["leftUpperArm"]["node"].as_u64().unwrap() as usize;
        assert!(document["nodes"][left]["translation"][0].as_f64().unwrap() > 0.);
        // Only the hips move.
        for channel in document["animations"][0]["channels"].as_array().unwrap() {
            let path = channel["target"]["path"].as_str().unwrap();
            assert!(path == "rotation" || channel["target"]["node"] == 0);
        }
    }

    /// Another program may turn, scale and nest the bones of its T-pose.
    #[test]
    fn turned_rest_poses_and_sizes_give_the_same_motion() {
        let clip = wave();
        let (mut document, data) = {
            let file = write(&clip).unwrap();
            let (document, data) = chunks(&file).unwrap();
            (document, data.to_vec())
        };
        let mut data = data;
        // Turn each bone at rest, and undo it for its children.
        let joints = skeleton();
        let own = |i: usize| Q::axis(V(1., i as f32, 2.).normalized(), 17. * i as f32);
        for (i, joint) in joints.iter().enumerate() {
            let parent = joint.parent.map_or(Q::ID, own);
            let local = parent.inverse() * own(i);
            let node = &mut document["nodes"][i];
            let p: V = serde_json::from_value(node["translation"].clone()).unwrap();
            node["translation"] = json!(parent.inverse() * p);
            node["rotation"] = json!(local);
        }
        for channel in document["animations"][0]["channels"].as_array().unwrap() {
            if channel["target"]["path"] != "rotation" {
                continue;
            }
            let i = channel["target"]["node"].as_u64().unwrap() as usize;
            let sampler =
                &document["animations"][0]["samplers"][index(&channel["sampler"]).unwrap()];
            let accessor = &document["accessors"][index(&sampler["output"]).unwrap()];
            let view = &document["bufferViews"][index(&accessor["bufferView"]).unwrap()];
            let start = index(&view["byteOffset"]).unwrap();
            let end = start + index(&view["byteLength"]).unwrap();
            let parent = joints[i].parent.map_or(Q::ID, own);
            for row in data[start..end].chunks_exact_mut(16) {
                let v: Vec<_> = row
                    .chunks_exact(4)
                    .map(|b| f32::from_le_bytes(b.try_into().unwrap()))
                    .collect();
                let Q(x, y, z, w) = parent.inverse() * Q(v[0], v[1], v[2], v[3]) * own(i);
                for (b, v) in row.chunks_exact_mut(4).zip([x, y, z, w]) {
                    b.copy_from_slice(&v.to_le_bytes());
                }
            }
        }
        // An armature of half the size, under a node of its own.
        let root = document["nodes"].as_array().unwrap().len();
        document["nodes"]
            .as_array_mut()
            .unwrap()
            .push(json!({"name":"Root","scale":[0.5,0.5,0.5],"children":[0]}));
        document["scenes"][0]["nodes"] = json!([root]);
        let again = read(&build(&document, &data)).unwrap();
        for ms in (0..clip.duration()).step_by(100) {
            let (a, b) = (clip.at(ms), again.at(ms));
            for part in PARTS {
                assert!(
                    (a[part] - b[part]).length() < 0.6,
                    "{ms} {part:?} {a:?} {b:?}"
                );
            }
        }
    }

    #[test]
    fn plain_files_open_by_the_names_of_their_bones() {
        let clip = wave();
        let file = write(&clip).unwrap();
        let (mut document, data) = chunks(&file).unwrap();
        document["extensions"] = json!({});
        let again = read(&build(&document, data)).unwrap();
        for part in PARTS {
            let error = (clip.at(200)[part] - again.at(200)[part]).length();
            assert!(error < 0.6, "{part:?} {error}");
        }
    }

    #[test]
    fn damaged_files_are_refused() {
        let file = write(&wave()).unwrap();
        for end in [0, 3, 12, 19, 200, file.len() - 5] {
            assert!(read(&file[..end]).is_err(), "{end}");
        }
        let (good, data) = chunks(&file).unwrap();
        let edits: [fn(&mut Value); 7] = [
            |d| d["nodes"][4]["children"] = json!([0]),
            |d| d["nodes"][0]["children"] = json!([999]),
            |d| d["accessors"][0]["count"] = json!(u64::MAX),
            |d| d["bufferViews"][2]["byteOffset"] = json!(u64::MAX),
            |d| d["bufferViews"][0]["byteStride"] = json!(1),
            |d| d["animations"] = json!([]),
            |d| {
                d["extensions"] = json!({});
                d["nodes"][0]["name"] = json!("Something");
            },
        ];
        for (i, edit) in edits.into_iter().enumerate() {
            let mut document = good.clone();
            edit(&mut document);
            assert!(read(&build(&document, data)).is_err(), "{i}");
        }
        let mut data = data.to_vec();
        data[..4].copy_from_slice(&f32::NAN.to_le_bytes());
        assert!(read(&build(&good, &data)).is_err());
    }
}
