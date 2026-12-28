//! Portable pose drafts contain only validated joint values and times.
//! The model, avatar address, live session and output options stay local.
use super::*;
use serde::Deserializer;
use std::path::Path;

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
    let joints = BTreeMap::<Part, V>::deserialize(d)?;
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

    pub fn export(&self, root: &Path) -> Res<Value> {
        let dest = root.join("Exports");
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis();
        let file = format!("VRCQ-{stamp}.pose.json");
        crate::model::write_json(&dest, &file, self, 262144)?;
        Ok(json!(dest.join(file)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pose_files_bound_every_joint_and_key() {
        let p = json!(Frame::default());
        let mut clip = json!({"version":1,"duration_ms":1200,"frame":p,
            "keys":[{"at_ms":0,"frame":p},{"at_ms":1200,"frame":p}]});
        assert_eq!(json!(Clip::parse(&clip).unwrap()), clip);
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
