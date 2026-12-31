//! Requests from the panel. MCP calls reach the same operations through `remote`.
use super::*;
use crate::pose::clip::Clip;
use base64::{Engine as _, engine::general_purpose::STANDARD};

impl Engine {
    pub fn set_startup(
        &mut self,
        request: &Value,
        register: impl FnOnce(bool, bool) -> Res<()>,
    ) -> Res<Value> {
        let hidden = match request["mode"].as_str() {
            Some("off") => None,
            Some("ui") => Some(false),
            Some("background") => Some(true),
            _ => return Err("Expected a startup mode".into()),
        };
        let (mut game, mut editor) = (self.startup, self.unity_startup);
        let mut config = self.config.clone();
        match request["target"].as_str() {
            Some("unity") => {
                editor = hidden.is_some();
                if let Some(value) = hidden {
                    config.unity_startup_headless = Some(value);
                }
            }
            Some("vrchat") => {
                game = hidden.is_some();
                if let Some(value) = hidden {
                    // Preserve the previous shared setting for Unity on first edit.
                    config.unity_startup_headless = Some(self.unity_startup_headless());
                    config.startup_headless = value;
                }
            }
            _ => return Err("Expected a startup target".into()),
        }
        // A display preference alone must not restart the watcher or stop OSC.
        let changed = config.startup_headless != self.config.startup_headless
            || config.unity_startup_headless != self.config.unity_startup_headless;
        if changed {
            config.save(&self.root)?;
        }
        if (game, editor) != (self.startup, self.unity_startup)
            && let Err(error) = register(game, editor)
        {
            if changed {
                self.config.save(&self.root)?;
            }
            return Err(error);
        }
        self.config = config;
        self.startup = game;
        self.unity_startup = editor;
        Ok(Value::Null)
    }

    // Save a preference without releasing held inputs or reselecting controls.
    pub(super) fn prefer(&mut self, edit: impl FnOnce(&mut Config)) -> Res<()> {
        let mut config = self.config.clone();
        edit(&mut config);
        config.save(&self.root)?;
        self.config = config;
        Ok(())
    }

    /// Like `prefer`, for an edit that can be invalid.
    fn prefer_checked(&mut self, edit: impl FnOnce(&mut Config) -> Res<()>) -> Res<()> {
        let mut config = self.config.clone();
        edit(&mut config)?;
        self.prefer(|current| *current = config)
    }

    fn configure(&mut self, c: Config) -> Res<()> {
        if c.port != 0 && c.port == self.receive {
            return Err("Send and receive ports must differ".into());
        }
        c.save(&self.root)?;
        self.release(false);
        if self.config.port != c.port {
            self.stop();
        }
        let reload =
            self.config.presets != c.presets || self.config.active_profile != c.active_profile;
        self.config = c;
        if reload {
            self.sync();
        } else {
            self.choose();
        }
        Ok(())
    }

    fn reconfigure(&mut self, edit: impl FnOnce(&mut Config) -> Res<()>) -> Res<()> {
        let mut config = self.config.clone();
        edit(&mut config)?;
        self.configure(config)
    }

