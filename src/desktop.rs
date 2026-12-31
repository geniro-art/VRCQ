mod focus;
mod foreground;
mod page;
mod panel;
mod sign_in;
mod window;
mod worker;
use crate::{package, startup, update::Outcome};
use foreground::Focus;
use page::{Opening, PageWindow};
use panel::{Links, Panel, Proxy};
use serde_json::{Value, json};
use std::{
    cell::RefCell,
    collections::BTreeMap,
    env,
    path::{Path, PathBuf},
    rc::Rc,
    sync::Arc,
    time::{Duration, Instant},
};
use tao::{
    dpi::LogicalSize,
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder},
    platform::windows::{EventLoopBuilderExtWindows, WindowExtWindows},
    window::WindowBuilder,
};
use vrcq::{
    model::{Appearance, Config, FocusKey, Res, WindowPlace},
    runtime::Runtime,
};
use worker::Worker;
use wry::WebView;

// Keep the control deck at its original size below the WebView title bar.
const TITLEBAR_HEIGHT: f64 = 32.;
const UI_POLL: Duration = Duration::from_millis(400);
const GAME_POLL: Duration = Duration::from_secs(2);

enum UiEvent {
    Update(u64, Result<Outcome, &'static str>),
    /// Ends this window's loop. For the main window, the program.
    Exit,
    /// Ends the program, from any window.
    Quit,
    Show,
    Window(u64, String),
    Script(String),
    Reply {
        id: u64,
        result: Value,
        state: bool,
        appearance: Appearance,
        /// Pages with a window of their own, and where each was last.
        windows: Vec<(String, Option<WindowPlace>)>,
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
        child.page_windows.clear();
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

/// The windows that show a single page, by page.
#[derive(Default)]
struct Pages(BTreeMap<String, PageWindow>);

impl Pages {
    /// Opens and closes windows to match the settings.
    fn follow(&mut self, panel: &Panel, open: Vec<(String, Option<WindowPlace>)>) {
        self.0
            .retain(|page, window| window.is_open() && open.iter().any(|(name, _)| name == page));
        for (page, place) in open {
            if self.0.contains_key(&page) {
                continue;
            }
            let window = &panel.window;
            let opening = Opening {
                page: page.clone(),
                place,
                near: (
                    window.outer_position().unwrap_or_default(),
                    window.outer_size(),
                ),
                index: self.0.len() as i32,
                minimized: window.is_minimized(),
                appearance: panel.appearance().clone(),
                links: panel.links().clone(),
            };
            if let Ok(window) = PageWindow::open(opening) {
                self.0.insert(page, window);
            }
        }
    }
}

fn main_action(
    panel: &Panel,
    pages: &Pages,
    name: &str,
    least: &mut Option<u32>,
    flow: &mut ControlFlow,
) -> Res<()> {
    if let Some(page) = name.strip_prefix("show:") {
        if let Some(window) = pages.0.get(page) {
            window.show();
        }
        return Ok(());
    }
    window::action(&panel.window, name, least, flow)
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
    let appearance = rt.engine.appearance();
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
    let builder = WindowBuilder::new()
        .with_title(if slot == 0 {
            "VRCQ".into()
        } else {
            format!("VRCQ · {}", slot + 1)
        })
        .with_min_inner_size(window::LEAST)
        .with_inner_size(LogicalSize::new(1008., 580. + TITLEBAR_HEIGHT));
    let proxy = event_loop.create_proxy();
    // GPU readback must never stall OSC, the timeline or the WebView.
    let frames = crate::camera_frame::start(|(to, id): (Proxy, u64), frame| {
        let _ = to.send_event(frame_reply(id, frame));
    })?;
    let mut unity = targets.unity;
    let links = Links {
        requests: worker.requests.clone(),
        frames,
        root,
        updating: Arc::default(),
        main: proxy.clone(),
    };
    let mut panel = Panel::open(&event_loop, builder, appearance, links, proxy, None)?;
    switch.borrow_mut().attach(panel.window.hwnd() as _);
    let mut pages = Pages::default();
    if linked && !headless {
        panel.window.set_minimized(true)
    }
    panel.window.set_visible(true);
    if headless {
        // This window was explicitly requested by a second, manual launch.
        panel.window.set_focus();
    }
    let mut least = None;
    let mut last_check = Instant::now();
    let mut last_game = Instant::now();
    event_loop.run(move |event, _, flow| {
        *flow = ControlFlow::WaitUntil(last_check + UI_POLL);
        match event {
            Event::UserEvent(UiEvent::Exit | UiEvent::Quit) => *flow = ControlFlow::Exit,
            Event::UserEvent(UiEvent::Update(id, result)) => panel.updated(id, result),
            Event::UserEvent(UiEvent::Show) => {
                panel.window.set_minimized(false);
                panel.window.set_focus();
            }
            Event::UserEvent(UiEvent::Script(script)) => {
                let _ = panel.web.evaluate_script(&script);
            }
            Event::UserEvent(UiEvent::Window(id, action)) => {
                let result = match main_action(&panel, &pages, &action, &mut least, flow) {
                    Ok(()) => json!({"data":null}),
                    Err(e) => json!({"error":e}),
                };
                reply(&panel.web, id, &result);
            }
            Event::UserEvent(UiEvent::Reply {
                id,
                result,
                state,
                appearance,
                windows,
                unity: watch_unity,
                focus_key,
            }) => {
                unity = watch_unity;
                switch.borrow_mut().configure(focus_key);
                let blocked = switch.borrow().blocked;
                panel.answer(id, result, state, appearance, blocked);
                pages.follow(&panel, windows);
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
                window::settle_least(&panel.window, &mut least);
                if startup::wait_for_show(0) {
                    panel.window.set_minimized(false);
                    panel.window.set_focus()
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
