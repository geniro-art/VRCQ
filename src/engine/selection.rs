//! Which profile controls apply to the current avatar, and who owns its inputs.
use super::*;

impl Engine {
    // Both Expressions and MCP must respect controls already owned by a
    // profile, including disabled bindings and a profile switched off.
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
            .chain(std::iter::once(self.lean_offset.as_str()))
    }

    pub(super) fn unbound_parameters(&self) -> impl Iterator<Item = (&str, &Value)> {
        let reserved: HashSet<_> = self.reserved_addresses().collect();
        self.access.writable.iter().filter_map(move |name| {
            // The pose receiver has its own typed, atomic controls.
            if name.starts_with(crate::pose::output::RECEIVER) {
                return None;
            }
            let path = format!("{PREFIX}{name}");
            if reserved.contains(path.as_str()) {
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
        for a in &mut active {
            if self.disabled.contains(&a.profile) {
                a.armed = false;
                a.control.key.clear();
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
        self.gates = self
            .catalog
            .presets
            .iter()
            .chain(&self.unity)
            .chain(self.config.library.iter().map(|e| &e.manifest))
            .flat_map(Manifest::gates)
            .cloned()
            .collect();
        let active = self.selected_controls();
        if self.active != active {
            self.release(false);
            self.generation += 1;
            self.active = active;
            self.choose_sidestep();
        }
    }

    // The address stays reserved for as long as its profile applies.
    fn choose_sidestep(&mut self) {
        let path = self
            .active
            .iter()
            .find_map(|a| a.sidestep.as_ref())
            .map_or_else(String::new, |s| format!("{PREFIX}{}", s.offset));
        if self.lean_offset != path {
            self.stop_step();
            self.lean_offset = path;
        }
    }

    pub(super) fn switched_off(&self, address: &str) -> bool {
        self.active
            .iter()
            .any(|a| a.control.address == address && self.disabled.contains(&a.profile))
    }

    pub(super) fn switch_profile(&mut self, name: &str, enabled: bool) -> Res<()> {
        if !self.active.iter().any(|a| a.profile == name) {
            return Err("Unknown profile".into());
        }
        if enabled {
            if !self.disabled.remove(name) {
                return Ok(());
            }
        } else if !self.disabled.insert(name.into()) {
            return Ok(());
        }
        self.stop_step();
        // Only key ownership and availability can change. Preserve unrelated
        // holds, including panel presses on a control that loses a shortcut.
        let active = self.selected_controls();
        for (old, new) in std::mem::take(&mut self.active).into_iter().zip(&active) {
            let path = old.control.address;
            let lost_key = !old.control.key.is_empty() && new.control.key.is_empty();
            if old.profile == name || (lost_key && self.physical.contains(&path)) {
                self.physical.retain(|p| p != &path);
                self.release_address(&path);
            }
        }
        self.active = active;
        self.choose_sidestep();
        self.generation += 1;
        Ok(())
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
        if self.config.presets {
            // The avatar's own manifest can list the same product.
            for m in &self.products {
                if !self.unity.iter().any(|u| u.name == m.name) {
                    self.unity.push(m.clone());
                }
            }
        }
        self.sync_menu();
        if !self.product_error.is_empty() {
            if !self.bundle_error.is_empty() {
                self.bundle_error.push_str(" · ");
            }
            self.bundle_error.push_str(&self.product_error);
        }
        self.choose();
    }
}
