//! Eye values set in the panel. VRChat takes its own eye movement and blinking
//! back ten seconds after the last message, so keep repeating what is set.
use super::*;

const EYE: &str = "/tracking/eye/";
const LIDS: &str = "/tracking/eye/EyesClosedAmount";
const REPEAT: Duration = Duration::from_millis(100);

/// VRChat reads one gaze address at a time, and times the eyelids separately.
#[derive(Default)]
pub(super) struct Gaze {
    look: Option<(String, Vec<Arg>)>,
    lids: Option<(String, Vec<Arg>)>,
    sent: Option<Instant>,
}

impl Gaze {
    fn slot(&mut self, path: &str) -> Option<&mut Option<(String, Vec<Arg>)>> {
        match path {
            LIDS => Some(&mut self.lids),
            _ if path.starts_with(EYE) => Some(&mut self.look),
            _ => None,
        }
    }

    pub(super) fn held(&self) -> bool {
        self.look.is_some() || self.lids.is_some()
    }

    /// Another sender, such as an MCP client, now sets this value.
    pub(super) fn yield_to(&mut self, path: &str) {
        if let Some(slot) = self.slot(path) {
            *slot = None;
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
        if let Some(slot) = self.gaze.slot(path) {
            *slot = Some((path.to_owned(), args));
            self.gaze.sent = Some(Instant::now());
        }
        Ok(())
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
