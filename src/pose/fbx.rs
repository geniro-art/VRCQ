//! Binary FBX, which most 3D programs and Mixamo use. The format has no public
//! specification. Blender's exporter documents its layout.
use super::clip::Clip;
use super::motion::*;
use super::names::Skeleton;
use super::*;
use std::collections::HashMap;
use std::io::Read;

const MAGIC: &[u8] = b"Kaydara FBX Binary  \0\x1a\0";
const VERSION: u32 = 7400;
/// Units of time in a second.
const SECOND: f64 = 46_186_158_000.;
// The end of a file belongs to its creation time, so everyone writes this one.
const TIME: &str = "1970-01-01 10:00:00:000";
const FILE_ID: [u8; 16] = [
    0x28, 0xb3, 0x2a, 0xeb, 0xb6, 0x24, 0xcc, 0xc2, 0xbf, 0xc8, 0xb0, 0x2a, 0xa9, 0x2b, 0xfc, 0xf1,
];
const FOOT_ID: [u8; 16] = [
    0xfa, 0xbc, 0xab, 0x09, 0xd0, 0xc8, 0xd4, 0x66, 0xb1, 0x76, 0xfb, 0x83, 0x1c, 0xf7, 0x26, 0x7e,
];
const FOOT_END: [u8; 16] = [
    0xf8, 0x5a, 0x8c, 0x6a, 0xde, 0xf5, 0xd9, 0x7e, 0xec, 0xe9, 0x0c, 0xe3, 0x75, 0x8f, 0x29, 0x0b,
];

#[derive(Clone)]
enum Out {
    Int(i32),
    Long(i64),
    Double(f64),
    Text(String),
    Bytes(Vec<u8>),
    Longs(Vec<i64>),
    Floats(Vec<f32>),
    Ints(Vec<i32>),
}

struct Element {
    name: &'static str,
    values: Vec<Out>,
    children: Vec<Element>,
}

fn element(name: &'static str, values: Vec<Out>, children: Vec<Element>) -> Element {
    Element {
        name,
        values,
        children,
    }
}

fn int(name: &'static str, v: i32) -> Element {
    element(name, vec![Out::Int(v)], vec![])
}

fn text(v: &str) -> Out {
    Out::Text(v.into())
}

fn property(name: &str, kind: &str, label: &str, flags: &str, values: Vec<Out>) -> Element {
    let mut all = [name, kind, label, flags].map(text).to_vec();
    all.extend(values);
    element("P", all, vec![])
}

fn properties(list: Vec<Element>) -> Element {
    element("Properties70", vec![], list)
}

fn array(out: &mut Vec<u8>, kind: u8, count: usize, bytes: impl Iterator<Item = u8>) {
    let bytes: Vec<u8> = bytes.collect();
    out.push(kind);
    for n in [count, 0, bytes.len()] {
        out.extend((n as u32).to_le_bytes());
    }
    out.extend(bytes);
}

impl Element {
    fn write(&self, out: &mut Vec<u8>) {
        let start = out.len();
        out.extend([0; 12]);
        out.push(self.name.len() as u8);
        out.extend(self.name.as_bytes());
        let values = out.len();
        for value in &self.values {
            match value {
                Out::Int(v) => {
                    out.push(b'I');
                    out.extend(v.to_le_bytes());
                }
                Out::Long(v) => {
                    out.push(b'L');
                    out.extend(v.to_le_bytes());
                }
                Out::Double(v) => {
                    out.push(b'D');
                    out.extend(v.to_le_bytes());
                }
                Out::Text(v) => {
                    out.push(b'S');
                    out.extend((v.len() as u32).to_le_bytes());
                    out.extend(v.as_bytes());
                }
                Out::Bytes(v) => {
                    out.push(b'R');
                    out.extend((v.len() as u32).to_le_bytes());
                    out.extend(v);
                }
                Out::Longs(v) => array(out, b'l', v.len(), v.iter().flat_map(|v| v.to_le_bytes())),
                Out::Floats(v) => array(out, b'f', v.len(), v.iter().flat_map(|v| v.to_le_bytes())),
                Out::Ints(v) => array(out, b'i', v.len(), v.iter().flat_map(|v| v.to_le_bytes())),
            }
        }
        let length = out.len() - values;
        for child in &self.children {
            child.write(out);
        }
        // These two need an end mark even without children.
        let marked = matches!(self.name, "AnimationStack" | "AnimationLayer");
        if !self.children.is_empty() || self.values.is_empty() || marked {
            out.extend([0; 13]);
        }
        let end = out.len();
        for (i, n) in [end, self.values.len(), length].into_iter().enumerate() {
            out[start + i * 4..start + i * 4 + 4].copy_from_slice(&(n as u32).to_le_bytes());
        }
    }
}

