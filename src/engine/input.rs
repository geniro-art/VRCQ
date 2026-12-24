//! Keyboard and mouse bindings, and the panel controls that share their addresses.
use super::*;

impl Engine {
    pub fn needs_keys(&self) -> bool {
        self.socket.is_some()
            && self.config.input
            && !self.paused
            && !self.camera_pauses_gimmicks()
            && self.connected()
            && self.active.iter().any(|e| {
                e.armed
                    && (!e.control.key.is_empty()
                        || e.bindings
                            .as_ref()
                            .is_some_and(|b| b.keys().any(|k| k.key_code().is_some())))
            })
    }
    pub fn sample(&mut self, foreground: bool, mut pressed: impl FnMut(u16) -> bool) {
        if !foreground || !self.needs_keys() {
            if !self.keys.previous.is_empty() {
                self.release(true)
            }
            return;
        }
        let mut keys = BTreeMap::new();
        for a in self.active.iter().filter(|a| a.armed) {
            if let Some(bindings) = &a.bindings {
                for key in bindings.keys().filter_map(Binding::key_code) {
                    keys.entry(key).or_insert_with(|| pressed(key));
                }
            }
            if let Some(code) = shortcut_code(&a.control.key) {
                keys.entry(code).or_insert_with(|| pressed(code));
            }
        }
        // Do not send e.g. longrun's Q lean during the window change. Require
        // an up sample before allowing the same physical key to fire again.
        if let Some(key) = self.focus_key()
            && keys.get(&key.code) == Some(&true)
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
                    let k = b.key_code()?;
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
            if let Some(k) = shortcut_code(&c.key) {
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
        self.keys.previous = keys;
    }
    // Automatic movement belongs to the foreground keyboard, never to a
    // manifest or the panel. Release our own two outputs on every reset.
    fn send_step(&mut self, out: lean::Output) -> Res<()> {
        if out.axis == 0. && self.lean.sent.axis != 0. {
            self.send(lean::AXIS, vec![Arg::Float(0.)])?;
            self.lean.sent.axis = 0.;
        }
        if out.offset != self.lean.sent.offset {
            self.send(lean::OFFSET, vec![Arg::Float(out.offset)])?;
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
        let p = &self.params;
        let number = |name: &str| p.get(name).and_then(Value::as_f64);
        let yes = |name: &str| p.get(name).is_some_and(|v| v == true || v == 1);
        // Require the new avatar's OSC output, not a local parameter echo.
        // Older avatars and keyboard-only profiles retain the original lean.
        let upright = number("Upright").unwrap_or_default() as f32;
        let ready = self.longrun_enabled
            && self
                .observed
                .get("LR_LeanOffset")
                .is_some_and(Value::is_f64)
            && !self.held.contains_key(lean::AXIS)
            && yes("LR_Battle")
            && yes("Grounded")
            && number("LR_HP").is_some_and(|h| h > 0.)
            && number("VRMode") == Some(0.)
            && upright > 0.445
            && number("VelocityZ").is_some_and(|z| z.abs() < 0.08);
        let Some(speed) = number("VelocityX").filter(|_| ready) else {
            self.stop_step();
            return;
        };
        let aiming = match p.get("LR_Weapon").and_then(Value::as_i64) {
            Some(1) => matches!(number("LR_Motion"), Some(28. | 30.)),
            Some(2) => matches!(
                number("LR_RifleMotion").or_else(|| number("LR_Motion")),
                Some(28. | 30. | 37.)
            ),
            _ => false,
        };
        let physical = |name: &str| self.physical.iter().any(|a| a == name);
        let direction = if aiming {
            i8::from(physical("/avatar/parameters/LR_LeanRight"))
                - i8::from(physical("/avatar/parameters/LR_LeanLeft"))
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
            .update(Instant::now(), direction, speed as f32, upright, manual);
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
        if active.longrun && !self.longrun_enabled {
            return Err("longrun is off".into());
        }
        if active.bindings.is_some() {
            let addr = active.control.address.clone();
            return match v.as_i64() {
                Some(-1) => {
                    self.actions.remove(&addr);
                    self.physical.retain(|p| p != &addr);
                    self.set_held(&addr, Arg::Int(0), Arg::Int(0), false)
                }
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
