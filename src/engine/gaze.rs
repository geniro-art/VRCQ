//! Eye values set in the panel. VRChat takes its own eye movement and blinking
//! back ten seconds after the last message, so keep repeating what is set.
use super::*;

const EYE: &str = "/tracking/eye/";
const LIDS: &str = "/tracking/eye/EyesClosedAmount";
const REPEAT: Duration = Duration::from_millis(100);

type EyeValue = (String, Vec<Arg>);

fn per_eye(path: &str) -> bool {
    path.starts_with("/tracking/eye/LeftRight")
}

/// VRChat reads one gaze address at a time, and times the eyelids separately.
#[derive(Default)]
pub(super) struct Gaze {
    look: Option<EyeValue>,
    // Only the last value actually sent in the other mode, never a draft.
    other: Option<EyeValue>,
    lids: Option<EyeValue>,
    sent: Option<Instant>,
}

impl Gaze {
    pub(super) fn held(&self) -> bool {
        self.look.is_some() || self.lids.is_some()
    }

    /// Another sender, such as an MCP client, now sets this value.
    pub(super) fn yield_to(&mut self, path: &str) {
        if path == LIDS {
            self.lids = None;
        } else if path.starts_with(EYE) {
            self.look = None;
            self.other = None;
        }
    }
}

/// Straight ahead at one metre, with open eyes.
fn neutral(path: &str) -> Vec<Arg> {
    let name = path.strip_prefix(EYE).unwrap_or_default();
    wire::EYES
        .iter()
        .filter(|(eye, _)| *eye == name)
        .flat_map(|(_, fields)| *fields)
        .map(|field| {
            let ahead = field.ends_with('z') || *field == "distance";
            Arg::Float(if ahead { 1. } else { 0. })
        })
        .collect()
}

impl Engine {
    pub(super) fn send_direct(&mut self, path: &str, args: Vec<Arg>) -> Res<()> {
        self.send(path, args.clone())?;
        let gaze = &mut self.gaze;
        if path == LIDS {
            gaze.lids = Some((path.to_owned(), args));
        } else if path.starts_with(EYE) {
            if let Some(previous) = gaze.look.replace((path.to_owned(), args))
                && per_eye(&previous.0) != per_eye(path)
            {
                gaze.other = Some(previous);
            }
        } else {
            return Ok(());
        }
        gaze.sent = Some(Instant::now());
        Ok(())
    }

    pub(super) fn switch_gaze(&mut self, separate: bool) -> Res<()> {
        // Selecting controls alone must not take over automatic gaze.
        let Some((active, _)) = &self.gaze.look else {
            return Ok(());
        };
        if per_eye(active) == separate {
            return Ok(());
        }
        if let Some((path, args)) = self.gaze.other.clone() {
            return self.send_direct(&path, args);
        }
        let path = if separate {
            "/tracking/eye/LeftRightPitchYaw"
        } else {
            "/tracking/eye/CenterPitchYawDist"
        };
        self.send_direct(path, neutral(path))
    }

    // The monitor and its counter only show changes, not each repetition.
    pub(super) fn tick_gaze(&mut self, now: Instant) {
        let Some(socket) = &self.socket else { return };
        if self.paused
            || !self.gaze.held()
            || (self.gaze.sent).is_some_and(|sent| now.duration_since(sent) < REPEAT)
        {
            return;
        }
        for (path, args) in self.gaze.look.iter().chain(&self.gaze.lids) {
            let _ = wire::transmit(socket, self.port(), path, args.clone());
        }
        self.gaze.sent = Some(now);
    }

    /// Look ahead now. VRChat moves the eyes itself again after its timeout.
    pub(super) fn reset_gaze(&mut self) {
        let gaze = std::mem::take(&mut self.gaze);
        for (path, _) in gaze.look.into_iter().chain(gaze.lids) {
            let _ = self.send(&path, neutral(&path));
        }
    }
}
