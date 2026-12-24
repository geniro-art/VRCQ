//! The runtime thread. It owns the engine and answers panel requests in order.
use super::{Focus, UiEvent};
use crate::startup;
use serde_json::{Value, json};
use std::{
    env,
    sync::mpsc::{self, RecvTimeoutError, Sender},
    thread,
    time::{Duration, Instant},
};
use tao::event_loop::EventLoopProxy;
use vrcq::{release::windows::uninstaller, runtime::Runtime};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;

pub(super) enum Request {
    Run(u64, Value, EventLoopProxy<UiEvent>),
    Install(u64, std::process::Child, EventLoopProxy<UiEvent>),
    Shutdown,
}

// Keep IPC in order on the runtime worker. A request wakes the worker even
// while OSC is off. Check the sampling deadline between consecutive requests.
pub(super) struct Worker {
    pub requests: Sender<Request>,
    handle: Option<thread::JoinHandle<()>>,
}
impl Worker {
    pub fn start(mut rt: Runtime, slot: u16) -> Self {
        let (requests, rx) = mpsc::channel();
        let handle = thread::spawn(move || {
            let mut focus = Focus::default();
            let mut next = Instant::now();
            let installed = uninstaller().is_some();
            loop {
                if Instant::now() >= next {
                    rt.tick();
                    let e = &mut rt.engine;
                    let delay = if e.needs_keys() {
                        let foreground =
                            focus.game() && startup::clients::selected(focus.pid, e.destinations());
                        e.sample(foreground, |k| unsafe { GetAsyncKeyState(k as i32) < 0 });
                        8
                    } else if e.wants_osc() {
                        16
                    } else {
                        100
                    };
                    next = Instant::now() + Duration::from_millis(delay);
                }
                match rx.recv_timeout(next.saturating_duration_since(Instant::now())) {
                    Ok(Request::Run(id, req, proxy)) => {
                        let mut result = work(&mut rt, &req, slot);
                        if req["op"] == "state" && result["data"].is_object() {
                            result["data"]["installed"] = json!(installed);
                        }
                        let leaving = req["op"] == "uninstall" && result.get("error").is_none();
                        let appearance = (req["op"] == "appearance"
                            && result.get("error").is_none())
                        .then(|| rt.engine.appearance());
                        let _ = proxy.send_event(UiEvent::Reply {
                            id,
                            result,
                            state: req["op"] == "state",
                            appearance,
                            unity: rt.engine.unity_startup,
                            focus_key: rt.engine.focus_key(),
                        });
                        if leaving {
                            let _ = proxy.send_event(UiEvent::Exit);
                            break;
                        }
                    }
                    Ok(Request::Install(id, mut setup, proxy)) => {
                        // Do not interrupt a shot started while the installer downloaded.
                        if rt.engine.shot_in_progress() {
                            let _ = setup.kill();
                            let _ = proxy.send_event(UiEvent::Update(id, Err("shooting")));
                        } else {
                            let _ = proxy.send_event(UiEvent::Exit);
                            break;
                        }
                    }
                    Err(RecvTimeoutError::Timeout) => continue,
                    Ok(Request::Shutdown) | Err(RecvTimeoutError::Disconnected) => break,
                }
            }
            rt.tick_shutdown();
        });
        Self {
            requests,
            handle: Some(handle),
        }
    }

    pub fn shutdown(&mut self) {
        if let Some(handle) = self.handle.take() {
            let _ = self.requests.send(Request::Shutdown);
            let _ = handle.join();
        }
    }
}
impl Drop for Worker {
    fn drop(&mut self) {
        self.shutdown();
    }
}

// The page has already asked. The uninstaller waits for this process to exit.
fn uninstall(rt: &Runtime) -> Result<(), &'static str> {
    if rt.engine.shot_in_progress() {
        return Err("shooting");
    }
    std::process::Command::new(uninstaller().ok_or("start")?)
        .arg("/CONFIRMED")
        // A working directory inside the folder would keep it from being removed.
        .current_dir(env::temp_dir())
        .spawn()
        .map(|_| ())
        .map_err(|_| "start")
}

fn work(rt: &mut Runtime, request: &Value, slot: u16) -> Value {
    if matches!(request["op"].as_str(), Some("launchVrchat" | "newWindow")) {
        let Some(profile) = rt
            .engine
            .launch_profiles()
            .iter()
            .find(|p| request["profile"].as_u64() == Some(u64::from(p.id)))
        else {
            return json!({"error":"Unknown VRChat profile"});
        };
        let result = if request["op"] == "launchVrchat" {
            startup::clients::launch(profile)
        } else {
            env::current_exe()
                .and_then(|exe| {
                    std::process::Command::new(exe)
                        .arg(format!("--new-window={}", profile.id))
                        .arg(slot.to_string())
                        .spawn()
                })
                .map(|_| ())
                .map_err(|e| e.to_string())
        };
        return match result {
            Ok(()) => json!({"data":null}),
            Err(error) => json!({"error":error}),
        };
    }
    if request["op"] == "uninstall" {
        return match uninstall(rt) {
            Ok(()) => json!({"data":null}),
            Err(error) => json!({"error":error}),
        };
    }
    if request["op"] == "startup" {
        let targets = startup::enabled();
        rt.engine.startup = targets.vrchat;
        rt.engine.unity_startup = targets.unity;
        return match rt.engine.set_startup(request, |vrchat, unity| {
            startup::set_enabled(startup::Targets { vrchat, unity })
        }) {
            Ok(value) => json!({"data":value}),
            Err(error) => json!({"error":error}),
        };
    }
    let mut result = rt.request(request);
    if request["op"] == "settings" && request.get("launchProfiles").is_some() {
        startup::clients::configure(rt.engine.launch_profiles());
    }
    if request["op"] == "state" && result["data"].is_object() {
        let (running, starting) = startup::clients::status();
        result["data"]["runningProfiles"] = json!(running);
        result["data"]["startingProfiles"] = json!(starting);
        result["data"]["windowSlot"] = json!(slot);
    }
    if request["op"] == "export"
        && let Some(path) = result["data"].as_str()
        && let Some(dir) = std::path::Path::new(path).parent()
    {
        let _ = std::process::Command::new("explorer.exe").arg(dir).spawn();
    }
    result
}
