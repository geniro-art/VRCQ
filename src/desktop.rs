use crate::{
    startup,
    update::{self, Outcome},
};
use serde_json::{Value, json};
use std::{
    env,
    sync::mpsc::{self, RecvTimeoutError, Sender},
    thread,
    time::{Duration, Instant},
};
use tao::{
    dpi::LogicalSize,
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy},
    platform::windows::WindowExtWindows,
    window::{Icon, ResizeDirection, Theme, Window, WindowBuilder},
};
use vrcq::{
    model::{Appearance, Effect, Res, ThemeMode},
    runtime::{self, Runtime},
};
use windows_sys::{
    Win32::{
        Foundation::CloseHandle,
        System::Threading::{
            OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
        },
        UI::{
            Input::KeyboardAndMouse::GetAsyncKeyState,
            WindowsAndMessaging::{
                GetForegroundWindow, GetWindowThreadProcessId, MB_ICONERROR, MessageBoxW,
            },
        },
    },
    core::w,
};
use wry::{NewWindowResponse, WebContext, WebViewBuilder};

pub fn error(text: &str) {
    let wide: Vec<u16> = text.encode_utf16().chain([0]).collect();
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            wide.as_ptr(),
            w!("VRCQ"),
            MB_ICONERROR,
        );
    }
}

#[derive(Default)]
struct Focus {
    window: usize,
    pid: u32,
    game: bool,
}
impl Focus {
    // Only query the filename when the foreground process changes. No title,
    // typed text, or system-wide keyboard hooks are used.
    fn game(&mut self) -> bool {
        unsafe {
            let w = GetForegroundWindow();
            let mut pid = 0;
            GetWindowThreadProcessId(w, &mut pid);
            if self.window == w as usize && self.pid == pid {
                return self.game;
            }
            self.window = w as usize;
            self.pid = pid;
            self.game = false;
            let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if !process.is_null() {
                let mut name = [0u16; 1024];
                let mut length = name.len() as u32;
                if QueryFullProcessImageNameW(process, 0, name.as_mut_ptr(), &mut length) != 0 {
                    self.game = String::from_utf16_lossy(&name[..length as usize])
                        .rsplit('\\')
                        .next()
                        .is_some_and(|base| base.eq_ignore_ascii_case("VRChat.exe"));
                }
                CloseHandle(process);
            }
        }
        self.game
    }
}
fn icon() -> Option<Icon> {
    Icon::from_rgba(crate::logo::pixels(), 64, 64).ok()
}
fn theme(mode: ThemeMode) -> Option<Theme> {
    match mode {
        ThemeMode::System => None,
        ThemeMode::Light => Some(Theme::Light),
        ThemeMode::Dark => Some(Theme::Dark),
    }
}

// Older Windows releases can refuse the backdrop. In that case the WebView
// draws the same opaque background as the browser preview.
fn backdrop(window: &Window, effect: Effect) -> bool {
    use windows_sys::Win32::{Graphics::Dwm::*, UI::Controls::MARGINS};
    let material = match effect {
        Effect::Glass | Effect::LiquidGlass => DWMSBT_TRANSIENTWINDOW,
        Effect::Mica => DWMSBT_MAINWINDOW,
        _ => DWMSBT_NONE,
    };
    let hwnd = window.hwnd() as _;
    let enabled = material != DWMSBT_NONE;
    let margins = MARGINS {
        cxLeftWidth: if enabled { -1 } else { 0 },
        ..Default::default()
    };
    // Both calls synchronously read stack values on the window's UI thread.
    let applied = unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_SYSTEMBACKDROP_TYPE as u32,
            std::ptr::from_ref(&material).cast(),
            size_of_val(&material) as u32,
        ) >= 0
            && DwmExtendFrameIntoClientArea(hwnd, &margins) >= 0
    };
    effect == Effect::Transparent || (enabled && applied)
}

