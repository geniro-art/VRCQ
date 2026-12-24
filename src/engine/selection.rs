//! Which profile controls apply to the current avatar, and who owns its inputs.
use super::*;

impl Engine {
    // Both Expressions and MCP must respect controls already owned by a
    // profile, including disabled bindings and longrun's master switch.
    pub(super) fn reserved_addresses(&self) -> impl Iterator<Item = &str> {
        self.active
            .iter()
            .map(|a| &a.control)
            .chain(
                self.config
                    .library
                    .iter()
                    .filter(|e| e.mode == Mode::Off)
                    .flat_map(|e| &e.manifest.controls),
            )
            .map(|c| c.address.as_str())
    }

    pub(super) fn unbound_parameters(&self) -> impl Iterator<Item = (&str, &Value)> {
        let reserved: HashSet<_> = self.reserved_addresses().collect();
        self.access.writable.iter().filter_map(move |name| {
            let path = format!("{PREFIX}{name}");
            if longrun_address(&path) || reserved.contains(path.as_str()) {
                return None;
            }
            self.observed.get(name).map(|v| (name.as_str(), v))
        })
    }

    pub(super) fn expressions(&self) -> impl Iterator<Item = (&str, &Value)> {
        self.unbound_parameters()
            .filter(|(name, value)| self.params.get(*name).is_some_and(|v| same_type(v, value)))
    }

    pub(super) fn selected_controls(&mut self) -> Vec<Active> {
        let (mut active, conflicts) =
            self.config
                .select(&self.avatar, &self.observed, &self.unity, &self.catalog);
        // The optional longrun number and lean controls are desktop inputs.
        // Older profiles may not advertise a Battle switch.
        let longrun_input = self.observed.get("VRMode").is_none_or(|v| v == 0)
            && self
                .observed
                .get("LR_Battle")
                .is_none_or(|v| v == true || v == 1);
        for a in &mut active {
            if a.longrun {
                a.armed &= self.longrun_enabled && (a.bindings.is_none() || longrun_input);
                if matches!(
                    a.control.address.as_str(),
                    "/avatar/parameters/LR_ZeroDown" | "/avatar/parameters/LR_ZeroUp"
                ) {
                    a.armed &=
                        longrun_input && self.observed.get("LR_Weapon").is_some_and(|v| v == 2);
                }
                if !a.armed || !longrun_input {
                    a.control.key.clear();
                }
            }
        }
        let claimed: Vec<_> = active
            .iter()
            .filter(|a| a.armed)
            .filter_map(|a| a.bindings.as_ref())
            .flat_map(Bindings::keys)
            .filter(|key| !key.key.is_empty())
            .map(|key| key.key.clone())
            .collect();
        // An equipped item owns its buttons. Other controls (e.g. a mouse
        // hold on the same avatar) remain available from the panel.
        for a in &mut active {
            if claimed.contains(&a.control.key) {
                a.control.key.clear();
            }
        }
        self.conflicts = conflicts;
        active
    }

    pub(super) fn choose(&mut self) {
        let active = self.selected_controls();
        if self.active != active {
            self.release(false);
            self.generation += 1;
            self.active = active;
        }
    }

    pub(super) fn set_longrun_enabled(&mut self, enabled: bool) {
        if self.longrun_enabled == enabled {
            return;
        }
        self.stop_step();
        self.longrun_enabled = enabled;
        // Only key ownership and availability can change. Preserve unrelated
        // holds, including panel presses on a control that loses a shortcut.
        let active = self.selected_controls();
        for (old, new) in std::mem::take(&mut self.active).into_iter().zip(&active) {
            let path = old.control.address;
            let lost_key = !old.control.key.is_empty() && new.control.key.is_empty();
            if old.longrun || (lost_key && self.physical.contains(&path)) {
                self.physical.retain(|p| p != &path);
                self.release_address(&path);
            }
        }
        self.active = active;
        self.generation += 1;
    }

    pub(super) fn sync(&mut self) {
        self.rescanned = Instant::now();
        self.bundle_error.clear();
        self.catalog = if self.config.presets {
            Catalog::load(&self.preset_dir)
        } else {
            Catalog::default()
        };
        self.unity = if !self.config.presets {
            vec![]
        } else if let Some(manifests) = &self.viewer.embedded {
            manifests.clone()
        } else {
            load_bundle(&self.root, &self.avatar).unwrap_or_else(|err| {
                self.bundle_error = err;
                vec![]
            })
        };
        self.sync_menu();
        self.catalog.prefer_unified_longrun(&mut self.unity);
        self.choose();
    }
}