const ARMATURE: i64 = 1000;
const STACK: i64 = 10;
const LAYER: i64 = 11;

/// Three curves for one property of a bone, and what they connect to.
fn animate(
    objects: &mut Vec<Element>,
    links: &mut Vec<Element>,
    (id, bone, name): (i64, i64, &str),
    times: &[i64],
    rows: &[V],
) {
    let first = rows[0].array();
    let letter = if name == "Lcl Rotation" { "R" } else { "T" };
    let axes = ["d|X", "d|Y", "d|Z"];
    objects.push(element(
        "AnimationCurveNode",
        vec![
            Out::Long(id),
            text(&format!("{letter}\0\x01AnimCurveNode")),
            text(""),
        ],
        vec![properties(
            (0..3)
                .map(|i| {
                    let value = Out::Double(first[i].into());
                    property(axes[i], "Number", "", "A", vec![value])
                })
                .collect(),
        )],
    ));
    links.push(link("OO", id, LAYER, None));
    links.push(link("OP", id, bone, Some(name)));
    for i in 0..3 {
        let curve = id + 1 + i as i64;
        let values: Vec<_> = rows.iter().map(|v| v.array()[i]).collect();
        objects.push(element(
            "AnimationCurve",
            vec![Out::Long(curve), text("\0\x01AnimCurve"), text("")],
            vec![
                element("Default", vec![Out::Double(first[i].into())], vec![]),
                int("KeyVer", 4008),
                element("KeyTime", vec![Out::Longs(times.to_vec())], vec![]),
                element("KeyValueFloat", vec![Out::Floats(values)], vec![]),
                // Straight lines between the keys.
                element("KeyAttrFlags", vec![Out::Ints(vec![4])], vec![]),
                element("KeyAttrDataFloat", vec![Out::Floats(vec![0.; 4])], vec![]),
                element(
                    "KeyAttrRefCount",
                    vec![Out::Ints(vec![times.len() as i32])],
                    vec![],
                ),
            ],
        ));
        links.push(link("OP", curve, id, Some(axes[i])));
    }
}

fn link(kind: &str, from: i64, to: i64, name: Option<&str>) -> Element {
    let mut values = vec![text(kind), Out::Long(from), Out::Long(to)];
    values.extend(name.map(text));
    element("C", values, vec![])
}