// Keep window operations on the UI thread, outside the OSC worker lock.
fn window_action(window: &Window, action: &str, flow: &mut ControlFlow) -> Res<()> {
    match action {
        "pin" => window.set_always_on_top(!window.is_always_on_top()),
        "minimize" => window.set_minimized(true),
        "maximize" => window.set_maximized(!window.is_maximized()),
        "close" => *flow = ControlFlow::Exit,
        "drag" => window.drag_window().map_err(|e| e.to_string())?,
        // The WebView covers the top edge. Tao keeps the other resize borders.
        "nw" | "n" | "ne" if !window.is_maximized() => {
            let direction = match action {
                "nw" => ResizeDirection::NorthWest,
                "ne" => ResizeDirection::NorthEast,
                _ => ResizeDirection::North,
            };
            window
                .drag_resize_window(direction)
                .map_err(|e| e.to_string())?;
        }
        _ => return Err("Unknown window action".into()),
    }
    Ok(())
}

enum UiEvent {
    Update(u64, Result<Outcome, &'static str>),
    Restart,
    Window(u64, String),
    Script(String),
    Reply {
        id: u64,
        result: Value,
        state: bool,
        appearance: Option<Appearance>,
        unity: bool,
    },
}

// Serialize large previews on the frame worker, before crossing the UI queue.
fn frame_reply(id: u64, frame: Option<String>) -> UiEvent {
    use std::fmt::Write;
    let mut script = String::with_capacity(frame.as_ref().map_or(0, String::len) + 80);
    let image = frame.map(Value::String).unwrap_or_default();
    write!(
        script,
        "window.receive?.({id},{{\"data\":{{\"image\":{image}}}}})"
    )
    .unwrap();
    UiEvent::Script(script)
}

enum Request {
    Run(u64, Value, EventLoopProxy<UiEvent>),
    Install(u64, std::process::Child, EventLoopProxy<UiEvent>),
    Shutdown,
}

// Keep IPC in order on the runtime worker. A request wakes the worker even
// while OSC is off. Check the sampling deadline between consecutive requests.
struct Worker {
    requests: Sender<Request>,
    handle: Option<thread::JoinHandle<()>>,
}
impl Worker {
    fn start(mut rt: Runtime) -> Self {
        let (requests, rx) = mpsc::channel();
        let handle = thread::spawn(move || {
            let mut focus = Focus::default();
            let mut next = Instant::now();
            loop {
                if Instant::now() >= next {
                    rt.tick();
                    let e = &mut rt.engine;
                    let delay = if e.needs_keys() {
                        e.sample(focus.game(), |k| unsafe { GetAsyncKeyState(k as i32) < 0 });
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
                        let result = work(&mut rt, &req);
                        let appearance = (req["op"] == "appearance"
                            && result.get("error").is_none())
                        .then(|| rt.engine.appearance());
                        let _ = proxy.send_event(UiEvent::Reply {
                            id,
                            result,
                            state: req["op"] == "state",
                            appearance,
                            unity: rt.engine.unity_startup,
                        });
                    }
                    Ok(Request::Install(id, mut setup, proxy)) => {
                        // Do not interrupt a shot started while the installer downloaded.
                        if rt.engine.shot_in_progress() {
                            let _ = setup.kill();
                            let _ = proxy.send_event(UiEvent::Update(id, Err("shooting")));
                        } else {
                            let _ = proxy.send_event(UiEvent::Restart);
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

    fn shutdown(&mut self) {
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

fn work(rt: &mut Runtime, request: &Value) -> Value {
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
    let result = rt.request(request);
    if request["op"] == "export"
        && let Some(path) = result["data"].as_str()
        && let Some(dir) = std::path::Path::new(path).parent()
    {
        let _ = std::process::Command::new("explorer.exe").arg(dir).spawn();
    }
    result
}
pub fn run() -> Res<()> {
    let arg = env::args_os().nth(1);
    let arg = arg.as_deref().and_then(|s| s.to_str());
    if matches!(arg, Some("--watch" | "--watch-unity" | "--watch-both")) {
        startup::watch();
        return Ok(());
    }
    let close_with_game = arg == Some("--linked");
    let linked = close_with_game || arg == Some("--unity-linked");
    if !startup::claim(linked) {
        return Ok(());
    }
    let root =
        std::path::PathBuf::from(env::var_os("LOCALAPPDATA").ok_or("LOCALAPPDATA unavailable")?)
            .join("VRCQ");
    let mut rt = Runtime::new(root.clone(), false)?;
    rt.locate_vrchat = Some(startup::vrchat_query_port);
    if arg == Some("--enable-mcp") {
        rt.engine.dispatch(&json!({"op":"settings","mcp":true}))?;
    }
    let targets = startup::enabled();
    rt.engine.startup = targets.vrchat;
    rt.engine.unity_startup = targets.unity;
    let headless = match arg {
        Some("--linked") => rt.engine.startup_headless(),
        Some("--unity-linked") => rt.engine.unity_startup_headless(),
        _ => false,
    };
    let mut appearance = rt.engine.appearance();
    let mut worker = Worker::start(rt);
    if headless {
        // Wait on the existing single-instance event before creating any UI.
        while !startup::wait_for_show(2000) {
            if close_with_game && startup::game_closed(targets.unity) {
                return Ok(());
            }
        }
    }
    let event_loop = EventLoopBuilder::<UiEvent>::with_user_event().build();
    // Keep the control deck at its original size below the WebView title bar.
    const TITLEBAR_HEIGHT: f64 = 32.;
    let window = WindowBuilder::new()
        .with_title("VRCQ")
        .with_theme(theme(appearance.theme))
        .with_transparent(true)
        .with_decorations(false)
        .with_visible(false)
        .with_window_icon(icon())
        .with_min_inner_size(LogicalSize::new(590., 480. + TITLEBAR_HEIGHT))
        .with_inner_size(LogicalSize::new(840., 580. + TITLEBAR_HEIGHT))
        .build(&event_loop)
        .map_err(|e| e.to_string())?;
    let mut native_backdrop = backdrop(&window, appearance.effects);
    let proxy = event_loop.create_proxy();
    // GPU readback must never stall OSC, the timeline or the WebView.
    let frames = crate::camera_frame::start({
        let proxy = proxy.clone();
        move |id, frame| {
            let _ = proxy.send_event(frame_reply(id, frame));
        }
    })?;
    let requests = worker.requests.clone();
    let update_root = root.clone();
    let update_proxy = proxy.clone();
    let updating = std::cell::Cell::new(false);
    let update_busy = std::rc::Rc::new(updating);
    let pending = update_busy.clone();
    let mut unity = targets.unity;
    let mut context = WebContext::new(Some(root.join("View")));
    // WebView2 navigates to the embedded document once, using a data URI.
    let loaded = std::cell::Cell::new(false);
    let web = WebViewBuilder::new_with_web_context(&mut context)
        .with_transparent(true)
        .with_html(runtime::document())
        .with_navigation_handler(move |uri| {
            uri.starts_with("data:text/html;charset=utf-8;base64,") && !loaded.replace(true)
        })
        .with_new_window_req_handler(|_, _| NewWindowResponse::Deny)
        .with_ipc_handler(move |msg| {
            if msg.body().len() <= 1024 * 1024
                && let Ok(req) = serde_json::from_str::<Value>(msg.body())
                && let Some(id) = req["id"].as_u64()
            {
                if req["op"] == "update" {
                    if pending.replace(true) {
                        let _ = proxy.send_event(UiEvent::Script(format!(
                            r#"window.receive?.({id},{{"error":"busy"}})"#
                        )));
                        return;
                    }
                    let root = update_root.clone();
                    let reply = proxy.clone();
                    let task = thread::Builder::new()
                        .name("vrcq-update".into())
                        .spawn(move || {
                            let result = update::run(&root, req["version"].as_str());
                            let _ = reply.send_event(UiEvent::Update(id, result));
                        });
                    if task.is_err() {
                        let _ = proxy.send_event(UiEvent::Update(id, Err("start")));
                    }
                } else if req["op"] == "cameraFrame" {
                    if frames.send((id, req["active"] == true)).is_err() {
                        let _ = proxy.send_event(frame_reply(id, None));
                    }
                } else if req["op"] == "window" {
                    let action = req["action"].as_str().unwrap_or_default().to_owned();
                    let _ = proxy.send_event(UiEvent::Window(id, action));
                } else {
                    let _ = requests.send(Request::Run(id, req, proxy.clone()));
                }
            }
        })
        .build(&window)
        .map_err(|e| format!("WebView2: {e}"))?;
    if linked && !headless {
        window.set_minimized(true)
    }
    window.set_visible(true);
    if headless {
        // This window was explicitly requested by a second, manual launch.
        window.set_focus();
    }
    let mut last_check = Instant::now();
    let mut last_game = Instant::now();
    event_loop.run(move |event, _, flow| {
        *flow = ControlFlow::WaitUntil(last_check + Duration::from_millis(400));
        match event {
            Event::UserEvent(UiEvent::Restart) => *flow = ControlFlow::Exit,
            Event::UserEvent(UiEvent::Update(id, result)) => {
                let reply = match result {
                    Ok(Outcome::Checked(version, portable)) => {
                        json!({"data":{"version":version,"portable":portable}})
                    }
                    Ok(Outcome::Ready(child)) => {
                        let _ =
                            worker
                                .requests
                                .send(Request::Install(id, child, update_proxy.clone()));
                        return;
                    }
                    Err(error) => json!({"error":error}),
                };
                update_busy.set(false);
                let _ = web.evaluate_script(&format!("window.receive?.({id},{reply})"));
            }
            Event::UserEvent(UiEvent::Script(script)) => {
                let _ = web.evaluate_script(&script);
            }
            Event::UserEvent(UiEvent::Window(id, action)) => {
                let result = match window_action(&window, &action, flow) {
                    Ok(()) => json!({"data":null}),
                    Err(e) => json!({"error":e}),
                };
                let _ = web.evaluate_script(&format!("window.receive?.({id},{result})"));
            }
            Event::UserEvent(UiEvent::Reply {
                id,
                mut result,
                state,
                appearance: next,
                unity: watch_unity,
            }) => {
                unity = watch_unity;
                if state && result["data"].is_object() {
                    result["data"]["window"] = json!({
                        "pinned": window.is_always_on_top(),
                        "maximized": window.is_maximized(),
                        "backdrop": native_backdrop,
                    });
                }
                if let Some(next) = next {
                    if appearance.theme != next.theme {
                        window.set_theme(theme(next.theme));
                    }
                    if appearance.effects != next.effects {
                        native_backdrop = backdrop(&window, next.effects);
                    }
                    appearance = next;
                }
                let _ = web.evaluate_script(&format!("window.receive?.({id},{result})"));
            }
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => *flow = ControlFlow::Exit,
            // WebView2 takes focus from the native parent on an in-app
            // click. The document handles actual blur and visibility changes.
            Event::MainEventsCleared if last_check.elapsed() >= Duration::from_millis(400) => {
                last_check = Instant::now();
                if startup::wait_for_show(0) {
                    window.set_minimized(false);
                    window.set_focus()
                }
                if close_with_game && last_game.elapsed() >= Duration::from_secs(2) {
                    last_game = Instant::now();
                    if startup::game_closed(unity) {
                        *flow = ControlFlow::Exit;
                    }
                }
                if !matches!(*flow, ControlFlow::ExitWithCode(_)) {
                    *flow = ControlFlow::WaitUntil(last_check + Duration::from_millis(400));
                }
            }
            Event::LoopDestroyed => worker.shutdown(),
            _ => (),
        }
    })
}
