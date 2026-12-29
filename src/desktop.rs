mod focus;
mod foreground;
mod sign_in;
mod window;
mod worker;
use crate::{
    package, startup,
    update::{self, Outcome},
};
use foreground::Focus;
use serde_json::{Value, json};
use std::{
    cell::{Cell, RefCell},
    env,
    path::{Path, PathBuf},
    rc::Rc,
    sync::mpsc::Sender,
    thread,
    time::{Duration, Instant},
};
use tao::{
    dpi::LogicalSize,
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy},
    platform::windows::{EventLoopBuilderExtWindows, WindowExtWindows},
    window::WindowBuilder,
};
use vrcq::{
    model::{Appearance, Config, FocusKey, Res},
    runtime::{self, Runtime},
};
use window::{backdrop, icon, theme};
use worker::{Request, Worker};
use wry::{NewWindowResponse, WebContext, WebView, WebViewBuilder};

// Keep the control deck at its original size below the WebView title bar.
const TITLEBAR_HEIGHT: f64 = 32.;
const UI_POLL: Duration = Duration::from_millis(400);
const GAME_POLL: Duration = Duration::from_secs(2);

enum UiEvent {
    Update(u64, Result<Outcome, &'static str>),
    Exit,
    Window(u64, String),
    Script(String),
    Reply {
        id: u64,
        result: Value,
        state: bool,
        appearance: Option<Appearance>,
        unity: bool,
        focus_key: Option<FocusKey>,
    },
}

// Serialize large previews on the frame worker, before crossing the UI queue.
fn frame_reply(id: u64, frame: Option<crate::camera_frame::Frame>) -> UiEvent {
    use std::fmt::Write;
    let mut script = String::with_capacity(frame.as_ref().map_or(0, |f| f.image.len()) + 160);
    write!(script, "window.receive?.({id},{{\"data\":{{").unwrap();
    if let Some(f) = frame {
        write!(
            script,
            r#""width":{},"height":{},"previewWidth":{},"previewHeight":{},"image":{}"#,
            f.width,
            f.height,
            f.preview_width,
            f.preview_height,
            Value::String(f.image)
        )
        .unwrap();
    }
    script.push_str("}})");
    UiEvent::Script(script)
}

fn reply(web: &WebView, id: u64, result: &Value) {
    let _ = web.evaluate_script(&format!("window.receive?.({id},{result})"));
}

/// Routes page messages. Everything that can block runs on another thread.
struct Ipc {
    proxy: EventLoopProxy<UiEvent>,
    requests: Sender<Request>,
    frames: Sender<(u64, Option<usize>)>,
    root: PathBuf,
    updating: Rc<Cell<bool>>,
}

impl Ipc {
    fn emit(&self, event: UiEvent) {
        let _ = self.proxy.send_event(event);
    }

    fn receive(&self, id: u64, req: Value) {
        match req["op"].as_str() {
            Some("update") => self.update(id, req["version"].as_str()),
            Some("cameraFrame") => {
                let edge = (req["active"] == true).then(|| {
                    req["edge"]
                        .as_u64()
                        .filter(|n| (1..=1920).contains(n))
                        .unwrap_or(640) as usize
                });
                if self.frames.send((id, edge)).is_err() {
                    self.emit(frame_reply(id, None));
                }
            }
            Some("window") => {
                let action = req["action"].as_str().unwrap_or_default().to_owned();
                self.emit(UiEvent::Window(id, action));
            }
            _ => {
                let _ = self
                    .requests
                    .send(Request::Run(id, req, self.proxy.clone()));
            }
        }
    }