pub(super) fn write(clip: &Clip) -> Vec<u8> {
    let rig = Rig::default();
    let joints = skeleton();
    let poses = bake(clip, true);
    let turns: Vec<_> = poses
        .iter()
        .map(|(_, frame)| turns(&rig, frame, &joints))
        .collect();
    let times: Vec<_> = poses
        .iter()
        .map(|(at, _)| (f64::from(*at) * SECOND).round() as i64)
        .collect();
    let end = times[times.len() - 1];

    let vector = |name, v: V| {
        let values = v.array().map(|n| Out::Double(n.into())).to_vec();
        property(name, name, "", "A", values)
    };
    let model = |id, name: &str, kind: &str, p| {
        let id = vec![
            Out::Long(id),
            text(&format!("{name}\0\x01Model")),
            text(kind),
        ];
        let children = vec![
            int("Version", 232),
            properties(vec![
                property("InheritType", "enum", "", "", vec![Out::Int(1)]),
                vector("Lcl Translation", p),
            ]),
        ];
        element("Model", id, children)
    };
    let attribute = |id, name: &str, kind: &str, flags: &str| {
        let id = vec![
            Out::Long(id),
            text(&format!("{name}\0\x01NodeAttribute")),
            text(kind),
        ];
        element(
            "NodeAttribute",
            id,
            vec![element("TypeFlags", vec![text(flags)], vec![])],
        )
    };
    let mut objects = vec![
        attribute(ARMATURE + 1, "Armature", "Null", "Null"),
        model(ARMATURE, "Armature", "Null", V::ZERO),
    ];
    let mut links = vec![
        link("OO", ARMATURE, 0, None),
        link("OO", ARMATURE + 1, ARMATURE, None),
    ];
    let bone = |i: usize| 2000 + 2 * i as i64;
    for (i, joint) in joints.iter().enumerate() {
        let from = joint.parent.map_or(V::ZERO, |p| joints[p].p);
        objects.push(attribute(bone(i) + 1, &joint.bvh, "LimbNode", "Skeleton"));
        objects.push(model(
            bone(i),
            &joint.bvh,
            "LimbNode",
            flip(joint.p - from) * 100.,
        ));
        links.push(link(
            "OO",
            bone(i),
            joint.parent.map_or(ARMATURE, bone),
            None,
        ));
        links.push(link("OO", bone(i) + 1, bone(i), None));
    }
    let time = |name, v| property(name, "KTime", "Time", "", vec![Out::Long(v)]);
    objects.push(element(
        "AnimationStack",
        vec![Out::Long(STACK), text("Animation\0\x01AnimStack"), text("")],
        vec![properties(vec![
            time("LocalStart", 0),
            time("LocalStop", end),
            time("ReferenceStart", 0),
            time("ReferenceStop", end),
        ])],
    ));
    objects.push(element(
        "AnimationLayer",
        vec![Out::Long(LAYER), text("Animation\0\x01AnimLayer"), text("")],
        vec![],
    ));
    links.push(link("OO", LAYER, STACK, None));
    let hips: Vec<_> = poses
        .iter()
        .map(|(_, frame)| flip(rig.0[&Hips] * 100. + frame[Offset]))
        .collect();
    let target = (9000, bone(0), "Lcl Translation");
    animate(&mut objects, &mut links, target, &times, &hips);
    for i in 0..joints.len() {
        let mut before = V::ZERO;
        let rows: Vec<_> = turns
            .iter()
            .map(|turn| {
                before = euler(turn[i], before);
                before
            })
            .collect();
        let target = (10000 + 10 * i as i64, bone(i), "Lcl Rotation");
        animate(&mut objects, &mut links, target, &times, &rows);
    }

    let count = |name: &'static str| {
        let count = objects.iter().filter(|o| o.name == name).count() as i32;
        element("ObjectType", vec![text(name)], vec![int("Count", count)])
    };
    let mut kinds = vec![
        int("Version", 100),
        int("Count", objects.len() as i32 + 1),
        element(
            "ObjectType",
            vec![text("GlobalSettings")],
            vec![int("Count", 1)],
        ),
    ];
    kinds.extend(
        [
            "NodeAttribute",
            "Model",
            "AnimationStack",
            "AnimationLayer",
            "AnimationCurveNode",
            "AnimationCurve",
        ]
        .map(count),
    );
    let whole = |name, v| property(name, "int", "Integer", "", vec![Out::Int(v)]);
    let number = |name, v| property(name, "double", "Number", "", vec![Out::Double(v)]);
    let file = [
        element(
            "FBXHeaderExtension",
            vec![],
            vec![
                int("FBXHeaderVersion", 1003),
                int("FBXVersion", VERSION as i32),
                int("EncryptionType", 0),
                element("Creator", vec![text("VRCQ")], vec![]),
            ],
        ),
        element("FileId", vec![Out::Bytes(FILE_ID.to_vec())], vec![]),
        element("CreationTime", vec![text(TIME)], vec![]),
        element("Creator", vec![text("VRCQ")], vec![]),
        element(
            "GlobalSettings",
            vec![],
            vec![
                int("Version", 1000),
                properties(vec![
                    whole("UpAxis", 1),
                    whole("UpAxisSign", 1),
                    whole("FrontAxis", 2),
                    whole("FrontAxisSign", 1),
                    whole("CoordAxis", 0),
                    whole("CoordAxisSign", 1),
                    number("UnitScaleFactor", 1.),
                    number("OriginalUnitScaleFactor", 1.),
                    // Thirty frames in a second.
                    property("TimeMode", "enum", "", "", vec![Out::Int(6)]),
                    time("TimeSpanStart", 0),
                    time("TimeSpanStop", end),
                ]),
            ],
        ),
        element(
            "Documents",
            vec![],
            vec![
                int("Count", 1),
                element(
                    "Document",
                    vec![Out::Long(1), text("Scene"), text("Scene")],
                    vec![element("RootNode", vec![Out::Long(0)], vec![])],
                ),
            ],
        ),
        element("References", vec![], vec![]),
        element("Definitions", vec![], kinds),
        element("Objects", vec![], objects),
        element("Connections", vec![], links),
    ];
    let mut out = MAGIC.to_vec();
    out.extend(VERSION.to_le_bytes());
    for element in &file {
        element.write(&mut out);
    }
    out.extend([0; 13]);
    out.extend(FOOT_ID);
    out.extend([0; 4]);
    out.resize((out.len() / 16 + 1) * 16, 0);
    out.extend(VERSION.to_le_bytes());
    out.extend([0; 120]);
    out.extend(FOOT_END);
    out
}

