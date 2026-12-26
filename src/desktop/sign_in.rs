//! VRChat's own sign-in page in a separate window. VRCQ adds no script or IPC
//! to it and reads only the session cookie, never what is typed.
//!
//! The window has its own thread. Creating a WebView2 pumps messages, which
//! Tao does not allow while the main window handles an event.
use super::{window, worker::Request};
use std::{
    cell::RefCell,
    path::{Path, PathBuf},
    rc::Rc,
    sync::mpsc::{self, Sender},
    thread,
    time::{Duration, Instant},
};
use tao::{
    dpi::LogicalSize,
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoop, EventLoopBuilder, EventLoopProxy},
    platform::{run_return::EventLoopExtRunReturn, windows::EventLoopBuilderExtWindows},
    window::{Theme, Window, WindowBuilder},
};
use vrcq::{model::Res, runtime::SignIn};
use webview2_com::{
    GetCookiesCompletedHandler,
    Microsoft::Web::WebView2::Win32::{ICoreWebView2_2, ICoreWebView2CookieList},
    take_pwstr,
};
use windows::core::{HSTRING, Interface, PWSTR};
use wry::{NewWindowResponse, WebContext, WebView, WebViewBuilder, WebViewExtWindows};

const PAGE: &str = "https://vrchat.com/home/login";
const SITE: &str = "https://vrchat.com/";
const POLL: Duration = Duration::from_millis(400);

#[derive(Clone, Copy)]
enum Action {
    Show,
    Close,
}

fn secure(uri: &str) -> bool {
    uri.starts_with("https://")
}

/// The address without its query, which can carry one-time tokens.
fn address(url: &str) -> &str {
    url.split(['?', '#']).next().unwrap_or_default()
}

/// Controls the window from the runtime thread. Dropping it closes the window.
pub(super) struct SignInWindow(EventLoopProxy<Action>);

impl SignInWindow {
    pub fn open(root: PathBuf, theme: Option<Theme>, requests: Sender<Request>) -> Res<Self> {
        let (ready, proxy) = mpsc::channel();
        thread::Builder::new()
            .name("vrchat-sign-in".into())
            .spawn(move || {
                let mut event_loop = EventLoopBuilder::<Action>::with_user_event()
                    .with_any_thread(true)
                    .build();
                let _ = ready.send(event_loop.create_proxy());
                let report = |event| {
                    let _ = requests.send(Request::SignIn(event));
                };
                match Page::open(&event_loop, theme, &root) {
                    Ok(page) => page.run(&mut event_loop, &report),
                    Err(_) => report(SignIn::Failed),
                }
            })
            .map_err(|e| e.to_string())?;
        proxy.recv().map(Self).map_err(|e| e.to_string())
    }

    pub fn show(&self) {
        let _ = self.0.send_event(Action::Show);
    }
}

impl Drop for SignInWindow {
    fn drop(&mut self) {
        let _ = self.0.send_event(Action::Close);
    }
}

struct Page {
    // Fields drop in order: the page has to go before its window.
    web: WebView,
    _context: WebContext,
    window: Window,
    seen: Option<(String, String)>,
    /// Filled by WebView2 between two polls.
    auth: Rc<RefCell<Option<String>>>,
}

impl Page {
    fn open(event_loop: &EventLoop<Action>, theme: Option<Theme>, root: &Path) -> Res<Self> {
        let window = WindowBuilder::new()
            .with_title(PAGE)
            .with_theme(theme)
            .with_window_icon(window::icon())
            .with_min_inner_size(LogicalSize::new(400., 480.))
            .with_inner_size(LogicalSize::new(520., 760.))
            .build(event_loop)
            .map_err(|e| e.to_string())?;
        let mut context = WebContext::new(Some(root.join("View")));
        let web = WebViewBuilder::new_with_web_context(&mut context)
            // Each sign-in starts clean and leaves nothing behind on disk.
            .with_incognito(true)
            .with_devtools(false)
            .with_url(PAGE)
            // Discord, Steam and other sign-in options lead to their own sites.
            .with_navigation_handler(|uri| secure(&uri))
            .with_new_window_req_handler(|uri, _| {
                if secure(&uri) {
                    NewWindowResponse::Allow
                } else {
                    NewWindowResponse::Deny
                }
            })
            .build(&window)
            .map_err(|e| format!("WebView2: {e}"))?;
        window.set_focus();
        Ok(Self {
            web,
            _context: context,
            window,
            seen: None,
            auth: Rc::default(),
        })
    }

