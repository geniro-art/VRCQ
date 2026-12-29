//! Keyboard and mouse bindings, and the panel controls that share their addresses.
use super::*;

/// The longest pause between two taps of the same key.
const TAP: Duration = Duration::from_millis(350);

impl Engine {
    pub fn needs_keys(&self) -> bool {
        self.socket.is_some()
            && self.config.input
            && !self.paused
            && !self.camera_pauses_gimmicks()
            && self.connected()
            && (!self.config.pose_keys.is_empty()
                || self.active.iter().any(|e| {
                    e.armed
                        && (!e.control.key.is_empty()
                            || e.bindings
                                .as_ref()
                                .is_some_and(|b| b.keys().any(|k| k.chord().is_some())))
                }))
    }
    pub fn sample(&mut self, foreground: bool, mut pressed: impl FnMut(u16) -> bool) {
        if !foreground || !self.needs_keys() {
            if !self.keys.previous.is_empty() {
                self.release(true)
            }
            return;
        }
        let mut keys = BTreeMap::new();
        let mut down = |chord: u32| {
            [(16, 0x11), (17, 0x10), (18, 0x12)]
                .into_iter()
                .all(|(bit, key)| chord & (1 << bit) == 0 || pressed(key))
                && pressed(chord as u16)
        };
        for a in self.active.iter().filter(|a| a.armed) {
            if let Some(bindings) = &a.bindings {
                for key in bindings.keys().filter_map(Binding::chord) {
                    keys.entry(key).or_insert_with(|| down(key));
                }
            }
            if let Some(code) = chord(&a.control.key) {
                keys.entry(code).or_insert_with(|| down(code));
            }
        }
        for code in self.config.pose_keys.iter().filter_map(|k| chord(&k.key)) {
            keys.entry(code).or_insert_with(|| down(code));
        }
        // Ctrl+F is not also a plain F.
        let combined: Vec<_> = keys
            .iter()
            .filter(|&(&key, &on)| on && key > 0xFFFF)
            .map(|(key, _)| key & 0xFFFF)
            .collect();
        for key in combined {
            if let Some(on) = keys.get_mut(&key) {
                *on = false;
            }
        }
        // Do not send e.g. a Q shortcut during the window change. Require
        // an up sample before allowing the same physical key to fire again.
        if let Some(key) = self.focus_key()
            && keys
                .iter()
                .any(|(&code, &on)| on && code as u16 == key.code)
            && pressed(0x11) == key.ctrl
            && pressed(0x10) == key.shift
            && pressed(0x12) == key.alt
        {
            if !self.keys.previous.is_empty() {
                self.release(true);
            }
            return;
        }
        for i in 0..self.active.len() {
            if !self.active[i].armed {
                continue;
            }
            if let Some(bindings) = self.active[i].bindings.as_ref() {
                let edge = |b: &Binding| {
                    let k = b.chord()?;
                    let down = *keys.get(&k)?;
                    (self.keys.previous.get(&k) == Some(&!down)).then_some(down)
                };
                let modifier = edge(&bindings.modifier);
                let pulse = bindings.pulses.iter().position(|b| edge(b) == Some(true));
                if modifier.is_some() || pulse.is_some() {
                    self.take_over(&self.active[i].control.address.clone());
                    let _ = self.action(i, modifier, pulse, true);
                }
                continue;
            }
            let c = &self.active[i].control;
            if let Some(k) = chord(&c.key) {
                let down = keys[&k];
                if self.keys.previous.get(&k) == Some(&!down) {
                    let addr = c.address.clone();
                    let kind = c.kind;
                    if kind == Kind::Hold && !down && !self.physical.contains(&addr) {
                        continue;
                    }
                    if kind == Kind::Toggle {
                        if down {
                            let _ = self.operate(i, &Value::Bool(true));
                        }
                        continue;
                    }
                    self.take_over(&addr);
                    if self.operate(i, &json!(down)).is_ok() {
                        if down {
                            self.physical.push(addr)
                        } else {
                            self.physical.retain(|p| p != &addr)
                        }
                    }
                }
            }
        }
        self.step(&mut pressed);
        self.tap_poses(&keys, Instant::now());
        self.keys.previous = keys;
    }