/// Angles about X, Y and Z, applied in that order. They stay close to the
/// ones before, because other programs blend each of them alone.
fn euler(q: Q, before: V) -> V {
    let [z, y, x] = q.split([V::Z, V::Y, V::X]);
    let near = |v: f32, old: f32| v - ((v - old) / 360.).round() * 360.;
    let options = [V(x, y, z), V(x + 180., 180. - y, z + 180.)].map(|v| {
        V(
            near(v.0, before.0),
            near(v.1, before.1),
            near(v.2, before.2),
        )
    });
    let far = |v: V| (v - before).length();
    if far(options[1]) < far(options[0]) {
        options[1]
    } else {
        options[0]
    }
}

/// One element of a file. Values stay packed until they are needed.
struct Node<'a> {
    name: &'a [u8],
    values: Vec<Raw<'a>>,
    children: Vec<Node<'a>>,
}

enum Raw<'a> {
    Int(i64),
    Real(f64),
    Text(&'a [u8]),
    Array {
        kind: u8,
        count: usize,
        packed: bool,
        bytes: &'a [u8],
    },
}

struct Reader<'a> {
    file: &'a [u8],
    at: usize,
    /// Files from 2016 on have longer headers.
    wide: bool,
}

impl<'a> Reader<'a> {
    fn take(&mut self, length: usize) -> Option<&'a [u8]> {
        let end = self.at.checked_add(length)?;
        let bytes = self.file.get(self.at..end)?;
        self.at = end;
        Some(bytes)
    }

    fn fixed<const N: usize>(&mut self) -> Option<[u8; N]> {
        self.take(N)?.try_into().ok()
    }

    fn word(&mut self) -> Option<usize> {
        Some(u32::from_le_bytes(self.fixed()?) as usize)
    }

    fn size(&mut self) -> Option<usize> {
        if self.wide {
            u64::from_le_bytes(self.fixed()?).try_into().ok()
        } else {
            self.word()
        }
    }

    /// The next element, or nothing at an end mark.
    fn node(&mut self, depth: usize) -> Option<Option<Node<'a>>> {
        let [end, count, length] = [self.size()?, self.size()?, self.size()?];
        let name = self.fixed::<1>()?[0];
        let name = self.take(name.into())?;
        if end == 0 {
            return Some(None);
        }
        let children = self.at.checked_add(length)?;
        if depth > 32 || children > end || end > self.file.len() {
            return None;
        }
        let mut values = vec![];
        for _ in 0..count {
            values.push(self.value()?);
        }
        self.at = children;
        let mut node = Node {
            name,
            values,
            children: vec![],
        };
        while self.at < end {
            match self.node(depth + 1)? {
                Some(child) => node.children.push(child),
                None => break,
            }
        }
        self.at = end;
        Some(Some(node))
    }

    fn value(&mut self) -> Option<Raw<'a>> {
        let kind = self.fixed::<1>()?[0];
        Some(match kind {
            b'C' | b'B' => Raw::Int(self.fixed::<1>()?[0].into()),
            b'Y' => Raw::Int(i16::from_le_bytes(self.fixed()?).into()),
            b'I' => Raw::Int(i32::from_le_bytes(self.fixed()?).into()),
            b'L' => Raw::Int(i64::from_le_bytes(self.fixed()?)),
            b'F' => Raw::Real(f32::from_le_bytes(self.fixed()?).into()),
            b'D' => Raw::Real(f64::from_le_bytes(self.fixed()?)),
            b'S' | b'R' => {
                let length = self.word()?;
                Raw::Text(self.take(length)?)
            }
            b'f' | b'd' | b'l' | b'i' | b'b' | b'c' => {
                let [count, packed, length] = [self.word()?, self.word()?, self.word()?];
                Raw::Array {
                    kind,
                    count,
                    packed: packed != 0,
                    bytes: self.take(length)?,
                }
            }
            _ => return None,
        })
    }
}

