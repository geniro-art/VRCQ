//! Animations hold only validated joint values and times. The model, avatar
//! address, live session and output options stay local. They are saved in the
//! common formats for humanoid motion.
use super::motion::{LONGEST, MOST_KEYS};
use super::*;
use crate::model::MAX_MOTION;
use serde::Deserializer;
use std::path::Path;

/// The common formats, and the one of VRCQ 0.0.18 and earlier.
const EXTENSIONS: [&str; 6] = [".vrma", ".fbx", ".bvh", ".anim", ".glb", ".pose.json"];

/// A file name without its extension, and the extension.
fn split_name(name: &str) -> Option<(&str, &'static str)> {
    EXTENSIONS.into_iter().find_map(|extension| {
        let at = name.len().checked_sub(extension.len())?;
        let end = name.get(at..)?;
        end.eq_ignore_ascii_case(extension)
            .then_some((&name[..at], extension))
    })
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Clip {
    version: u8,
    duration_ms: u32,
    #[serde(deserialize_with = "full_frame")]
    frame: Frame,
    keys: Vec<Key>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Key {
    at_ms: u32,
    #[serde(deserialize_with = "full_frame")]
    frame: Frame,
}

fn full_frame<'de, D: Deserializer<'de>>(d: D) -> Result<Frame, D::Error> {
    let mut joints = BTreeMap::<Part, V>::deserialize(d)?;
    // Files from before the toes and each finger joint could move.
    for side in SIDES {
        for part in side
            .digits
            .into_iter()
            .chain(side.spreads)
            .chain([side.toes])
        {
            joints.entry(part).or_insert(V::ZERO);
        }
    }
    if joints.len() != PARTS.len() || joints.iter().any(|(&p, &v)| p.bound(v) != v) {
        return Err(serde::de::Error::custom("Invalid joint values"));
    }
    Ok(Frame(joints))
}

impl Clip {
    pub(super) fn new(duration_ms: u32, frame: Frame, keys: Vec<(u32, Frame)>) -> Self {
        Self {
            version: 1,
            duration_ms: duration_ms.clamp(100, LONGEST),
            frame,
            keys: keys
                .into_iter()
                .map(|(at_ms, frame)| Key { at_ms, frame })
                .collect(),
        }
    }

    /// Opens a file of any supported format. The name tells which one it is.
    pub fn read(name: &str, bytes: &[u8]) -> Res<Self> {
        if bytes.len() as u64 > MAX_MOTION {
            return Err("File too large".into());
        }
        match split_name(name) {
            Some((_, ".vrma" | ".glb")) => vrma::read(bytes),
            Some((_, ".bvh")) => bvh::read(bytes),
            Some((_, ".fbx")) => fbx::read(bytes),
            Some((_, ".anim")) => anim::read(bytes),
            // Any other name has always been accepted for these.
            _ if name.to_ascii_lowercase().ends_with(".json") => {
                Self::parse(&serde_json::from_slice(bytes).map_err(|e| e.to_string())?)
            }
            _ => Err("Expected a VRMA, GLB, FBX, BVH or ANIM file".into()),
        }
    }

    pub fn parse(value: &Value) -> Res<Self> {
        let clip: Self = serde_json::from_value(value.clone()).map_err(|e| e.to_string())?;
        if clip.version != 1
            || !(100..=LONGEST).contains(&clip.duration_ms)
            || clip.keys.len() > MOST_KEYS
            || clip.keys.iter().any(|k| k.at_ms > clip.duration_ms)
            || clip
                .keys
                .windows(2)
                .any(|pair| pair[1].at_ms <= pair[0].at_ms)
        {
            return Err("Invalid pose file or timeline".into());
        }
        Ok(clip)
    }

    /// The pose at a time in the clip. It holds its ends outside the keys.
    pub fn at(&self, ms: u32) -> Frame {
        let next = self.keys.partition_point(|k| k.at_ms <= ms);
        match (
            next.checked_sub(1).map(|i| &self.keys[i]),
            self.keys.get(next),
        ) {
            (Some(a), Some(b)) => {
                let blend = (ms - a.at_ms) as f32 / (b.at_ms - a.at_ms) as f32;
                a.frame.interpolate(&b.frame, blend)
            }
            (Some(key), None) | (None, Some(key)) => key.frame.clone(),
            (None, None) => self.frame.clone(),
        }
    }

    pub(super) fn times(&self) -> impl Iterator<Item = u32> {
        self.keys.iter().map(|k| k.at_ms)
    }

    pub fn duration(&self) -> u32 {
        self.duration_ms
    }

    /// Animation files in the export folder, newest first.
    pub fn list(root: &Path) -> Value {
        let mut files: Vec<_> = std::fs::read_dir(root.join("Exports"))
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|entry| {
                let name = entry.file_name().into_string().ok()?;
                let at = entry.metadata().ok().filter(|m| m.is_file())?.modified();
                split_name(&name)?;
                Some((at.ok()?, name))
            })
            .collect();
        files.sort_by(|a, b| b.cmp(a));
        files.truncate(100);
        json!(files.into_iter().map(|(_, name)| name).collect::<Vec<_>>())
    }

    /// A built-in animation such as `b-wave`, or a file in the export folder.
    pub fn named(root: &Path, name: &str) -> Res<Self> {
        let Some(id) = name
            .strip_prefix("b-")
            .filter(|_| split_name(name).is_none())
        else {
            return Self::open(root, name);
        };
        let (frame, keys) = library::find(id).ok_or("Unknown animation")?;
        let end = keys.last().map_or(1000, |(at, _)| *at);
        Ok(Self::new(end, frame, keys))
    }

    fn open(root: &Path, name: &str) -> Res<Self> {
        if split_name(name).is_none() || name.contains(['/', '\\', ':']) {
            return Err("Expected an animation file name".into());
        }
        let path = root.join("Exports").join(name);
        let size = std::fs::metadata(&path).map_err(|e| e.to_string())?.len();
        if size > MAX_MOTION {
            return Err("File too large".into());
        }
        let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
        Self::read(name, &bytes)
    }

    /// Saves under a chosen name, or the time. It never replaces a file.
    pub fn export(&self, root: &Path, name: &str, format: &str) -> Res<Value> {
        let (extension, bytes) = match format {
            "vrma" => (".vrma", vrma::write(self)?),
            "bvh" => (".bvh", bvh::write(self).into_bytes()),
            "fbx" => (".fbx", fbx::write(self)),
            "anim" => (".anim", anim::write(self).into_bytes()),
            _ => return Err("Unknown file format".into()),
        };
        let dest = root.join("Exports");
        let name = name.trim();
        let name: String = split_name(name)
            .map_or(name, |(name, _)| name)
            .chars()
            .filter(|c| !c.is_control() && !r#"<>:"/\|?*"#.contains(*c))
            .take(60)
            .collect();
        // Windows drops trailing dots and spaces. `b-` and `e-` mark built-in entries.
        let name = name.trim_matches([' ', '.']);
        let file = if name.is_empty() {
            let stamp = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis();
            format!("VRCQ-{stamp}{extension}")
        } else {
            (1..1000)
                .map(|n| match n {
                    1 => format!("{name}{extension}"),
                    _ => format!("{name} {n}{extension}"),
                })
                .find(|file| !dest.join(file).exists())
                .ok_or("Choose another name")?
        };
        crate::model::write_file(&dest, &file, &bytes)?;
        Ok(json!(dest.join(file)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn built_in_animations_are_valid_and_loop() {
        let root = Path::new("");
        for id in [
            "t", "sit", "point", "idle", "wave", "nod", "refuse", "bow", "clap", "cheer", "dance",
        ] {
            let clip = Clip::named(root, &format!("b-{id}")).unwrap();
            let value = json!(clip);
            assert_eq!(json!(Clip::parse(&value).unwrap()), value, "{id}");
            assert_eq!(clip.at(0), clip.at(clip.duration()), "{id}");
        }
        assert!(Clip::named(root, "b-other").is_err());
    }

    #[test]
    fn pose_files_bound_every_joint_and_key() {
        let p = json!(Frame::default());
        let mut clip = json!({"version":1,"duration_ms":1200,"frame":p,
            "keys":[{"at_ms":0,"frame":p},{"at_ms":1200,"frame":p}]});
        assert_eq!(json!(Clip::parse(&clip).unwrap()), clip);
        let mut old = clip.clone();
        for toes in ["leftToes", "rightToes", "leftIndex", "rightSpreadEnd"] {
            old["frame"].as_object_mut().unwrap().remove(toes);
        }
        assert_eq!(json!(Clip::parse(&old).unwrap()), clip);
        for invalid in [json!(0), json!(1201)] {
            clip["keys"][1]["at_ms"] = invalid;
            assert!(Clip::parse(&clip).is_err());
        }
        clip["keys"][1]["at_ms"] = json!(1000);
        clip["keys"][1]["frame"]["head"] = json!([1000, 0, 0]);
        assert!(Clip::parse(&clip).is_err());
        clip["keys"][1]["frame"] = json!({});
        assert!(Clip::parse(&clip).is_err());
        clip["keys"] = json!([]);
        clip["mode"] = json!("trackers");
        assert!(Clip::parse(&clip).is_err());
    }

    /// The largest distance between two poses, over joints and fingertips.
    fn apart(a: &Frame, b: &Frame) -> f32 {
        let rig = Rig::default();
        let joints = motion::skeleton();
        let place = |frame: &Frame| {
            let turns = motion::turns(&rig, frame, &joints);
            let mut bones: Vec<Bone> = vec![];
            for (joint, turn) in joints.iter().zip(turns) {
                let bone = match joint.parent {
                    None => Bone {
                        p: rig.bones(frame)[&Hips].p,
                        q: turn,
                    },
                    Some(i) => Bone {
                        p: bones[i].p + bones[i].q * motion::flip(joint.p - joints[i].p),
                        q: bones[i].q * turn,
                    },
                };
                bones.push(bone);
            }
            // The end of a stick across each bone shows its own turn too.
            bones
                .iter()
                .flat_map(|b| [b.p, b.p + b.q * V(0.1, 0.1, 0.1)])
                .collect::<Vec<_>>()
        };
        place(a)
            .into_iter()
            .zip(place(b))
            .map(|(a, b)| (a - b).length())
            .fold(0., f32::max)
    }

    #[test]
    fn common_formats_keep_every_built_in_animation() {
        for id in [
            "t", "sit", "point", "idle", "wave", "nod", "refuse", "bow", "clap", "cheer", "dance",
        ] {
            let clip = Clip::named(Path::new(""), &format!("b-{id}")).unwrap();
            let vrma = Clip::read("a.VRMA", &vrma::write(&clip).unwrap()).unwrap();
            let bvh = Clip::read("a.bvh", bvh::write(&clip).as_bytes()).unwrap();
            assert_eq!(vrma.duration(), clip.duration(), "{id}");
            assert!(bvh.duration().abs_diff(clip.duration()) < 34, "{id}");
            let fbx = Clip::read("a.fbx", &fbx::write(&clip)).unwrap();
            let anim = Clip::read("a.anim", anim::write(&clip).as_bytes()).unwrap();
            for (name, again) in [
                ("vrma", &vrma),
                ("bvh", &bvh),
                ("fbx", &fbx),
                ("anim", &anim),
            ] {
                assert!(
                    again.duration().abs_diff(clip.duration()) < 34,
                    "{id} {name}"
                );
                assert_eq!(json!(Clip::parse(&json!(again)).unwrap()), json!(again));
                for ms in (0..clip.duration()).step_by(50) {
                    let error = apart(&clip.at(ms), &again.at(ms));
                    // Muscles bend an elbow about another axis than the doll.
                    let most = if name == "anim" { 0.03 } else { 0.012 };
                    assert!(error < most, "{id} {name} {ms} {error}");
                }
            }
            // Keys come back, not one for every frame of the file.
            assert!(
                vrma.keys.len() <= clip.keys.len() + 2,
                "{id} {}",
                vrma.keys.len()
            );
        }
    }

    #[test]
    fn common_formats_keep_poses_at_the_limits() {
        let mut seed = 7u32;
        let mut random = || {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            (seed >> 8) as f32 / (1 << 24) as f32
        };
        for round in 0..200 {
            let mut frame = Frame::default();
            for part in PARTS {
                let (a, b) = part.limits();
                let v = [(a.0, b.0), (a.1, b.1), (a.2, b.2)].map(|(a, b)| a + (b - a) * random());
                frame.set(part, V(v[0], v[1], v[2]));
            }
            let clip = Clip::new(1000, frame.clone(), vec![]);
            for (name, again) in [
                ("fbx", fbx::read(&fbx::write(&clip)).unwrap()),
                ("vrma", vrma::read(&vrma::write(&clip).unwrap()).unwrap()),
                ("bvh", bvh::read(bvh::write(&clip).as_bytes()).unwrap()),
            ] {
                assert!(again.keys.is_empty() && again.duration() == 1000);
                let error = apart(&frame, &again.frame);
                assert!(
                    error < 0.01,
                    "{round} {name} {error} {frame:?} {:?}",
                    again.frame
                );
            }
        }
    }

    #[test]
    fn a_full_turn_does_not_blend_backwards() {
        let mut turned = Frame::default();
        turned.set(Hips, V(0., 180., 0.));
        let mut from = turned.clone();
        from.set(Hips, V(0., -180., 0.));
        let clip = Clip::new(2000, from.clone(), vec![(0, from), (2000, turned)]);
        let again = vrma::read(&vrma::write(&clip).unwrap()).unwrap();
        for ms in (0..2000).step_by(10) {
            assert!(apart(&clip.at(ms), &again.at(ms)) < 0.01, "{ms}");
        }
    }
}
