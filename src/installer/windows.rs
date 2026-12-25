use super::{
    catalog::{self, Package},
    folder, http, logo, running,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    cell::Cell,
    env,
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::Command,
    sync::Arc,
    thread,
};
use tao::{
    dpi::LogicalSize,
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy},
    platform::windows::WindowExtWindows,
    window::{Icon, Theme, Window, WindowBuilder},
};
use vrcq::model::Config;
use vrcq::release::{
    Result, SETUP,
    windows::{EXE, default_dir, installed, launch},
};
use windows_sys::Win32::Graphics::Dwm::{DWMWA_CAPTION_COLOR, DwmSetWindowAttribute};
use wry::{NewWindowResponse, WebContext, WebView, WebViewBuilder};

// Match --bg in the WebView while retaining native caption buttons and Snap.
fn caption_color(window: &Window, theme: Theme) {
    let color = u32::from_le_bytes(if theme == Theme::Dark {
        [0x16, 0x19, 0x1d, 0]
    } else {
        [0xf5, 0xf7, 0xf9, 0]
    });
    // SAFETY: DWM reads the COLORREF synchronously. Older systems keep their default.
    unsafe {
        DwmSetWindowAttribute(
            window.hwnd() as _,
            DWMWA_CAPTION_COLOR as u32,
            std::ptr::from_ref(&color).cast(),
            size_of_val(&color) as u32,
        );
    }
}

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "lowercase", deny_unknown_fields)]
enum Request {
    List,
    Browse,
    Install { version: String, language: String },
    Uninstall,
    Open,
    Close,
}

enum Message {
    Request(Request),
    Versions(Result<Vec<Package>>),
    Picked(Option<String>),
    Download(usize, usize),
    Prepared(Result<(Arc<Vec<u8>>, Package, String)>),
    Installing,
    Finished(Result<bool>),
    Removed(Result<()>),
}

#[derive(PartialEq)]
enum Phase {
    Ready,
    Listing,
    Browsing,
    Preparing,
    Installing,
    Complete,
}

fn install(
    root: &Path,
    chosen: Option<&str>,
    package: Package,
    bytes: &[u8],
    language: &str,
    proxy: &EventLoopProxy<Message>,
) -> Result<bool> {
    package.check(bytes)?;
    let language = catalog::language(&package.version, language);
    if let Some(folder) = chosen {
        folder::prepare(Path::new(folder))?;
    }
    // A live app could overwrite the language or keep using the previous version.
    let _guard = running::close()?;
    let dir = root.join("Installer");
    let mut child = launch(&dir, bytes, |path| {
        let _ = proxy.send_event(Message::Installing);
        let mut setup = Command::new(path);
        setup.arg("/S");
        if let Some(folder) = chosen {
            // NSIS takes the rest of the command line, without quotes.
            setup.raw_arg(format!("/D={folder}"));
        }
        setup.spawn().map_err(|_| "start")
    })?;
    let status = child.wait().map_err(|_| "install")?;
    let _ = std::fs::remove_file(dir.join(SETUP));
    if !status.success()
        || installed().is_none_or(|(version, dir)| {
            version != package.version
                || chosen.is_some_and(|c| !dir.as_os_str().eq_ignore_ascii_case(c))
        })
    {
        return Err("install");
    }
    // A malformed settings file must not be reset, or turn a successful install into a retry.
    Ok(Config::set_language(root, language).is_ok())
}

/// Run setup's uninstaller in place, so its result can be shown here.
fn uninstall(dir: &Path) -> Result<()> {
    let _guard = running::close()?;
    let file = dir.join("Uninstall.exe");
    let status = Command::new(&file)
        .arg("/S")
        // NSIS takes the rest of the command line, without quotes.
        .raw_arg(format!("_?={}", dir.display()))
        .current_dir(env::temp_dir())
        .status()
        .map_err(|_| "remove")?;
    if !status.success() || dir.join(EXE).exists() {
        return Err("used");
    }
    // In place, the uninstaller cannot delete itself. Keep a folder with user files.
    let _ = std::fs::remove_file(file);
    let _ = std::fs::remove_dir(dir);
    Ok(())
}

/// What the launching process asked for on the command line.
#[derive(Default)]
struct Options {
    /// A setup that can be installed without a download.
    bundled: Option<(Package, Arc<Vec<u8>>)>,
    /// The folder to remove, instead of installing.
    removing: Option<PathBuf>,
    confirmed: bool,
}