impl Raw<'_> {
    fn real(&self) -> Option<f64> {
        match self {
            Raw::Int(v) => Some(*v as f64),
            Raw::Real(v) => v.is_finite().then_some(*v),
            _ => None,
        }
    }

    fn list(&self) -> Option<Vec<f64>> {
        let Raw::Array {
            kind,
            count,
            packed,
            bytes,
        } = self
        else {
            return None;
        };
        let width = match kind {
            b'd' | b'l' => 8,
            b'f' | b'i' => 4,
            _ => return None,
        };
        // Compressed data can claim any size. An hour of keys fits in this.
        if *count > 1 << 20 {
            return None;
        }
        let mut data = vec![];
        if *packed {
            let limit = (count * width) as u64;
            let source = flate2::read::ZlibDecoder::new(*bytes);
            source.take(limit).read_to_end(&mut data).ok()?;
        } else {
            data.extend_from_slice(bytes);
        }
        if data.len() < count * width {
            return None;
        }
        data.chunks_exact(width)
            .take(*count)
            .map(|b| {
                let value = match (kind, b) {
                    (b'd', b) => f64::from_le_bytes(b.try_into().ok()?),
                    (b'l', b) => i64::from_le_bytes(b.try_into().ok()?) as f64,
                    (b'f', b) => f32::from_le_bytes(b.try_into().ok()?).into(),
                    (_, b) => i32::from_le_bytes(b.try_into().ok()?).into(),
                };
                value.is_finite().then_some(value)
            })
            .collect()
    }
}

impl<'a> Node<'a> {
    fn child(&self, name: &str) -> Option<&Node<'a>> {
        self.children.iter().find(|c| c.name == name.as_bytes())
    }

    fn all<'b>(&'b self, name: &'b str) -> impl Iterator<Item = &'b Node<'a>> {
        self.children
            .iter()
            .filter(move |c| c.name == name.as_bytes())
    }

    fn id(&self, i: usize) -> Option<i64> {
        match self.values.get(i)? {
            Raw::Int(v) => Some(*v),
            _ => None,
        }
    }

    fn text(&self, i: usize) -> &'a [u8] {
        match self.values.get(i) {
            Some(Raw::Text(v)) => v,
            _ => &[],
        }
    }

    fn list(&self, name: &str) -> Option<Vec<f64>> {
        self.child(name)?.values.first()?.list()
    }

    /// The numbers of a named property.
    fn property<const N: usize>(&self, name: &str) -> Option<[f64; N]> {
        let row = self
            .child("Properties70")?
            .all("P")
            .find(|p| p.text(0) == name.as_bytes())?;
        let list: Vec<_> = row
            .values
            .get(4..4 + N)?
            .iter()
            .map(Raw::real)
            .collect::<Option<_>>()?;
        list.try_into().ok()
    }

    fn vector(&self, name: &str, default: V) -> V {
        self.property(name).map_or(default, |[x, y, z]: [f64; 3]| {
            V(x as f32, y as f32, z as f32)
        })
    }
}

/// One number over time.
struct Curve {
    times: Vec<f64>,
    values: Vec<f32>,
    /// How each key goes on to the next.
    flags: Vec<i32>,
    /// The slopes of each key: after it, and before the next one.
    slopes: Vec<[f32; 2]>,
}

impl Curve {
    fn read(node: &Node) -> Option<Self> {
        let times: Vec<_> = node.list("KeyTime")?.iter().map(|t| t / SECOND).collect();
        let values: Vec<_> = node
            .list("KeyValueFloat")?
            .iter()
            .map(|v| *v as f32)
            .collect();
        if times.is_empty() || values.len() != times.len() || times.windows(2).any(|t| t[0] >= t[1])
        {
            return None;
        }
        // Keys in a row with the same way of blending share one record of it.
        let kinds = node.list("KeyAttrFlags").unwrap_or_default();
        let counts = node.list("KeyAttrRefCount").unwrap_or_default();
        let data = node.list("KeyAttrDataFloat").unwrap_or_default();
        let (mut flags, mut slopes) = (vec![], vec![]);
        for (i, (kind, count)) in kinds.iter().zip(&counts).enumerate() {
            let slope = |k: usize| data.get(i * 4 + k).map_or(0., |v| *v as f32);
            for _ in 0..(*count as usize).min(times.len() - flags.len()) {
                flags.push(*kind as i32);
                slopes.push([slope(0), slope(1)]);
            }
        }
        flags.resize(times.len(), 4);
        slopes.resize(times.len(), [0.; 2]);
        Some(Self {
            times,
            values,
            flags,
            slopes,
        })
    }

    fn at(&self, time: f64) -> f32 {
        let next = self.times.partition_point(|t| *t <= time);
        if next == 0 || next == self.times.len() {
            return self.values[next.saturating_sub(1)];
        }
        let i = next - 1;
        let length = (self.times[next] - self.times[i]) as f32;
        let t = (time - self.times[i]) as f32 / length;
        let (a, b) = (self.values[i], self.values[next]);
        match self.flags[i] {
            f if f & 2 != 0 => {
                if f & 256 != 0 {
                    b
                } else {
                    a
                }
            }
            f if f & 8 != 0 => hermite(
                a,
                self.slopes[i][0] * length,
                b,
                self.slopes[i][1] * length,
                t,
            ),
            _ => a + (b - a) * t,
        }
    }
}

