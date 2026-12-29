//! The runtime thread. It owns the engine and answers panel requests in order.
use super::{Focus, UiEvent, sign_in::SignInWindow, window::theme};
use crate::startup;
use serde::Serialize;
use serde_json::{Value, json};
use std::{
    env,
    path::PathBuf,
    process::{Child, Command},
    sync::mpsc::{self, RecvTimeoutError, Sender},
    thread,
    time::{Duration, Instant},
};
use tao::event_loop::EventLoopProxy;
use vrcq::{
    model::{LaunchProfile, Res},
    release::windows::uninstaller,
    runtime::{Runtime, SignIn},
};
use windows_sys::Win32::{
    Media::{timeBeginPeriod, timeEndPeriod},
    UI::Input::KeyboardAndMouse::GetAsyncKeyState,
};

/// Waits normally end on a 15.6 ms grid, which shows as stutter in the camera.
struct FineTimer;
impl FineTimer {
    fn start() -> Self {
        unsafe { timeBeginPeriod(1) };
        Self
    }
}
impl Drop for FineTimer {
    fn drop(&mut self) {
        unsafe { timeEndPeriod(1) };
    }
}

pub(super) enum Request {
    Run(u64, Value, EventLoopProxy<UiEvent>),
    Install(u64, Child, EventLoopProxy<UiEvent>),
    SignIn(SignIn),
    Shutdown,
}

// Keep IPC in order on the runtime worker. A request wakes the worker even
// while OSC is off. Check the sampling deadline between consecutive requests.
pub(super) struct Worker {
    pub requests: Sender<Request>,
    handle: Option<thread::JoinHandle<()>>,
}
impl Worker {
    pub fn start(mut rt: Runtime, slot: u16, root: PathBuf) -> Self {
        let (requests, rx) = mpsc::channel();
        let reports = requests.clone();
        let handle = thread::spawn(move || {
            let mut focus = Focus::default();
            let mut next = Instant::now();
            let installed = uninstaller().is_some();
            let mut sign_in: Option<SignInWindow> = None;
            let mut fine_timer = None;
            loop {
                if !rt.signing_in() {
                    sign_in = None;
                }
                if Instant::now() >= next {
                    rt.tick();
                    let e = &mut rt.engine;
                    let delay = if e.needs_keys() {
                        let foreground = focus.game()
                            && startup::clients::selected(focus.pid, e.active_profile());
                        e.sample(foreground, |k| unsafe { GetAsyncKeyState(k as i32) < 0 });
                        8
                    } else if e.moving_viewpoint() {
                        8
                    } else if e.wants_osc() {
                        16
                    } else {
                        100
                    };
                    if !e.moving_viewpoint() {
                        fine_timer = None;
                    } else if fine_timer.is_none() {
                        fine_timer = Some(FineTimer::start());
                    }
                    next = Instant::now() + Duration::from_millis(delay);
                }
                match rx.recv_timeout(next.saturating_duration_since(Instant::now())) {
                    Ok(Request::Run(id, req, proxy)) => {
                        let op = req["op"].as_str().unwrap_or_default();
                        let mut result = work(&mut rt, op, &req, slot);
                        if op == "state" && result["data"].is_object() {
                            result["data"]["installed"] = json!(installed);
                        }
                        let done = result.get("error").is_none();
                        let leaving = op == "uninstall" && done;
                        if matches!(op, "linkCloud" | "openCloud") && done && rt.signing_in() {
                            if let Some(page) = &sign_in {
                                page.show();
                            } else {
                                let theme = theme(rt.engine.appearance().theme);
                                match SignInWindow::open(root.clone(), theme, reports.clone()) {
                                    Ok(page) => sign_in = Some(page),
                                    Err(_) => rt.sign_in(SignIn::Failed),
                                }
                            }
                        }
                        let appearance = (matches!(op, "appearance" | "settings") && done)
                            .then(|| rt.engine.appearance());
                        let _ = proxy.send_event(UiEvent::Reply {
                            id,
                            result,
                            state: op == "state",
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
                    Ok(Request::SignIn(event)) => rt.sign_in(event),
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
    Command::new(uninstaller().ok_or("start")?)
        .arg("/CONFIRMED")
        // A working directory inside the folder would keep it from being removed.
        .current_dir(env::temp_dir())
        .spawn()
        .map(|_| ())
        .map_err(|_| "start")
}

// Explorer cannot see the private folder that Windows gives a package in place
// of AppData, so ask for the file's actual location.
fn real_path(path: &str) -> PathBuf {
    if !crate::package::packaged() {
        return path.into();
    }
    std::fs::canonicalize(path)
        .ok()
        .and_then(|p| Some(p.to_str()?.strip_prefix(r"\\?\")?.into()))
        .unwrap_or_else(|| path.into())
}

/// The reply format shared with `Runtime::request`.
fn answer<T: Serialize, E: Serialize>(result: Result<T, E>) -> Value {
    match result {
        Ok(data) => json!({"data":data}),
        Err(error) => json!({"error":error}),
    }
}

fn profile<'a>(rt: &'a Runtime, request: &Value) -> Res<&'a LaunchProfile> {
    rt.engine
        .launch_profiles()
        .iter()
        .find(|p| request["profile"].as_u64() == Some(u64::from(p.id)))
        .ok_or_else(|| "Unknown VRChat profile".into())
}

fn open_window(profile: &LaunchProfile, slot: u16) -> Res<()> {
    env::current_exe()
        .and_then(|exe| {
            Command::new(exe)
                .arg(format!("--new-window={}", profile.id))
                .arg(slot.to_string())
                .spawn()
        })
        .map(|_| ())
        .map_err(|e| e.to_string())
}

fn set_startup(rt: &mut Runtime, request: &Value) -> Res<Value> {
    let targets = startup::enabled();
    rt.engine.startup = targets.vrchat;
    rt.engine.unity_startup = targets.unity;
    rt.engine.set_startup(request, |vrchat, unity| {
        startup::set_enabled(startup::Targets { vrchat, unity })
    })
}

// Requests that need Windows are answered or completed here. The portable
// runtime handles the rest.
fn work(rt: &mut Runtime, op: &str, request: &Value, slot: u16) -> Value {
    match op {
        "launchVrchat" => return answer(profile(rt, request).and_then(startup::clients::launch)),
        "newWindow" => return answer(profile(rt, request).and_then(|p| open_window(p, slot))),
        "uninstall" => return answer(uninstall(rt)),
        "startup" => return answer(set_startup(rt, request)),
        _ => (),
    }
    let mut result = rt.request(request);
    match op {
        "settings" if request.get("launchProfiles").is_some() => {
            startup::clients::configure(rt.engine.launch_profiles());
        }
        "state" if result["data"].is_object() => {
            let (running, starting) = startup::clients::status();
            result["data"]["runningProfiles"] = json!(running);
            result["data"]["startingProfiles"] = json!(starting);
            result["data"]["windowSlot"] = json!(slot);
            result["data"]["packaged"] = json!(crate::package::packaged());
        }
        "export" => {
            if let Some(path) = result["data"].as_str().map(real_path)
                && let Some(dir) = path.parent()
            {
                result["data"] = json!(path);
                let _ = Command::new("explorer.exe").arg(dir).spawn();
            }
        }
        _ => (),
    }
    result
}
