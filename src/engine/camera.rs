//! In-game camera state: when it pauses gimmicks, and the saved Spout output.
use super::*;

const MODE: &str = "/usercamera/Mode";
const STREAMING: &str = "/usercamera/Streaming";

impl Engine {
    // Only a camera mode reported by VRChat counts. Spout can stay enabled
    // with the camera closed, and opening the preview needs no input lock.
    pub(super) fn camera_pauses_gimmicks(&self) -> bool {
        self.config.pause_gimmicks_with_camera
            && self.camera_open
            && self.requested_camera_mode.is_none()
            && self.connected()
    }
    pub(super) fn release_gimmicks(&mut self) {
        self.release(true);
        for i in 0..self.active.len() {
            let path = &self.active[i].control.address;
            if self.held.contains_key(path) {
                self.release_address(&path.clone());
            }
        }
    }
    pub(super) fn camera_mode(&mut self, mode: i32) {
        if mode < 0 {
            return;
        }
        if self.flight.is_some() && self.access.telemetry.get(MODE) != Some(&json!([mode])) {
            self.stop_flight();
        }
        self.access.telemetry.insert(MODE.into(), json!([mode]));
        let was_paused = self.camera_pauses_gimmicks();
        if self.requested_camera_mode.is_some_and(|(requested, sent)| {
            mode != requested || (!self.camera_open && sent.elapsed() > Duration::from_secs(2))
        }) {
            self.requested_camera_mode = None;
        }
        self.camera_open = mode != 0;
        if !self.camera_open {
            self.viewpoint = viewpoint::Viewpoint::default();
        }
        if !was_paused && self.camera_pauses_gimmicks() {
            self.release_gimmicks();
        }
    }
    // Apply the saved Spout preference to the first connection only. VRChat can
    // stop answering for a moment, such as while a world loads, and returning
    // from that must not undo a change made in the game.
    pub(super) fn initialize_stream_output(&mut self) {
        if self.stream_initialized
            || !self.online
            || !self.wants_osc()
            || self.paused
            || self.studio.playing()
            || self.access.extra.get(STREAMING) != Some(&Kind::Toggle)
        {
            return;
        }
        let Some(current) = self.access.signal_bool(STREAMING) else {
            return;
        };
        self.stream_initialized = true;
        if current != self.config.stream_output
            && let Err(error) = self.camera_command(
                "vrc_camera_streaming",
                &json!({"value":self.config.stream_output}),
            )
        {
            self.discovery_error = error;
        }
    }
    pub(super) fn set_stream_output(&mut self, enabled: bool) -> Res<()> {
        if !enabled {
            self.stop_flight();
        }
        if self.online && self.access.extra.get(STREAMING) == Some(&Kind::Toggle) {
            self.camera_command("vrc_camera_streaming", &json!({"value":enabled}))?;
            self.stream_initialized = true;
        }
        if enabled != self.config.stream_output {
            self.prefer(|config| config.stream_output = enabled)?;
        }
        Ok(())
    }
}
