//! Portable pose drafts contain only validated joint values and times.
//! The model, avatar address, live session and output options stay local.
use super::*;
use serde::Deserializer;
use std::path::Path;

const EXTENSION: &str = ".pose.json";
const MAX_CLIP: u64 = 262144;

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
    pub fn parse(value: &Value) -> Res<Self> {
        let clip: Self = serde_json::from_value(value.clone()).map_err(|e| e.to_string())?;
        if clip.version != 1
            || !(100..=60000).contains(&clip.duration_ms)
            || clip.keys.len() > 60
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

    pub fn duration(&self) -> u32 {
        self.duration_ms
    }

    /// Pose files in the export folder, newest first.
    pub fn list(root: &Path) -> Value {
        let mut files: Vec<_> = std::fs::read_dir(root.join("Exports"))
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|entry| {
                let name = entry.file_name().into_string().ok()?;
                let at = entry.metadata().ok().filter(|m| m.is_file())?.modified();
                name.ends_with(EXTENSION).then_some((at.ok()?, name))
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
            .filter(|_| !name.ends_with(EXTENSION))
        else {
            return Self::open(root, name);
        };
        let (frame, keys) = library::find(id).ok_or("Unknown animation")?;
        Ok(Self {
            version: 1,
            duration_ms: keys.last().map_or(1000, |(at, _)| *at),
            frame,
            keys: keys
                .into_iter()
                .map(|(at_ms, frame)| Key { at_ms, frame })
                .collect(),
        })
    }

    fn open(root: &Path, name: &str) -> Res<Self> {
        if !name.ends_with(EXTENSION) || name.contains(['/', '\\', ':']) {
            return Err("Expected a pose file name".into());
        }
        let path = root.join("Exports").join(name);
        let size = std::fs::metadata(&path).map_err(|e| e.to_string())?.len();
        if size > MAX_CLIP {
            return Err("File too large".into());
        }
        let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
        Self::parse(&serde_json::from_slice(&bytes).map_err(|e| e.to_string())?)
    }

    /// Saves under a chosen name, or the time. It never replaces a file.
    pub fn export(&self, root: &Path, name: &str) -> Res<Value> {
        let dest = root.join("Exports");
        let name: String = name
            .trim()
            .trim_end_matches(EXTENSION)
            .chars()
            .filter(|c| !c.is_control() && !r#"<>:"/\|?*"#.contains(*c))
            .take(60)
            .collect();
        // Windows drops trailing dots and spaces. `b-` and `e-` mark built-in entries.
        let name = name.trim_matches([' ', '.']);
        if !name.is_empty() {
            let file = (1..1000)
                .map(|n| match n {
                    1 => format!("{name}{EXTENSION}"),
                    _ => format!("{name} {n}{EXTENSION}"),
                })
                .find(|file| !dest.join(file).exists())
                .ok_or("Choose another name")?;
            crate::model::write_json(&dest, &file, self, MAX_CLIP)?;
            return Ok(json!(dest.join(file)));
        }
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis();
        let file = format!("VRCQ-{stamp}{EXTENSION}");
        crate::model::write_json(&dest, &file, self, MAX_CLIP)?;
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
}