struct Bone {
    id: i64,
    name: String,
    parent: Option<usize>,
    p: V,
    r: V,
    /// Around the animated turn, and the order of its axes.
    before: Q,
    after: Q,
    order: [usize; 3],
    pivot: V,
    /// From the pivot of the turn back to the bone.
    back: V,
    scale: f32,
    moves: [Option<Curve>; 3],
    turns: [Option<Curve>; 3],
}

fn turn(v: V, order: [usize; 3]) -> Q {
    let v = v.array();
    let [a, b, c] = order.map(|i| Q::axis([V::X, V::Y, V::Z][i], v[i]));
    c * b * a
}

impl Bone {
    fn read(node: &Node) -> Option<Self> {
        let name = node.text(1).split(|b| *b == 0).next().unwrap_or_default();
        let bone = matches!(node.text(2), b"LimbNode" | b"Limb" | b"Root" | b"Null");
        // Without this mark, programs leave out the turns around the animated one.
        let active = node
            .property::<1>("RotationActive")
            .is_some_and(|[v]| v != 0.);
        let fixed = |name| {
            if active {
                node.vector(name, V::ZERO)
            } else {
                V::ZERO
            }
        };
        let order = node
            .property::<1>("RotationOrder")
            .map_or(0, |[v]| v as usize);
        let orders = [
            [0, 1, 2],
            [0, 2, 1],
            [1, 2, 0],
            [1, 0, 2],
            [2, 0, 1],
            [2, 1, 0],
        ];
        let scale = node.vector("Lcl Scaling", V(1., 1., 1.)).0;
        let turning = node.vector("RotationPivot", V::ZERO);
        let sizing = node.vector("ScalingPivot", V::ZERO);
        Some(Self {
            id: node.id(0)?,
            name: if bone {
                String::from_utf8_lossy(name).into_owned()
            } else {
                String::new()
            },
            parent: None,
            p: node.vector("Lcl Translation", V::ZERO),
            r: node.vector("Lcl Rotation", V::ZERO),
            before: turn(fixed("PreRotation"), orders[0]),
            after: turn(fixed("PostRotation"), orders[0]).inverse(),
            order: if active {
                *orders.get(order)?
            } else {
                orders[0]
            },
            pivot: turning + node.vector("RotationOffset", V::ZERO),
            back: node.vector("ScalingOffset", V::ZERO) + sizing - sizing * scale - turning,
            scale,
            moves: Default::default(),
            turns: Default::default(),
        })
    }

    fn local(&self, p: V, r: V) -> (V, Q) {
        let q = self.before * turn(r, self.order) * self.after;
        (p + self.pivot + q * self.back, q)
    }

    fn at(&self, time: f64) -> (V, Q) {
        let value = |curves: &[Option<Curve>; 3], rest: V| {
            let rest = rest.array();
            let [x, y, z] =
                std::array::from_fn(|i| curves[i].as_ref().map_or(rest[i], |c| c.at(time)));
            V(x, y, z)
        };
        self.local(value(&self.moves, self.p), value(&self.turns, self.r))
    }
}

/// Places every bone, from the parents down.
fn place(bones: &[Bone], order: &[usize], local: impl Fn(&Bone) -> (V, Q)) -> Vec<(V, Q, f32)> {
    let mut world = vec![(V::ZERO, Q::ID, 1.); bones.len()];
    for &i in order {
        let (p, q) = local(&bones[i]);
        let (a, b, scale) = bones[i].parent.map_or((V::ZERO, Q::ID, 1.), |p| world[p]);
        world[i] = (
            a + b * (p * scale),
            (b * q).normalized(),
            scale * bones[i].scale,
        );
    }
    world
}

fn turned(world: Vec<(V, Q, f32)>) -> Vec<(V, Q)> {
    world.into_iter().map(|(p, q, _)| (p, q)).collect()
}