    pub fn dispatch(&mut self, v: &Value) -> Res<Value> {
        let op = v["op"].as_str().ok_or("Missing operation")?;
        let value = &v["value"];
        let flag = || value.as_bool().ok_or("Expected on/off");
        let index = || {
            v["index"]
                .as_u64()
                .map(|i| i as usize)
                .ok_or("Missing index")
        };
        let name = || v["name"].as_str().ok_or("Missing name");
        match op {
            "state" => {
                self.ui_last = Instant::now();
                let mut state = self.snapshot(v["monitor"] == true);
                if v["camera"] == true {
                    state["camera"] = crate::mcp::Tools::camera_controls(&self.access);
                }
                if v["expressions"] == true {
                    self.expression_state(&mut state, &v["knownExpressionIcons"]);
                }
                if v["shapeKeys"] == true {
                    state["shapeKeys"] = Value::Array(self.shape_state());
                }
                if v["objects"] == true {
                    state["objects"] = Value::Array(self.object_state());
                }
                return Ok(state);
            }
            "appearance" => {
                // Visual changes must not release held inputs or interrupt a shot.
                let mut next = self.appearance();
                next.set(v["key"].as_str().unwrap_or_default(), value)?;
                if next != self.config.appearance {
                    self.prefer(|config| config.appearance = next)?;
                }
            }
            "pause" => {
                self.release(false);
                self.paused = flag()?;
            }
            "profile" => self.switch_profile(name()?, flag()?)?,
            "streamOutput" => self.set_stream_output(flag()?)?,
            "pauseGimmicksWithCamera" => {
                let enabled = flag()?;
                if enabled != self.config.pause_gimmicks_with_camera {
                    self.prefer(|config| config.pause_gimmicks_with_camera = enabled)?;
                    if self.camera_pauses_gimmicks() {
                        self.release_gimmicks();
                    }
                }
            }
            "cameraPreview" => {
                let preview = parse(value)?;
                if self.config.camera_preview != preview {
                    self.prefer(|config| config.camera_preview = preview)?;
                }
            }
            "cameraHandles" => {
                let handles = parse(value)?;
                if self.config.camera_handles != handles {
                    self.prefer(|config| config.camera_handles = handles)?;
                }
            }
            "poseKey" => {
                let key: PoseKey = parse(value)?;
                self.prefer_checked(|config| config.bind_pose(key))?;
            }
            "poseFigure" => {
                let figure = parse(value)?;
                if self.config.pose_figure != figure {
                    self.prefer(|config| config.pose_figure = figure)?;
                }
            }
            "poseHidden" => {
                let hidden = parse(value)?;
                if self.config.pose_hidden != hidden {
                    self.prefer_checked(|config| {
                        config.pose_hidden = hidden;
                        Ok(())
                    })?;
                }
            }
            "sidebar" => {
                let sidebar = parse(value)?;
                if self.config.sidebar != sidebar {
                    self.prefer(|config| config.sidebar = sidebar)?;
                }
            }
            "pageWindow" => {
                let page = v["page"].as_str().ok_or("Missing page")?.to_owned();
                let open = v["open"].as_bool().ok_or("Expected on/off")?;
                if self.config.page_windows.contains(&page) != open {
                    if page == "expressions" {
                        self.close_menu();
                    }
                    self.prefer(|config| {
                        config.page_windows.retain(|name| *name != page);
                        if open {
                            config.page_windows.push(page);
                        }
                    })?;
                }
            }
            "windowPlace" => {
                let page = v["page"].as_str().ok_or("Missing page")?.to_owned();
                let place = parse(value)?;
                if self.config.window_places.get(&page) != Some(&place) {
                    self.prefer(|config| {
                        config.window_places.insert(page, place);
                    })?;
                }
            }
            "statusPresets" => {
                let presets = parse(value)?;
                self.prefer(|config| config.status_presets = presets)?;
            }
            "refresh" => {
                self.sync();
                self.refresh = true;
            }
            "blur" => self.release_ui(),
            "startup" if self.simulation => return self.set_startup(v, |_, _| Ok(())),
            "stopStudio" => self.stop_studio(),
            "camera" => return self.camera_command(name()?, &v["args"]),
            "posePreview" => return self.pose_preview(v),
            "poseImport" => {
                let data = v["data"].as_str().ok_or("Missing file")?;
                let bytes = STANDARD.decode(data).map_err(|e| e.to_string())?;
                return Clip::read(name()?, &bytes).map(|clip| json!(clip));
            }
            "poseExport" => {
                return Clip::parse(&v["clip"])?.export(
                    &self.root,
                    v["name"].as_str().unwrap_or_default(),
                    v["format"].as_str().unwrap_or("vrma"),
                );
            }
            "poseStart" => return self.begin_pose(v, pose::Owner::Panel),
            "posePlay" => return self.play_pose(v),
            "poseDraft" => match v.get("value") {
                Some(draft) => self.pose_draft = draft.clone(),
                None => return Ok(self.pose_draft.take()),
            },
            "poseClips" => return Ok(Clip::list(&self.root)),
            "poseClip" => return Ok(json!(Clip::named(&self.root, name()?)?)),
            "poseUpdate" => return self.pose_update(v),
            "poseShift" => return self.shift_pose(v),
            "poseStop" if v.get("emote").is_some() => {
                self.reset_emote(parse(&v["generation"])?, parse(&v["emote"])?)?
            }
            "poseStop" => self.stop_pose(),
            "cameraFlight" => return self.camera_flight(v),
            "cameraMove" => return self.move_viewpoint(v),
            "photoTimer" => return self.photo_timer(value),
            "clear" => self.log.clear(),
            "expression" => self.expression(v)?,
            "shapeKey" => self.shape_key(v, index()?)?,
            "object" => self.object(v, index()?, flag()?)?,
            "closeExpressions" => self.close_menu(),
            "touch" | "toggle" => self.touch(v)?,
            "button" => {
                let n = name()?;
                if !BUTTONS.contains(&n) {
                    return Err("Unknown button".into());
                }
                self.panel_button(n, flag()?)?;
            }
            "axis" => self.panel_axis(name()?, value)?,
            "direct" | "gazeMode"
                if v.get("generation").is_some()
                    && v["generation"].as_u64() != Some(self.generation) =>
            {
                return Err("Controls changed".into());
            }
            "direct" if self.pose_busy(name()?) => return Err("Stop pose output first".into()),
            "direct" if self.switched_off(name()?) => {
                return Err("This profile is off".into());
            }
            "direct" => self.send_direct(
                name()?,
                wire::direct(name()?, value.as_array().ok_or("Expected arguments")?)?,
            )?,
            "gazeMode" => self.switch_gaze(flag()?)?,
            "gazeReset" => self.reset_gaze(),
            "typing" => {
                self.take_over("/chatbox/typing");
                self.set_held(
                    "/chatbox/typing",
                    Arg::Bool(true),
                    Arg::Bool(false),
                    flag()?,
                )?;
            }
            "chat" => self.chat(v)?,
            "shortcuts" => {
                return Ok(json!(self.config.shortcuts(&self.unity, &self.catalog)));
            }
            "setShortcuts" => {
                let mut next = self.config.clone();
                next.set_shortcuts(value, &self.unity, &self.catalog)?;
                if self.config.key_overrides != next.key_overrides {
                    self.configure(next)?;
                }
            }
            "import" => self.reconfigure(|c| import(c, v))?,
            "mode" => {
                let i = index()?;
                self.reconfigure(|c| {
                    c.library.get_mut(i).ok_or("Missing entry")?.mode = parse(value)?;
                    Ok(())
                })?;
            }
            "delete" => {
                let i = index()?;
                self.reconfigure(|c| {
                    if i >= c.library.len() {
                        return Err("Missing entry".into());
                    }
                    c.library.remove(i);
                    Ok(())
                })?;
            }
            "settings" => self.reconfigure(|c| apply_settings(c, v))?,
            "export" => return self.export(index()?),
            _ => return Err("Unknown operation".into()),
        }
        Ok(Value::Null)
    }

