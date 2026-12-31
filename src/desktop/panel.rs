//! A native window with the panel's page inside. The main window and the
//! small ones for single pages share it.
use super::{
    UiEvent, reply,
    window::{self, backdrop, theme},
    worker::Request,
};
use crate::update::{self, Outcome};
use serde_json::{Value, json};
use std::{
    cell::Cell,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::Sender,
    },
    thread,
};
use tao::{
    event_loop::{EventLoopProxy, EventLoopWindowTarget},
    window::{Window, WindowBuilder},
};
use vrcq::{
    model::{Appearance, Res},
    runtime,
};
use wry::{NewWindowResponse, WebContext, WebView, WebViewBuilder};

pub(super) type Proxy = EventLoopProxy<UiEvent>;

/// What every window needs to reach the rest of the program.
#[derive(Clone)]
pub(super) struct Links {
    pub requests: Sender<Request>,
    pub frames: Sender<((Proxy, u64), Option<usize>)>,
    pub root: PathBuf,
    pub updating: Arc<AtomicBool>,
    pub main: Proxy,
}

/// Routes page messages. Everything that can block runs on another thread.
struct Ipc {
    proxy: Proxy,
    links: Links,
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
                let to = (self.proxy.clone(), id);
                if self.links.frames.send((to, edge)).is_err() {
                    self.emit(super::frame_reply(id, None));
                }
            }
            Some("window") => {
                let action = req["action"].as_str().unwrap_or_default().to_owned();
                self.emit(UiEvent::Window(id, action));
            }
            // Everything held is let go when VRCQ loses focus. Moving to
            // another of its windows must not end a press that starts there.
            Some("blur") if super::Focus::own() => {
                self.emit(UiEvent::Script(format!(
                    "window.receive?.({id},{{\"data\":null}})"
                )));
            }
            _ => {
                let _ = (self.links.requests).send(Request::Run(id, req, self.proxy.clone()));
            }
        }
    }

    fn update(&self, id: u64, version: Option<&str>) {
        if self.links.updating.swap(true, Ordering::Relaxed) {
            self.emit(UiEvent::Script(format!(
                r#"window.receive?.({id},{{"error":"busy"}})"#
            )));
            return;
        }
        let root = self.links.root.clone();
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

pub(super) struct Panel {
    // Fields drop in order: the page has to go before its window.
    pub web: WebView,
    _context: WebContext,
    pub window: Window,
    links: Links,
    proxy: Proxy,
    appearance: Appearance,
    native_backdrop: bool,
}

impl Panel {
    /// `page` limits the window to one page, without the list on the left.
    pub fn open(
        target: &EventLoopWindowTarget<UiEvent>,
        builder: WindowBuilder,
        appearance: Appearance,
        links: Links,
        proxy: Proxy,
        page: Option<&str>,
    ) -> Res<Self> {
        let window = builder
            .with_theme(theme(appearance.theme))
            .with_transparent(true)
            // Clear the entire DWM frame to transparent black. Otherwise the
            // initial client rectangle can show through a resized WebView.
            .with_background_color((0, 0, 0, 0))
            .with_decorations(false)
            .with_visible(false)
            .with_window_icon(window::icon())
            .build(target)
            .map_err(|e| e.to_string())?;
        let native_backdrop = backdrop(&window, appearance.effects);
        let ipc = Ipc {
            proxy: proxy.clone(),
            links: links.clone(),
        };
        let mut context = WebContext::new(Some(Self::data(&links.root)));
        // WebView2 navigates to the embedded document once, using a data URI.
        let loaded = Cell::new(false);
        let mut builder = WebViewBuilder::new_with_web_context(&mut context)
            .with_transparent(true)
            .with_html(runtime::document())
            .with_navigation_handler(move |uri| {
                uri.starts_with("data:text/html;charset=utf-8;base64,") && !loaded.replace(true)
            })
            .with_new_window_req_handler(|_, _| NewWindowResponse::Deny)
            .with_ipc_handler(move |msg| {
                if msg.body().len() <= vrcq::model::MAX_MESSAGE
                    && let Ok(req) = serde_json::from_str::<Value>(msg.body())
                    && let Some(id) = req["id"].as_u64()
                {
                    ipc.receive(id, req);
                }
            });
        if let Some(page) = page {
            builder =
                builder.with_initialization_script(format!("window.vrcqPage={}", json!(page)));
        }
        let web = builder
            .build(&window)
            .map_err(|e| format!("WebView2: {e}"))?;
        Ok(Self {
            web,
            _context: context,
            window,
            links,
            proxy,
            appearance,
            native_backdrop,
        })
    }

    fn data(root: &Path) -> PathBuf {
        root.join("View")
    }

    pub fn updated(&self, id: u64, result: Result<Outcome, &'static str>) {
        let result = match result {
            Ok(Outcome::Checked(version, portable)) => {
                json!({"data":{"version":version,"portable":portable}})
            }
            Ok(Outcome::Ready(child)) => {
                let request = Request::Install(id, child, self.proxy.clone());
                let _ = self.links.requests.send(request);
                return;
            }
            Err(error) => json!({"error":error}),
        };
        self.links.updating.store(false, Ordering::Relaxed);
        reply(&self.web, id, &result);
    }

    /// Follows the saved look, and adds what only the window knows to the state.
    pub fn answer(
        &mut self,
        id: u64,
        mut result: Value,
        state: bool,
        next: Appearance,
        focus_blocked: bool,
    ) {
        if next != self.appearance {
            if self.appearance.theme != next.theme {
                self.window.set_theme(theme(next.theme));
            }
            if self.appearance.effects != next.effects {
                self.native_backdrop = backdrop(&self.window, next.effects);
            }
            self.appearance = next;
        }
        if state && result["data"].is_object() {
            result["data"]["window"] = json!({
                "pinned": self.window.is_always_on_top(),
                "maximized": self.window.is_maximized(),
                "backdrop": self.native_backdrop,
                "focusBlocked": focus_blocked,
            });
        }
        reply(&self.web, id, &result);
    }

    pub fn appearance(&self) -> &Appearance {
        &self.appearance
    }

    pub fn links(&self) -> &Links {
        &self.links
    }

    pub fn proxy(&self) -> &Proxy {
        &self.proxy
    }
}