    fn run(mut self, event_loop: &mut EventLoop<Action>, report: &impl Fn(SignIn)) {
        let mut last = Instant::now();
        event_loop.run_return(move |event, _, flow| {
            *flow = ControlFlow::WaitUntil(last + POLL);
            match event {
                // VRCQ already knows. A late report could end the next attempt.
                Event::UserEvent(Action::Close) => *flow = ControlFlow::Exit,
                Event::WindowEvent {
                    event: WindowEvent::CloseRequested,
                    ..
                } => {
                    report(SignIn::Closed);
                    *flow = ControlFlow::Exit;
                }
                Event::UserEvent(Action::Show) => {
                    self.window.set_minimized(false);
                    self.window.set_focus();
                }
                Event::MainEventsCleared if last.elapsed() >= POLL => {
                    last = Instant::now();
                    *flow = ControlFlow::WaitUntil(last + POLL);
                    if let Some(auth) = self.poll() {
                        report(SignIn::Cookie(auth));
                    }
                }
                _ => (),
            }
        });
    }

    /// The session cookie, whenever it or the page has changed. Two-factor
    /// authentication keeps the cookie and only moves on to another page.
    fn poll(&mut self) -> Option<String> {
        let url = self.web.url().ok()?;
        let page = address(&url);
        if self.window.title() != page {
            self.window.set_title(page);
        }
        if !page.starts_with(SITE) {
            return None;
        }
        let auth = self.auth.take();
        // Never wait for the answer here. The next poll picks it up.
        let _ = self.request_cookie();
        let now = (page.to_owned(), auth?);
        if self.seen.as_ref() == Some(&now) {
            return None;
        }
        let auth = now.1.clone();
        self.seen = Some(now);
        Some(auth)
    }

    fn request_cookie(&self) -> windows::core::Result<()> {
        let slot = self.auth.clone();
        // SAFETY: WebView2 calls the handler on this thread, which owns the page.
        unsafe {
            let web = self.web.webview().cast::<ICoreWebView2_2>()?;
            web.CookieManager()?.GetCookies(
                &HSTRING::from(SITE),
                &GetCookiesCompletedHandler::create(Box::new(move |status, list| {
                    status?;
                    if let Some(list) = list {
                        *slot.borrow_mut() = session(&list)?;
                    }
                    Ok(())
                })),
            )
        }
    }
}

/// # Safety
/// `list` must be used on the WebView2 thread that supplied it.
unsafe fn session(list: &ICoreWebView2CookieList) -> windows::core::Result<Option<String>> {
    let mut count = 0;
    unsafe {
        list.Count(&mut count)?;
        for i in 0..count {
            let cookie = list.GetValueAtIndex(i)?;
            let mut text = PWSTR::null();
            cookie.Name(&mut text)?;
            if take_pwstr(text) != "auth" {
                continue;
            }
            let mut text = PWSTR::null();
            cookie.Value(&mut text)?;
            return Ok(Some(take_pwstr(text)).filter(|v| !v.is_empty()));
        }
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn title_hides_one_time_tokens_and_only_https_opens() {
        assert_eq!(
            address("https://vrchat.com/home/login?code=secret#x"),
            "https://vrchat.com/home/login"
        );
        assert!(secure(PAGE) && PAGE.starts_with(SITE));
        assert!(!secure("http://vrchat.com/") && !secure("file:///C:/"));
        assert!(!"https://vrchat.com.example/".starts_with(SITE));
    }
}