    fn panel_axis(&mut self, name: &str, value: &Value) -> Res<()> {
        if !AXES.contains(&name) {
            return Err("Unknown axis".into());
        }
        let path = format!("/input/{name}");
        if self.flight_axis(&path) {
            return Err("Axis is in use by the camera".into());
        }
        self.ui_last = Instant::now();
        let value = wire::float(value)?.clamp(-1., 1.);
        self.take_over(&path);
        if name == "Horizontal" {
            self.stop_step();
        }
        self.set_held(&path, Arg::Float(value), Arg::Float(0.), value != 0.)
    }

    fn touch(&mut self, v: &Value) -> Res<()> {
        let toggle = v["op"] == "toggle";
        let value = &v["value"];
        if self.camera_pauses_gimmicks() {
            // A release can arrive after the camera has cleared a panel hold.
            if !toggle && value == false {
                return Ok(());
            }
            return Err("Gimmicks are paused while the camera is open".into());
        }
        if v["generation"].as_u64() != Some(self.generation) {
            return Err("Controls changed".into());
        }
        self.ui_last = Instant::now();
        let i = v["index"].as_u64().ok_or("Missing index")? as usize;
        let active = self.active.get(i).ok_or("Select a control")?;
        let address = active.control.address.clone();
        if !toggle {
            self.take_over(&address);
            return self.operate(i, value);
        }
        if !active.armed || active.control.kind != Kind::Toggle {
            return Err("Toggle unavailable".into());
        }
        let target = value.as_bool().ok_or("Expected on/off")?;
        self.take_over(&address);
        self.send(&address, vec![Arg::Bool(target)])
    }