impl Options {
    fn parse(args: impl Iterator<Item = String>) -> Self {
        let mut options = Self::default();
        for arg in args {
            if let Some(path) = arg.strip_prefix("--setup=") {
                options.bundled = std::fs::read(path)
                    .ok()
                    .map(|bytes| (Package::bundled(&bytes), Arc::new(bytes)));
            } else if let Some(path) = arg.strip_prefix("--uninstall=") {
                options.removing = Some(PathBuf::from(path));
            } else if arg == "--confirmed" {
                options.confirmed = true;
            }
        }
        options
    }
}

/// The page shows each phase. Work runs on other threads and reports back here.
struct Setup {
    options: Options,
    root: PathBuf,
    web: WebView,
    window: Window,
    proxy: EventLoopProxy<Message>,
    phase: Phase,
    packages: Vec<Package>,
    chosen: Option<String>,
}

impl Setup {
    /// Call one of the page's global functions with JSON arguments.
    fn page(&self, function: &str, args: &[Value]) {
        let args: Vec<_> = args.iter().map(Value::to_string).collect();
        let _ = self
            .web
            .evaluate_script(&format!("window.{function}({})", args.join(",")));
    }

    fn failed(&self, error: &str) {
        self.page("failed", &[json!(error)]);
    }

    fn language(&self) -> String {
        Config::load(&self.root)
            .map(|c| c.locale)
            .unwrap_or_default()
    }

    fn work(&self, task: impl FnOnce(&EventLoopProxy<Message>) -> Message + Send + 'static) {
        let proxy = self.proxy.clone();
        thread::spawn(move || {
            let message = task(&proxy);
            let _ = proxy.send_event(message);
        });
    }

    /// Requests that do not fit the current phase are ignored. Returns true to exit.
    fn request(&mut self, request: Request) -> bool {
        match (request, &self.phase) {
            (Request::List, Phase::Ready) => {
                if let Some(dir) = &self.options.removing {
                    let data = json!({
                        "folder": dir, "version": installed().map(|(version, _)| version),
                        "language": self.language(), "start": self.options.confirmed,
                    });
                    self.options.confirmed = false;
                    self.page("removal", &[data]);
                } else {
                    self.phase = Phase::Listing;
                    self.work(|_| Message::Versions(http::versions()));
                }
            }
            (Request::Uninstall, Phase::Ready) => {
                if let Some(dir) = self.options.removing.clone() {
                    self.phase = Phase::Installing;
                    self.work(move |_| Message::Removed(uninstall(&dir)));
                }
            }
            (Request::Browse, Phase::Ready) if installed().is_none() => {
                self.phase = Phase::Browsing;
                let owner = self.window.hwnd();
                let start = self
                    .chosen
                    .as_ref()
                    .map_or_else(|| default_dir(&self.root), PathBuf::from);
                self.work(move |_| Message::Picked(folder::pick(owner, &start)));
            }
            (Request::Install { version, language }, Phase::Ready)
                if Config::LANGUAGES.contains(&language.as_str()) =>
            {
                if let Some(package) = self.packages.iter().find(|p| p.version == version) {
                    self.prepare(package.clone(), language);
                }
            }
            (Request::Close, Phase::Complete) => return true,
            (Request::Open, Phase::Complete) => {
                if installed().is_some_and(|(_, dir)| Command::new(dir.join(EXE)).spawn().is_ok()) {
                    return true;
                }
                self.failed("open");
            }
            _ => {}
        }
        false
    }

    fn prepare(&mut self, package: Package, language: String) {
        self.phase = Phase::Preparing;
        if let Some((own, bytes)) = &self.options.bundled
            && own.version == package.version
        {
            let ready = Message::Prepared(Ok((bytes.clone(), package, language)));
            let _ = self.proxy.send_event(ready);
            return;
        }
        self.work(move |proxy| {
            let result = http::download(&package, |read| {
                let _ = proxy.send_event(Message::Download(read, package.size));
            });
            Message::Prepared(result.map(|bytes| (Arc::new(bytes), package, language)))
        });
    }

    fn list(&mut self, online: Result<Vec<Package>>) {
        let connected = online.is_ok();
        if let Ok(list) = online {
            self.packages = list;
        }
        if let Some((package, _)) = &self.options.bundled {
            catalog::include(&mut self.packages, package.clone());
        }
        let standard = default_dir(&self.root);
        let (installed, current) = installed().unzip();
        // An old setup would leave a second copy next to a moved one.
        if current
            .as_ref()
            .is_some_and(|dir| !dir.as_os_str().eq_ignore_ascii_case(&standard))
        {
            self.packages.retain(|p| folder::movable(&p.version));
        }
        let versions: Vec<_> = self.packages.iter().map(|p| &p.version).collect();
        let movable: Vec<_> = versions.iter().filter(|v| folder::movable(v)).collect();
        let data = json!({
            "versions": versions, "movable": movable, "online": connected,
            "installed": installed, "current": current, "standard": standard,
            "language": self.language(),
        });
        self.page("catalog", &[data]);
    }

