//! A small window for one page. Like the sign-in window it has its own thread:
//! creating a WebView2 pumps messages, which Tao does not allow while the main
//! window handles an event.
use super::{
    UI_POLL, UiEvent,
    panel::{Links, Panel},
    window,
    worker::Request,
};
use serde_json::{Value, json};
use std::{
    sync::mpsc,
    thread::{self, JoinHandle},
    time::Instant,
};
use tao::{
    dpi::{LogicalSize, PhysicalPosition, PhysicalSize},
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoop, EventLoopBuilder, EventLoopProxy},
    monitor::MonitorHandle,
    platform::{run_return::EventLoopExtRunReturn, windows::EventLoopBuilderExtWindows},
    window::WindowBuilder,
};
use vrcq::model::{Appearance, Res, WindowPlace};

const LEAST: LogicalSize<f64> = LogicalSize::new(280., 120.);
/// Until the page has measured itself.
const FIRST: (u16, u16) = (400, 360);
/// Between two windows that open in the same place.
const STEP: i32 = 36;

/// Everything the thread needs to open the window.
pub(super) struct Opening {
    pub page: String,
    pub place: Option<WindowPlace>,
    /// The main window, to open next to it.
    pub near: (PhysicalPosition<i32>, PhysicalSize<u32>),
    pub index: i32,
    pub minimized: bool,
    pub appearance: Appearance,
    pub links: Links,
}

/// Controls the window from the main thread. Dropping it closes the window.
pub(super) struct PageWindow {
    proxy: EventLoopProxy<UiEvent>,
    thread: JoinHandle<()>,
}

impl PageWindow {
    pub fn open(opening: Opening) -> Res<Self> {
        let (ready, proxy) = mpsc::channel();
        let thread = thread::Builder::new()
            .name(format!("vrcq-page-{}", opening.page))
            .spawn(move || {
                let mut event_loop = EventLoopBuilder::<UiEvent>::with_user_event()
                    .with_any_thread(true)
                    .build();
                let _ = ready.send(event_loop.create_proxy());
                let (page, main) = (opening.page.clone(), opening.links.clone());
                match Page::open(&event_loop, opening) {
                    Ok(window) => window.run(&mut event_loop),
                    // Leave no page marked as open without its window.
                    Err(_) => closed(&main, &page),
                }
            })
            .map_err(|e| e.to_string())?;
        let proxy = proxy.recv().map_err(|e| e.to_string())?;
        Ok(Self { proxy, thread })
    }

    pub fn is_open(&self) -> bool {
        !self.thread.is_finished()
    }

    pub fn show(&self) {
        let _ = self.proxy.send_event(UiEvent::Show);
    }
}

impl Drop for PageWindow {
    fn drop(&mut self) {
        let _ = self.proxy.send_event(UiEvent::Exit);
    }
}

fn closed(links: &Links, page: &str) {
    let request = json!({"op":"pageWindow","page":page,"open":false});
    let _ = links
        .requests
        .send(Request::Run(0, request, links.main.clone()));
}

struct Page {
    panel: Panel,
    page: String,
    /// The user chose the size, so the content no longer does.
    sized: bool,
    /// The size last set here. Any other one comes from the user.
    fitted: PhysicalSize<u32>,
    moved: Option<Instant>,
}

impl Page {
    fn open(event_loop: &EventLoop<UiEvent>, opening: Opening) -> Res<Self> {
        let Opening {
            page,
            place,
            near,
            index,
            minimized,
            appearance,
            links,
        } = opening;
        let monitors: Vec<_> = event_loop.available_monitors().collect();
        let (width, height) = place.map_or(FIRST, |p| (p.width, p.height));
        let at = place
            .map(|p| PhysicalPosition::new(p.x, p.y))
            // A screen can be gone since.
            .filter(|at| monitors.iter().any(|m| reachable(m, *at)))
            .unwrap_or_else(|| beside(near, index, width, &monitors));
        let builder = WindowBuilder::new()
            .with_title(format!("VRCQ · {page}"))
            .with_min_inner_size(LEAST)
            .with_position(at)
            .with_inner_size(LogicalSize::new(f64::from(width), f64::from(height)));
        let proxy = event_loop.create_proxy();
        let panel = Panel::open(event_loop, builder, appearance, links, proxy, Some(&page))?;
        if minimized {
            panel.window.set_minimized(true);
        }
        panel.window.set_visible(true);
        let fitted = panel.window.inner_size();
        Ok(Self {
            panel,
            page,
            sized: place.is_some_and(|p| p.sized),
            fitted,
            moved: None,
        })
    }

    fn run(mut self, event_loop: &mut EventLoop<UiEvent>) {
        let mut last = Instant::now();
        event_loop.run_return(move |event, _, flow| {
            *flow = ControlFlow::WaitUntil(last + UI_POLL);
            match event {
                Event::UserEvent(event) => self.receive(event, flow),
                Event::WindowEvent { event, .. } => match event {
                    WindowEvent::CloseRequested => self.close(flow),
                    WindowEvent::Moved(_) => self.moved = Some(Instant::now()),
                    WindowEvent::Resized(size) => self.resized(size),
                    // The same size on a screen with another scale.
                    WindowEvent::ScaleFactorChanged { new_inner_size, .. } => {
                        self.fitted = *new_inner_size;
                    }
                    _ => (),
                },
                Event::MainEventsCleared if last.elapsed() >= UI_POLL => {
                    last = Instant::now();
                    *flow = ControlFlow::WaitUntil(last + UI_POLL);
                    if self.moved.is_some_and(|at| at.elapsed() >= UI_POLL) {
                        self.save();
                    }
                }
                _ => (),
            }
        });
    }