    /// Counts taps. A key that is also bound to more taps waits for them.
    fn tap_poses(&mut self, keys: &BTreeMap<u32, bool>, now: Instant) {
        let binds = &self.config.pose_keys;
        let bound = |code, taps| {
            let mut all = binds.iter();
            all.find(|k| k.taps == taps && chord(&k.key) == Some(code))
                .map(|k| (k.clip.clone(), k.times))
        };
        let mut due = None;
        if let Some((code, taps, at)) = self.keys.taps
            && now.duration_since(at) > TAP
        {
            due = bound(code, taps);
            self.keys.taps = None;
        }
        for (&code, &down) in keys {
            if !down
                || self.keys.previous.get(&code) != Some(&false)
                || !binds.iter().any(|k| chord(&k.key) == Some(code))
            {
                continue;
            }
            let taps = match self.keys.taps.take() {
                Some((last, taps, _)) if last == code => taps + 1,
                Some((last, taps, _)) => {
                    due = bound(last, taps).or(due);
                    1
                }
                None => 1,
            };
            if (binds.iter()).any(|k| k.taps > taps && chord(&k.key) == Some(code)) {
                self.keys.taps = Some((code, taps, now));
            } else {
                due = bound(code, taps).or(due);
            }
        }
        if let Some((clip, times)) = due {
            // Nothing can play it now, for example without a writable output.
            let _ = self.toggle_pose(clip, times);
        }
    }
    // Automatic movement belongs to the foreground keyboard, never to the
    // panel. A manifest only declares a bounded step for its own two holds.
    // Release our own two outputs on every reset.
    fn send_step(&mut self, out: lean::Output) -> Res<()> {
        if out.axis == 0. && self.lean.sent.axis != 0. {
            self.send(lean::AXIS, vec![Arg::Float(0.)])?;
            self.lean.sent.axis = 0.;
        }
        if out.offset != self.lean.sent.offset {
            self.send(&self.lean_offset.clone(), vec![Arg::Float(out.offset)])?;
            self.lean.sent.offset = out.offset;
        }
        if out.axis != self.lean.sent.axis {
            self.send(lean::AXIS, vec![Arg::Float(out.axis)])?;
            self.lean.sent.axis = out.axis;
        }
        Ok(())
    }
    pub(super) fn stop_step(&mut self) {
        if self.send_step(lean::Output::default()).is_ok() {
            self.lean = Step::default();
        } else {
            self.lean.cancel();
        }
    }
    fn step(&mut self, pressed: &mut impl FnMut(u16) -> bool) {
        // Require the avatar's OSC output, not a local parameter echo.
        // Without the offset the hold still leans in place.
        let p = &self.observed;
        let number = |name: &str| p.get(name).and_then(Value::as_f64);
        let upright = number("Upright").unwrap_or_default() as f32;
        let owner = self
            .active
            .iter()
            .find(|a| a.sidestep.is_some() && a.open && !self.disabled.contains(&a.profile))
            .and_then(|a| a.sidestep.as_ref());
        let ready = !self.held.contains_key(lean::AXIS)
            && p.get("Grounded").is_some_and(|v| v == true || v == 1)
            && number("VRMode") == Some(0.)
            && number("VelocityZ").is_some_and(|z| z.abs() < 0.08);
        let stride = owner
            .filter(|s| ready && p.get(&s.offset).is_some_and(Value::is_f64))
            .and_then(|s| {
                Some(lean::Stride {
                    range: s.range,
                    reach: s.metres(upright)?,
                })
            });
        let (Some(owner), Some(stride), Some(speed)) = (owner, stride, number("VelocityX")) else {
            self.stop_step();
            return;
        };
        let physical = |name: &str| {
            self.physical
                .iter()
                .any(|a| a.strip_prefix(PREFIX) == Some(name))
        };
        let direction = if owner.ready(p) {
            i8::from(physical(&owner.right)) - i8::from(physical(&owner.left))
        } else {
            0
        };
        // Check movement keys only during a lean. Never take over a manual
        // strafe, jump or panel axis. Do not issue a return on focus loss.
        let manual = (direction != 0 || self.lean.sent != lean::Output::default())
            && [0x41, 0x44, 0x57, 0x53, 0x20, 0x25, 0x26, 0x27, 0x28]
                .into_iter()
                .any(pressed);
        let output = self
            .lean
            .update(Instant::now(), direction, speed as f32, stride, manual);
        if self.send_step(output).is_err() {
            self.stop_step();
        }
    }
    pub(super) fn action(
        &mut self,
        index: usize,
        modifier: Option<bool>,
        pulse: Option<usize>,
        physical: bool,
    ) -> Res<()> {
        let a = self
            .active
            .get(index)
            .filter(|a| a.armed)
            .ok_or("Control unavailable")?;
        let bindings = a.bindings.as_ref().ok_or("Expected integer shortcuts")?;
        let addr = a.control.address.clone();
        let button = pulse
            .map(|i| bindings.pulses.get(i).ok_or("Unknown shortcut"))
            .transpose()?;
        let state = self.actions.entry(addr.clone()).or_default();
        if let Some(down) = modifier {
            state.modified = down;
        }
        // A pulse outlasts a tap. ADS may change before the pulse ends.
        if state.pulse_end.is_some() {
            return Ok(());
        }
        let value = if let Some(b) = button {
            if state.modified {
                b.modified.unwrap_or(b.value)
            } else {
                b.value
            }
        } else if state.modified {
            bindings.modifier.value
        } else {
            bindings.rest
        };
        self.set_held(&addr, Arg::Int(value), Arg::Int(0), true)?;
        if pulse.is_some() {
            self.actions.get_mut(&addr).unwrap().pulse_end =
                Some(Instant::now() + Duration::from_millis(100));
        }
        if physical && !self.physical.contains(&addr) {
            self.physical.push(addr);
        }
        Ok(())
    }
    pub(super) fn finish_pulses(&mut self, now: Instant) {
        if self.actions.is_empty() {
            return;
        }
        for i in 0..self.active.len() {
            let Some(state) = self.actions.get_mut(&self.active[i].control.address) else {
                continue;
            };
            if state.pulse_end.is_some_and(|end| now >= end) {
                state.pulse_end = None;
                let _ = self.action(i, None, None, false);
            }
        }
    }
    pub(super) fn operate(&mut self, index: usize, v: &Value) -> Res<()> {
        let active = self.active.get(index).ok_or("Select a control")?;
        if self.disabled.contains(&active.profile) {
            return Err("This profile is off".into());
        }
        if active.bindings.is_some() {
            let addr = active.control.address.clone();
            return match v.as_i64() {
                Some(0) => self.action(
                    index,
                    Some(!self.actions.get(&addr).is_some_and(|s| s.modified)),
                    None,
                    false,
                ),
                Some(n @ 1..=8) => self.action(index, None, Some(n as usize - 1), false),
                _ => Err("Unknown shortcut".into()),
            };
        }
        let c = active.control.clone();
        let addr = &c.address;
        let arg = match c.kind {
            Kind::Hold => {
                return self.set_held(
                    addr,
                    Arg::Bool(true),
                    Arg::Bool(false),
                    v.as_bool().ok_or("Expected button")?,
                );
            }
            Kind::Toggle => Arg::Bool(
                !self
                    .params
                    .get(&addr[PREFIX.len()..])
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
            ),
            Kind::Float | Kind::Int => {
                let f = wire::float(v)?.clamp(c.min, c.max);
                if c.kind == Kind::Float {
                    Arg::Float(f)
                } else {
                    Arg::Int(f.round() as i32)
                }
            }
        };
        self.send(addr, vec![arg])
    }
}
