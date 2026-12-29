//! Pressed inputs. Every hold remembers the value that releases it.
use super::*;

/// Switches on the panel. They stay on while the game has the focus.
const LATCHED: [&str; 3] = ["/input/Run", "/input/GrabLeft", "/input/GrabRight"];

impl Engine {
    pub(super) fn set_held(&mut self, addr: &str, value: Arg, release: Arg, down: bool) -> Res<()> {
        if down {
            self.send(addr, vec![value])?;
            self.held.insert(addr.to_string(), release);
        } else if let Some(zero) = self.held.remove(addr) {
            self.send(addr, vec![zero])?;
        }
        Ok(())
    }

    pub(super) fn panel_button(&mut self, name: &str, down: bool) -> Res<()> {
        let path = format!("/input/{name}");
        self.ui_last = Instant::now();
        self.take_over(&path);
        // VRChat can miss a down/up pair processed in one frame. Count from
        // the actual send, not the WebView event. Blur and pause still release now.
        if matches!(
            name,
            "Voice" | "ToggleSitStand" | "AFKToggle" | "PanicButton"
        ) {
            if down {
                self.set_held(&path, Arg::Int(1), Arg::Int(0), true)?;
                self.panel_presses.insert(
                    path,
                    PanelPress {
                        until: Instant::now() + Duration::from_millis(100),
                        released: false,
                    },
                );
                return Ok(());
            }
            if let Some(press) = self.panel_presses.get_mut(&path) {
                if Instant::now() < press.until {
                    press.released = true;
                    return Ok(());
                }
                self.panel_presses.remove(&path);
            }
        }
        self.set_held(&path, Arg::Int(1), Arg::Int(0), down)?;
        // Some items stay in the hand after the grab ends, so let go as well.
        if let Some(side) = name.strip_prefix("Grab").filter(|_| !down) {
            let path = format!("/input/Drop{side}");
            self.take_over(&path);
            self.set_held(&path, Arg::Int(1), Arg::Int(0), true)?;
            self.panel_presses.insert(
                path,
                PanelPress {
                    until: Instant::now() + Duration::from_millis(100),
                    released: true,
                },
            );
        }
        Ok(())
    }

    /// Presses that end when the panel loses the focus or stops polling.
    pub(super) fn momentary(&self) -> Vec<String> {
        self.held
            .keys()
            .filter(|p| {
                !LATCHED.contains(&p.as_str())
                    && !self.physical.contains(p)
                    && !self.timed.contains_key(*p)
            })
            .cloned()
            .collect()
    }

    pub(super) fn release_address(&mut self, path: &str) {
        self.panel_presses.remove(path);
        self.timed.remove(path);
        self.actions.remove(path);
        if let Some(zero) = self.held.remove(path) {
            let _ = self.send(path, vec![zero]);
        }
    }

    pub(super) fn release(&mut self, physical_only: bool) {
        if !physical_only {
            self.stop_pose();
            self.stop_flight();
            self.rest_viewpoint();
            self.close_menu();
            self.stop_studio();
            self.reset_gaze();
        }
        self.stop_step();
        let paths: Vec<_> = if physical_only {
            std::mem::take(&mut self.physical)
        } else {
            self.physical.clear();
            self.held.keys().cloned().collect()
        };
        for path in paths {
            self.release_address(&path);
        }
        self.keys.previous.clear();
        self.keys.taps = None;
    }

    pub fn release_ui(&mut self) {
        self.stop_flight();
        self.rest_viewpoint();
        self.release_menu_inputs();
        for path in self.momentary() {
            self.release_address(&path);
        }
    }
}