    fn update(&self, id: u64, version: Option<&str>) {
        if self.updating.replace(true) {
            self.emit(UiEvent::Script(format!(
                r#"window.receive?.({id},{{"error":"busy"}})"#
            )));
            return;
        }
        let root = self.root.clone();
        let version = version.map(str::to_owned);
        let reply = self.proxy.clone();
        let task = thread::Builder::new()
            .name("vrcq-update".into())
            .spawn(move || {
                let result = update::run(&root, version.as_deref());
                let _ = reply.send_event(UiEvent::Update(id, result));
            });
        if task.is_err() {
            self.emit(UiEvent::Update(id, Err("start")));
        }
    }
}

fn window_root(base: &Path, slot: u16) -> PathBuf {
    if slot == 0 {
        base.to_owned()
    } else {
        base.join("Windows").join(slot.to_string())
    }
}

/// Reserve a slot for a separate window and prepare its own settings. A new
/// slot starts from the opening window's settings, without its global inputs.
fn claim_extra_window(base: &Path, profile: Option<&str>) -> Res<u16> {
    let slot = startup::claim_window()?;
    let parent = env::args().nth(2).and_then(|s| s.parse().ok()).unwrap_or(0);
    let settings = Config::load(&window_root(base, parent))?;
    let id = profile
        .map(|s| s.parse::<u16>())
        .transpose()
        .map_err(|_| "Invalid profile")?
        .unwrap_or(settings.launch_profiles[0].id);
    let root = window_root(base, slot);
    let fresh = !root.join("settings.json").is_file();
    let mut child = if !fresh {
        let mut child = Config::load(&root)?;
        child.set_profiles(settings.launch_profiles)?;
        child
    } else {
        let mut child = settings;
        child.focus_key.clear();
        child.mcp = false;
        // Keys reach only the window's own client. Two windows on one
        // client would press everything twice.
        child.input &= child.active_profile != id;
        child
    };
    child.osc = true;
    child.activate(id)?;
    if fresh {
        // Also when the profile had it on in the opening window.
        child.hot_reload = false;
    }
    child.save(&root)?;
    Ok(slot)
}

// Wait on the existing single-instance event before creating any UI. Returns
// false once the linked game closes. `watch_unity` is None for other launches.
fn wait_for_window(switch: &mut focus::Switch, watch_unity: Option<bool>) -> bool {
    let mut last_check = Instant::now();
    while !startup::wait_for_show(80) && !switch.requested() {
        if last_check.elapsed() < GAME_POLL {
            continue;
        }
        last_check = Instant::now();
        if watch_unity.is_some_and(startup::game_closed) {
            return false;
        }
    }
    true
}

pub fn run() -> Res<()> {
    let arg = env::args_os().nth(1);
    let arg = arg.as_deref().and_then(|s| s.to_str());
    if matches!(arg, Some("--watch" | "--watch-unity" | "--watch-both"))
        || arg.is_none() && package::started_at_sign_in()
    {
        startup::watch();
        return Ok(());
    }
    let close_with_game = arg == Some("--linked");
    let linked = close_with_game || arg == Some("--unity-linked");
    let base =
        PathBuf::from(env::var_os("LOCALAPPDATA").ok_or("LOCALAPPDATA unavailable")?).join("VRCQ");
    let extra = arg.and_then(|s| s.strip_prefix("--new-window="));
    let slot = if extra.is_some() || arg == Some("--new-window") {
        claim_extra_window(&base, extra)?
    } else {
        if !startup::claim(linked) {
            return Ok(());
        }
        0
    };
    let root = window_root(&base, slot);
    let mut rt = Runtime::new(root.clone(), false)?;
    startup::clients::configure(rt.engine.launch_profiles());
    rt.locate_vrchat = Some(startup::clients::query_port);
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
    let mut switch = focus::Switch::new(rt.engine.focus_key());
    let mut worker = Worker::start(rt, slot, root.clone());
    if headless && !wait_for_window(&mut switch, close_with_game.then_some(targets.unity)) {
        return Ok(());
    }
    let switch = Rc::new(RefCell::new(switch));
    let events = switch.clone();
    let event_loop = EventLoopBuilder::<UiEvent>::with_user_event()
        .with_msg_hook(move |message| {
            // Tao passes a live pointer to the current Win32 MSG.
            events.borrow_mut().message(unsafe { &*message.cast() })
        })
        .build();
    let window = WindowBuilder::new()
        .with_title(if slot == 0 {
            "VRCQ".into()
        } else {
            format!("VRCQ · {}", slot + 1)
        })
        .with_theme(theme(appearance.theme))
        .with_transparent(true)
        // Clear the entire DWM frame to transparent black. Otherwise the
        // initial client rectangle can show through a resized WebView.
        .with_background_color((0, 0, 0, 0))
        .with_decorations(false)
        .with_visible(false)
        .with_window_icon(icon())
        .with_min_inner_size(window::LEAST)
        .with_inner_size(LogicalSize::new(1008., 580. + TITLEBAR_HEIGHT))
        .build(&event_loop)
        .map_err(|e| e.to_string())?;
    switch.borrow_mut().attach(window.hwnd() as _);
    let mut native_backdrop = backdrop(&window, appearance.effects);
    let proxy = event_loop.create_proxy();
    // GPU readback must never stall OSC, the timeline or the WebView.
    let frames = crate::camera_frame::start({
        let proxy = proxy.clone();
        move |id, frame| {
            let _ = proxy.send_event(frame_reply(id, frame));
        }
    })?;
    let update_busy = Rc::new(Cell::new(false));
    let ipc = Ipc {
        proxy: proxy.clone(),
        requests: worker.requests.clone(),
        frames,
        root: root.clone(),
        updating: update_busy.clone(),
    };
    let mut unity = targets.unity;
    let mut context = WebContext::new(Some(root.join("View")));
    // WebView2 navigates to the embedded document once, using a data URI.
    let loaded = Cell::new(false);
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
                ipc.receive(id, req);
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
    let mut least = None;
    let mut last_check = Instant::now();
    let mut last_game = Instant::now();
    event_loop.run(move |event, _, flow| {
        *flow = ControlFlow::WaitUntil(last_check + UI_POLL);
        match event {
            Event::UserEvent(UiEvent::Exit) => *flow = ControlFlow::Exit,
            Event::UserEvent(UiEvent::Update(id, result)) => {
                let result = match result {
                    Ok(Outcome::Checked(version, portable)) => {
                        json!({"data":{"version":version,"portable":portable}})
                    }
                    Ok(Outcome::Ready(child)) => {
                        let _ = worker
                            .requests
                            .send(Request::Install(id, child, proxy.clone()));
                        return;
                    }
                    Err(error) => json!({"error":error}),
                };
                update_busy.set(false);
                reply(&web, id, &result);
            }
            Event::UserEvent(UiEvent::Script(script)) => {
                let _ = web.evaluate_script(&script);
            }
            Event::UserEvent(UiEvent::Window(id, action)) => {
                let result = match window::action(&window, &action, &mut least, flow) {
                    Ok(()) => json!({"data":null}),
                    Err(e) => json!({"error":e}),
                };
                reply(&web, id, &result);
            }
            Event::UserEvent(UiEvent::Reply {
                id,
                mut result,
                state,
                appearance: next,
                unity: watch_unity,
                focus_key,
            }) => {
                unity = watch_unity;
                switch.borrow_mut().configure(focus_key);
                if state && result["data"].is_object() {
                    result["data"]["window"] = json!({
                        "pinned": window.is_always_on_top(),
                        "maximized": window.is_maximized(),
                        "backdrop": native_backdrop,
                        "focusBlocked": switch.borrow().blocked,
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
                reply(&web, id, &result);
            }
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => *flow = ControlFlow::Exit,
            // WebView2 takes focus from the native parent on an in-app
            // click. The document handles actual blur and visibility changes.
            Event::MainEventsCleared if last_check.elapsed() >= UI_POLL => {
                last_check = Instant::now();
                switch.borrow_mut().maintain();
                window::settle_least(&window, &mut least);
                if startup::wait_for_show(0) {
                    window.set_minimized(false);
                    window.set_focus()
                }
                if close_with_game && last_game.elapsed() >= GAME_POLL {
                    last_game = Instant::now();
                    if startup::game_closed(unity) {
                        *flow = ControlFlow::Exit;
                    }
                }
                if !matches!(*flow, ControlFlow::ExitWithCode(_)) {
                    *flow = ControlFlow::WaitUntil(last_check + UI_POLL);
                }
            }
            Event::LoopDestroyed => worker.shutdown(),
            _ => (),
        }
    })
}