pub(super) fn read(file: &[u8]) -> Res<Clip> {
    if !file.starts_with(&MAGIC[..18]) {
        return Err("Expected a binary FBX file. Save it as binary, not ASCII".into());
    }
    let (bones, order, poses) = parse(file).ok_or("Unsupported or damaged FBX file")?;
    let mut keys = vec![];
    for bone in &bones {
        for curve in bone.moves.iter().chain(&bone.turns).flatten() {
            keys.extend(&curve.times);
        }
    }
    let start = keys
        .iter()
        .copied()
        .reduce(f64::min)
        .ok_or("No animation in this file")?;
    let times = sample_times(keys.iter().map(|t| (t - start) as f32));

    // The values of the bones can be any frame of the motion. Of what a file
    // has, start from the pose that is most like a T-pose.
    let own = turned(place(&bones, &order, |b| b.local(b.p, b.r)));
    let zero = turned(place(&bones, &order, |b| b.local(b.p, V::ZERO)));
    let mut bound = place(&bones, &order, |b| b.local(b.p, b.r));
    for &i in &order {
        if let Some((p, q, scale)) = poses.get(&bones[i].id) {
            bound[i] = (*p, *q, *scale);
        } else if let Some(parent) = bones[i].parent {
            let (p, q) = bones[i].local(bones[i].p, bones[i].r);
            let (a, b, scale) = bound[parent];
            bound[i] = (
                a + b * (p * scale),
                (b * q).normalized(),
                scale * bones[i].scale,
            );
        }
    }
    let mut best: Option<(f32, Skeleton)> = None;
    for rest in [turned(bound), own, zero] {
        let skeleton = Skeleton {
            names: bones.iter().map(|b| b.name.clone()).collect(),
            parents: bones.iter().map(|b| b.parent).collect(),
            rest,
            placed: true,
        };
        let score = skeleton.likeness().unwrap_or(f32::MIN);
        if best.as_ref().is_none_or(|(old, _)| score > old + 0.05) {
            best = Some((score, skeleton));
        }
    }
    let (_, skeleton) = best.ok_or("No bones in this file")?;
    skeleton.clip(&times, &|i| {
        let time = start + f64::from(times[i]) / 1000.;
        turned(place(&bones, &order, |b| b.at(time)))
    })
}

type Poses = HashMap<i64, (V, Q, f32)>;