    fn chat(&mut self, v: &Value) -> Res<()> {
        let s = v["value"].as_str().ok_or("Expected text")?;
        if s.trim().is_empty() || s.encode_utf16().count() > 144 || s.contains('\0') {
            return Err("Use 1–144 characters".into());
        }
        if self
            .chat_last
            .is_some_and(|t| t.elapsed() < Duration::from_millis(1500))
        {
            return Err("Please wait 1.5s".into());
        }
        self.send(
            "/chatbox/input",
            vec![
                Arg::String(s.to_owned()),
                Arg::Bool(v["immediate"] == true),
                Arg::Bool(v["sound"] == true),
            ],
        )?;
        self.chat_last = Some(Instant::now());
        Ok(())
    }

    fn export(&self, index: usize) -> Res<Value> {
        let entry = self.config.library.get(index).ok_or("Missing entry")?;
        let dest = self.root.join("Exports");
        let file = format!(
            "VRCQ-{}.vrcq.json",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis()
        );
        write_json(&dest, &file, &entry.manifest, MAX_FILE)?;
        Ok(json!(dest.join(file)))
    }
}

fn parse<T: serde::de::DeserializeOwned>(value: &Value) -> Res<T> {
    serde_json::from_value(value.clone()).map_err(|e| e.to_string())
}

fn import(c: &mut Config, v: &Value) -> Res<()> {
    let manifest: Manifest = parse(&v["value"])?;
    manifest.check()?;
    if let Some(i) = v["index"].as_u64() {
        c.library
            .get_mut(i as usize)
            .ok_or("Missing entry")?
            .manifest = manifest;
    } else {
        if c.library.iter().any(|e| e.manifest == manifest) {
            return Err("Already registered".into());
        }
        c.library.push(Entry {
            manifest,
            mode: Mode::Auto,
        });
    }
    Ok(())
}

/// Apply only the settings present in the request.
fn apply_settings(c: &mut Config, v: &Value) -> Res<()> {
    if let Some(profiles) = v.get("launchProfiles") {
        let osc = c.osc;
        c.set_profiles(parse(profiles)?)?;
        // Naming the next profile makes the switch deliberate.
        c.osc |= osc && v.get("activeProfile").is_some();
    }
    if let Some(id) = v.get("activeProfile") {
        c.activate(parse(id)?)?;
    }
    for (key, setting) in [
        ("osc", &mut c.osc),
        ("hotReload", &mut c.hot_reload),
        ("mcp", &mut c.mcp),
        ("input", &mut c.input),
        ("presets", &mut c.presets),
        ("startupHeadless", &mut c.startup_headless),
    ] {
        if let Some(on) = v[key].as_bool() {
            *setting = on;
        }
    }
    for (key, port, error) in [
        ("mcpPort", &mut c.mcp_port, "Invalid MCP port"),
        ("port", &mut c.port, "Invalid port"),
    ] {
        if !v[key].is_null() {
            *port = v[key]
                .as_u64()
                .and_then(|i| u16::try_from(i).ok())
                .ok_or(error)?;
        }
    }
    if let Some(key) = v.get("focusKey") {
        c.focus_key = key.as_str().ok_or("Invalid window shortcut")?.to_owned();
    }
    if let Some(locale) = v["locale"].as_str() {
        c.locale = locale.into();
    }
    Ok(())
}
