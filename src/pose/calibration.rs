//! Runtime Pose advertises a small, read-only measurement record. Only
//! accept a complete humanoid. Bad data must not affect the other controls.
use super::*;

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Arm {
    pub up: V,
    pub back: V,
    pub hinge: V,
    pub roll: V,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Calibration {
    pub scale: f32,
    pub eye: Option<f32>,
    pub mass: BTreeMap<Part, f32>,
    pub arms: [Arm; 2],
    rig: BTreeMap<Part, V>,
}

impl Rig {
    pub fn calibrated(bytes: &[u8]) -> Option<Self> {
        let mut data: Calibration = serde_json::from_slice(bytes).ok()?;
        let joints = std::mem::take(&mut data.rig);
        if !Self::default().0.keys().eq(joints.keys())
            || !joints.keys().eq(data.mass.keys())
            || joints.values().any(|p| !(0.0..=4.).contains(&p.length()))
            || !(0.4..=3.).contains(&joints[&Head].1)
            || !(0.15..=3.5).contains(&data.scale)
            || data.eye.is_some_and(|h| !(0.1..=4.).contains(&h))
            || data.mass.values().any(|v| !(-0.5..=1.).contains(v))
            || (data.mass.values().sum::<f32>() - 1.).abs() > 0.001
        {
            return None;
        }
        for [a, b] in [[Hips, Spine], [Spine, Chest], [Chest, Neck], [Neck, Head]] {
            if joints[&b].1 < joints[&a].1 {
                return None;
            }
        }
        for (basis, side) in data.arms.iter_mut().zip(SIDES) {
            for axis in [
                &mut basis.up,
                &mut basis.back,
                &mut basis.hinge,
                &mut basis.roll,
            ] {
                if !(0.98..=1.02).contains(&axis.length()) {
                    return None;
                }
                *axis = axis.normalized();
            }
            if basis.up.dot(basis.back).abs() > 0.02 || basis.hinge.dot(basis.roll).abs() > 0.05 {
                return None;
            }
            for [a, b, c] in [[side.arm[1], side.arm[2], side.arm[3]], side.leg] {
                for (start, end) in [(a, b), (b, c)] {
                    if !(0.03..=1.5).contains(&(joints[&end] - joints[&start]).length()) {
                        return None;
                    }
                }
            }
        }
        Some(Self(joints, Some(Box::new(data))))
    }

    pub fn has_calibration(&self) -> bool {
        self.1.is_some()
    }

    pub fn eye_height(&self) -> Option<f32> {
        self.1.as_ref()?.eye
    }
}