fn parse(file: &[u8]) -> Option<(Vec<Bone>, Vec<usize>, Poses)> {
    let version = u32::from_le_bytes(file.get(23..27)?.try_into().ok()?);
    let mut reader = Reader {
        file,
        at: 27,
        wide: version >= 7500,
    };
    let mut top = Node {
        name: b"",
        values: vec![],
        children: vec![],
    };
    while let Some(node) = reader.node(0)? {
        top.children.push(node);
    }
    let objects = top.child("Objects")?;
    let mut bones = objects
        .all("Model")
        .map(Bone::read)
        .collect::<Option<Vec<_>>>()?;
    if bones.len() > 4096 {
        return None;
    }
    let index: HashMap<_, _> = bones.iter().enumerate().map(|(i, b)| (b.id, i)).collect();
    let ids = |name: &'static str| -> HashMap<i64, &Node> {
        objects
            .all(name)
            .filter_map(|n| Some((n.id(0)?, n)))
            .collect()
    };
    let (stacks, layers) = (ids("AnimationStack"), ids("AnimationLayer"));
    let (groups, curves) = (ids("AnimationCurveNode"), ids("AnimationCurve"));

    let mut stack_of = HashMap::new();
    let mut layer_of = HashMap::new();
    let mut target = HashMap::new();
    let mut parts: HashMap<i64, Vec<(usize, i64)>> = HashMap::new();
    for row in top.child("Connections")?.all("C") {
        let (Some(from), Some(to)) = (row.id(1), row.id(2)) else {
            continue;
        };
        let name = row.text(3);
        if let (Some(&child), Some(&parent)) = (index.get(&from), index.get(&to)) {
            if row.text(0) == b"OO" {
                bones[child].parent = Some(parent);
            }
        } else if layers.contains_key(&from) && stacks.contains_key(&to) {
            stack_of.insert(from, to);
        } else if groups.contains_key(&from) && layers.contains_key(&to) {
            layer_of.insert(from, to);
        } else if let (true, Some(&bone)) = (groups.contains_key(&from), index.get(&to)) {
            target.insert(
                from,
                (bone, name == b"Lcl Rotation", name == b"Lcl Translation"),
            );
        } else if curves.contains_key(&from) && groups.contains_key(&to) {
            let axis = match name {
                b"d|X" => 0,
                b"d|Y" => 1,
                b"d|Z" => 2,
                _ => continue,
            };
            parts.entry(to).or_default().push((axis, from));
        }
    }
    // The first take that moves anything, and its first layer for each bone.
    let stack = objects
        .all("AnimationStack")
        .filter_map(|n| n.id(0))
        .find(|stack| {
            layer_of.iter().any(|(group, layer)| {
                stack_of.get(layer) == Some(stack)
                    && target.get(group).is_some_and(|t| t.1 || t.2)
                    && parts.contains_key(group)
            })
        })?;
    for layer in objects.all("AnimationLayer").filter_map(|n| n.id(0)) {
        if stack_of.get(&layer) != Some(&stack) {
            continue;
        }
        for (group, _) in layer_of.iter().filter(|(_, l)| **l == layer) {
            let Some(&(bone, turns, moves)) = target.get(group) else {
                continue;
            };
            let place = match (turns, moves) {
                (true, _) => &mut bones[bone].turns,
                (_, true) => &mut bones[bone].moves,
                _ => continue,
            };
            for (axis, curve) in parts.get(group).into_iter().flatten() {
                if place[*axis].is_none() {
                    place[*axis] = Some(Curve::read(curves[curve])?);
                }
            }
        }
    }

    let mut children = vec![vec![]; bones.len()];
    let mut order = vec![];
    for (i, bone) in bones.iter().enumerate() {
        match bone.parent {
            Some(parent) => children[parent].push(i),
            None => order.push(i),
        }
    }
    let mut done = 0;
    while let Some(&i) = order.get(done) {
        order.extend(&children[i]);
        done += 1;
    }
    if order.len() != bones.len() {
        return None;
    }

    let mut poses = HashMap::new();
    for node in objects.all("Pose").filter(|p| p.text(2) == b"BindPose") {
        for bone in node.all("PoseNode") {
            let id = bone.child("Node").and_then(|n| n.id(0));
            let matrix = bone.list("Matrix").filter(|m| m.len() == 16);
            let (Some(id), Some(m)) = (id, matrix) else {
                continue;
            };
            let [x, y, z, p] =
                [0, 4, 8, 12].map(|i| V(m[i] as f32, m[i + 1] as f32, m[i + 2] as f32));
            if x.cross(y).dot(z) > 0. {
                let q = Q::from_axes(x.normalized(), y.normalized(), z.normalized());
                poses.entry(id).or_insert((p, q, x.length()));
            }
        }
    }
    Some((bones, order, poses))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn damaged_files_are_refused() {
        let still = Clip::named(std::path::Path::new(""), "b-sit").unwrap();
        let file = write(&still);
        assert!(read(&file).is_ok());
        for end in [0, 10, 26, 40, 500, file.len() / 2, file.len() - 200] {
            assert!(read(&file[..end]).is_err(), "{end}");
        }
        assert!(read(b"; FBX 7.4.0 project file").is_err());
        // No change of a single byte may stop the program.
        for at in (27..file.len()).step_by(61) {
            let mut broken = file.clone();
            broken[at] ^= 0xff;
            let _ = read(&broken);
        }
    }

    /// Blender leaves out the T-pose, and the bones start as in the first frame.
    #[test]
    fn files_without_a_rest_pose_keep_the_hips_down() {
        let clip = Clip::named(std::path::Path::new(""), "b-sit").unwrap();
        let mut file = write(&clip);
        let rest = Rig::default().0[&Hips].1 * 100.;
        let old = [&[b'D'][..], &f64::from(rest).to_le_bytes()].concat();
        let at = file.windows(9).position(|w| w == old).unwrap();
        let low = rest + clip.at(0)[Offset].1;
        file[at + 1..at + 9].copy_from_slice(&f64::from(low).to_le_bytes());
        let error = clip.at(0)[Offset] - read(&file).unwrap().at(0)[Offset];
        assert!(error.length() < 1., "{error:?}");
    }

    #[test]
    fn packed_values_are_read_up_to_their_size() {
        use std::io::Write;
        let mut encoder = flate2::write::ZlibEncoder::new(vec![], flate2::Compression::best());
        encoder
            .write_all(&[1f32.to_le_bytes(); 3].concat())
            .unwrap();
        let bytes = encoder.finish().unwrap();
        let read = |count| {
            let raw = Raw::Array {
                kind: b'f',
                count,
                packed: true,
                bytes: &bytes,
            };
            raw.list()
        };
        assert_eq!(read(3), Some(vec![1.; 3]));
        assert_eq!(read(4), None);
        assert_eq!(read(usize::MAX), None);
    }

    #[test]
    fn angles_do_not_jump() {
        let mut before = V::ZERO;
        for degrees in 0..800 {
            let q = Q::axis(V(1., 2., 3.).normalized(), degrees as f32);
            let next = euler(q, before);
            assert!(
                (next - before).length() < 5.,
                "{degrees} {before:?} {next:?}"
            );
            assert!((turn(next, [0, 1, 2]) * V::X - q * V::X).length() < 1e-3);
            before = next;
        }
    }
}