    fn receive(&mut self, event: UiEvent, flow: &mut ControlFlow) {
        match event {
            UiEvent::Exit => {
                self.save();
                *flow = ControlFlow::Exit;
            }
            // Uninstalling and updating end the whole program.
            UiEvent::Quit => {
                let _ = self.panel.links().main.send_event(UiEvent::Quit);
            }
            UiEvent::Show => {
                self.panel.window.set_minimized(false);
                self.panel.window.set_focus();
            }
            UiEvent::Update(id, result) => self.panel.updated(id, result),
            UiEvent::Script(script) => {
                let _ = self.panel.web.evaluate_script(&script);
            }
            UiEvent::Window(id, action) => {
                let result = match self.action(&action, flow) {
                    Ok(()) => json!({"data":null}),
                    Err(e) => json!({"error":e}),
                };
                super::reply(&self.panel.web, id, &result);
            }
            UiEvent::Reply {
                id,
                result,
                state,
                appearance,
                ..
            } => self.panel.answer(id, result, state, appearance, false),
        }
    }

    fn action(&mut self, name: &str, flow: &mut ControlFlow) -> Res<()> {
        if let Some(size) = name.strip_prefix("fit:") {
            let (width, height) = size.split_once(':').ok_or("Expected a size")?;
            let side = |n: &str| n.parse::<u16>().map_err(|_| "Expected a size");
            let size = LogicalSize::new(side(width)?.into(), side(height)?.into());
            if !self.sized {
                self.fit(size);
            }
            return Ok(());
        }
        if let Some(title) = name.strip_prefix("title:") {
            self.panel.window.set_title(title);
            return Ok(());
        }
        // A link to another page opens it in the main window.
        if let Some(page) = name.strip_prefix("go:") {
            let script = format!("go({})", Value::from(page));
            let main = &self.panel.links().main;
            let _ = main.send_event(UiEvent::Script(script));
            let _ = main.send_event(UiEvent::Show);
            return Ok(());
        }
        match name {
            "close" => self.close(flow),
            // The page measures itself again after this.
            "refit" => self.sized = false,
            _ => window::action(&self.panel.window, name, &mut None, flow)?,
        }
        Ok(())
    }

    fn fit(&mut self, size: LogicalSize<f64>) {
        let window = &self.panel.window;
        if window.is_minimized() || window.is_maximized() {
            return;
        }
        let Some(monitor) = window.current_monitor() else {
            return;
        };
        let (screen, origin) = (monitor.size(), monitor.position());
        let size: PhysicalSize<u32> = size.to_physical(window.scale_factor());
        let size = PhysicalSize::new(
            size.width.min(screen.width * 9 / 10),
            size.height.min(screen.height * 9 / 10),
        );
        self.fitted = size;
        window.set_inner_size(size);
        // Growing must not push the lower right corner off the screen.
        if let Ok(at) = window.outer_position() {
            let within = |at: i32, length: u32, start: i32, room: u32| {
                at.min(start + room as i32 - length as i32).max(start)
            };
            let to = PhysicalPosition::new(
                within(at.x, size.width, origin.x, screen.width),
                within(at.y, size.height, origin.y, screen.height * 19 / 20),
            );
            if to != at {
                window.set_outer_position(to);
            }
        }
    }

    fn resized(&mut self, size: PhysicalSize<u32>) {
        let window = &self.panel.window;
        if window.is_minimized() || window.is_maximized() || size.width == 0 {
            return;
        }
        let near = |a: u32, b: u32| a.abs_diff(b) <= 1;
        if !near(size.width, self.fitted.width) || !near(size.height, self.fitted.height) {
            self.sized = true;
            self.fitted = size;
        }
        self.moved = Some(Instant::now());
    }

    /// Remembers where the window is, for the next time.
    fn save(&mut self) {
        let window = &self.panel.window;
        if self.moved.take().is_none() || window.is_minimized() || window.is_maximized() {
            return;
        }
        let Ok(at) = window.outer_position() else {
            return;
        };
        let size = window.inner_size().to_logical::<f64>(window.scale_factor());
        let place = WindowPlace {
            x: at.x,
            y: at.y,
            width: size.width.round() as u16,
            height: size.height.round() as u16,
            sized: self.sized,
        };
        let request = json!({"op":"windowPlace","page":self.page,"value":place});
        let to = self.panel.proxy().clone();
        let _ = (self.panel.links().requests).send(Request::Run(0, request, to));
    }

    fn close(&mut self, flow: &mut ControlFlow) {
        self.save();
        closed(self.panel.links(), &self.page);
        *flow = ControlFlow::Exit;
    }
}

/// Whether enough of the title bar is on the screen to drag it.
fn reachable(monitor: &MonitorHandle, at: PhysicalPosition<i32>) -> bool {
    let (origin, size) = (monitor.position(), monitor.size());
    (origin.x - 100..origin.x + size.width as i32 - 100).contains(&at.x)
        && (origin.y - 8..origin.y + size.height as i32 - 60).contains(&at.y)
}

/// To the right of the main window, or over it where there is no room.
fn beside(
    (at, size): (PhysicalPosition<i32>, PhysicalSize<u32>),
    index: i32,
    width: u16,
    monitors: &[MonitorHandle],
) -> PhysicalPosition<i32> {
    let step = STEP * index;
    let right = at.x + size.width as i32 + 8 + step;
    let fits = monitors.iter().any(|m| {
        let end = m.position().x + m.size().width as i32;
        let width = (f64::from(width) * m.scale_factor()) as i32;
        (m.position().x..end).contains(&at.x.max(m.position().x)) && right + width <= end
    });
    let x = if fits { right } else { at.x + STEP + step };
    PhysicalPosition::new(x, at.y + step)
}