    /// Update the phase and the page. Returns true to exit.
    fn handle(&mut self, message: Message) -> bool {
        match message {
            Message::Request(request) => return self.request(request),
            Message::Versions(result) => {
                self.phase = Phase::Ready;
                self.list(result);
            }
            Message::Picked(picked) => {
                self.phase = Phase::Ready;
                match picked.as_deref().map(folder::destination) {
                    None => (),
                    Some(Ok(path)) => {
                        self.page("chosen", &[json!(path)]);
                        self.chosen = Some(path);
                    }
                    Some(Err(error)) => self.failed(error),
                }
            }
            Message::Download(read, total) => {
                self.page("downloaded", &[json!(read), json!(total)]);
            }
            Message::Prepared(Ok((bytes, package, language))) => {
                // Closing during the network request cancels before this handoff.
                self.phase = Phase::Installing;
                self.page("preparing", &[]);
                let root = self.root.clone();
                let chosen = self
                    .chosen
                    .clone()
                    .filter(|_| folder::movable(&package.version) && installed().is_none());
                self.work(move |proxy| {
                    Message::Finished(install(
                        &root,
                        chosen.as_deref(),
                        package,
                        &bytes,
                        &language,
                        proxy,
                    ))
                });
            }
            Message::Installing => self.page("installing", &[]),
            Message::Finished(Ok(saved)) => {
                self.phase = Phase::Complete;
                self.page("complete", &[json!(saved)]);
            }
            Message::Removed(Ok(())) => {
                self.phase = Phase::Complete;
                self.page("removed", &[]);
            }
            Message::Prepared(Err(error))
            | Message::Finished(Err(error))
            | Message::Removed(Err(error)) => {
                self.phase = Phase::Ready;
                self.failed(error);
            }
        }
        false
    }
}

pub fn run() -> std::result::Result<(), String> {
    let options = Options::parse(env::args().skip(1));
    let root =
        PathBuf::from(env::var_os("LOCALAPPDATA").ok_or("LOCALAPPDATA unavailable")?).join("VRCQ");
    let event_loop = EventLoopBuilder::<Message>::with_user_event().build();
    let window = WindowBuilder::new()
        .with_title("VRCQ Setup")
        .with_window_icon(Icon::from_rgba(logo::pixels(), 64, 64).ok())
        .with_inner_size(LogicalSize::new(480., 570.))
        .with_min_inner_size(LogicalSize::new(430., 540.))
        .with_visible(false)
        .build(&event_loop)
        .map_err(|e| e.to_string())?;
    caption_color(&window, window.theme());
    let mut context = WebContext::new(Some(root.join("Installer/View")));
    let loaded = Cell::new(false);
    let proxy = event_loop.create_proxy();
    let requests = proxy.clone();
    let web = WebViewBuilder::new_with_web_context(&mut context)
        .with_html(include_str!(concat!(env!("OUT_DIR"), "/installer.html")))
        .with_navigation_handler(move |uri| {
            uri.starts_with("data:text/html;charset=utf-8;base64,") && !loaded.replace(true)
        })
        .with_new_window_req_handler(|_, _| NewWindowResponse::Deny)
        .with_ipc_handler(move |msg| {
            if msg.body().len() <= 128
                && let Ok(action) = serde_json::from_str(msg.body())
            {
                let _ = requests.send_event(Message::Request(action));
            }
        })
        .build(&window)
        .map_err(|e| format!("WebView2: {e}"))?;
    window.set_visible(true);
    let mut setup = Setup {
        options,
        root,
        window,
        web,
        proxy,
        phase: Phase::Ready,
        packages: Vec::new(),
        chosen: None,
    };
    let mut closing = false;
    event_loop.run(move |event, _, flow| {
        *flow = ControlFlow::Wait;
        let exit = match event {
            Event::WindowEvent {
                event: WindowEvent::ThemeChanged(theme),
                ..
            } => {
                caption_color(&setup.window, theme);
                false
            }
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                if setup.phase == Phase::Installing {
                    // Setup may already be writing files. Reap it and save the language.
                    setup.window.set_visible(false);
                    closing = true;
                    false
                } else {
                    true
                }
            }
            Event::UserEvent(message) => {
                setup.handle(message) || (closing && setup.phase != Phase::Installing)
            }
            _ => false,
        };
        if exit {
            *flow = ControlFlow::Exit;
        }
    })
}
