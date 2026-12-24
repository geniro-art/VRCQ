use super::{
    catalog::{self, Package},
    folder, http, logo, running,
};
use serde::Deserialize;
use serde_json::json;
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
use wry::{NewWindowResponse, WebContext, WebViewBuilder};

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
    Prepared(Result<Arc<Vec<u8>>>, Package, String),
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

pub fn run() -> std::result::Result<(), String> {
    let mut bundled = None;
    let mut removing = None;
    let mut confirmed = false;
    for arg in env::args().skip(1) {
        if let Some(path) = arg.strip_prefix("--setup=") {
            bundled = std::fs::read(path)
                .ok()
                .map(|bytes| (Package::bundled(&bytes), Arc::new(bytes)));
        } else if let Some(path) = arg.strip_prefix("--uninstall=") {
            removing = Some(PathBuf::from(path));
        } else if arg == "--confirmed" {
            confirmed = true;
        }
    }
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
    let mut phase = Phase::Ready;
    let mut packages: Vec<Package> = Vec::new();
    let mut chosen: Option<String> = None;
    let mut closing = false;
    event_loop.run(move |event, _, flow| {
        *flow = ControlFlow::Wait;
        let message = match event {
            Event::WindowEvent {
                event: WindowEvent::ThemeChanged(theme),
                ..
            } => {
                caption_color(&window, theme);
                return;
            }
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                if phase == Phase::Installing {
                    // Setup may already be writing files. Reap it and save the language.
                    window.set_visible(false);
                    closing = true;
                } else {
                    *flow = ControlFlow::Exit;
                }
                return;
            }
            Event::UserEvent(message) => message,
            _ => return,
        };
        match message {
            Message::Request(Request::List)
                if phase == Phase::Ready
                    && let Some(dir) = &removing =>
            {
                let language = Config::load(&root).map(|c| c.locale).unwrap_or_default();
                let data = json!({
                    "folder": dir, "version": installed().map(|(version, _)| version),
                    "language": language, "start": std::mem::take(&mut confirmed),
                });
                let _ = web.evaluate_script(&format!("window.removal({data})"));
            }
            Message::Request(Request::Uninstall)
                if phase == Phase::Ready
                    && let Some(dir) = removing.clone() =>
            {
                phase = Phase::Installing;
                let reply = proxy.clone();
                thread::spawn(move || {
                    let _ = reply.send_event(Message::Removed(uninstall(&dir)));
                });
            }
            Message::Removed(result) => {
                phase = if result.is_ok() {
                    Phase::Complete
                } else {
                    Phase::Ready
                };
                let script = match result {
                    Ok(()) => "window.removed()".into(),
                    Err(error) => format!("window.failed({})", json!(error)),
                };
                let _ = web.evaluate_script(&script);
            }
            Message::Request(Request::Close) if phase == Phase::Complete => {
                *flow = ControlFlow::Exit;
            }
            Message::Request(Request::List) if phase == Phase::Ready => {
                phase = Phase::Listing;
                let reply = proxy.clone();
                thread::spawn(move || {
                    let _ = reply.send_event(Message::Versions(http::versions()));
                });
            }
            Message::Versions(result) => {
                phase = Phase::Ready;
                let online = result.is_ok();
                if let Ok(list) = result {
                    packages = list;
                }
                if let Some((package, _)) = &bundled {
                    catalog::include(&mut packages, package.clone());
                }
                let standard = default_dir(&root);
                let (installed, current) = installed().unzip();
                // An old setup would leave a second copy next to a moved one.
                if current
                    .as_ref()
                    .is_some_and(|dir| !dir.as_os_str().eq_ignore_ascii_case(&standard))
                {
                    packages.retain(|p| folder::movable(&p.version));
                }
                let versions: Vec<_> = packages.iter().map(|p| &p.version).collect();
                let movable: Vec<_> = versions.iter().filter(|v| folder::movable(v)).collect();
                let data = json!({
                    "versions": versions, "movable": movable, "online": online,
                    "installed": installed, "current": current, "standard": standard,
                    "language": Config::load(&root).map(|c| c.locale).unwrap_or_default(),
                });
                let _ = web.evaluate_script(&format!("window.catalog({data})"));
            }
            Message::Request(Request::Browse) if phase == Phase::Ready && installed().is_none() => {
                phase = Phase::Browsing;
                let reply = proxy.clone();
                let owner = window.hwnd();
                let start = chosen
                    .as_ref()
                    .map_or_else(|| default_dir(&root), PathBuf::from);
                thread::spawn(move || {
                    let _ = reply.send_event(Message::Picked(folder::pick(owner, &start)));
                });
            }
            Message::Picked(picked) => {
                phase = Phase::Ready;
                let script = match picked.as_deref().map(folder::destination) {
                    None => return,
                    Some(Ok(path)) => {
                        let script = format!("window.chosen({})", json!(path));
                        chosen = Some(path);
                        script
                    }
                    Some(Err(error)) => format!("window.failed({})", json!(error)),
                };
                let _ = web.evaluate_script(&script);
            }
            Message::Request(Request::Install { version, language })
                if phase == Phase::Ready
                    && let Some(package) =
                        packages.iter().find(|p| p.version == version).cloned()
                    && matches!(language.as_str(), "ja" | "en") =>
            {
                phase = Phase::Preparing;
                let reply = proxy.clone();
                if let Some((own, bytes)) = &bundled
                    && own.version == package.version
                {
                    let _ =
                        reply.send_event(Message::Prepared(Ok(bytes.clone()), package, language));
                    return;
                }
                thread::spawn(move || {
                    let result = http::download(&package, |read| {
                        let _ = reply.send_event(Message::Download(read, package.size));
                    });
                    let result = result.map(Arc::new);
                    let _ = reply.send_event(Message::Prepared(result, package, language));
                });
            }
            Message::Download(read, total) => {
                let _ = web.evaluate_script(&format!("window.downloaded({read},{total})"));
            }
            Message::Prepared(Ok(bytes), package, language) => {
                // Closing during the network request cancels before this handoff.
                phase = Phase::Installing;
                let _ = web.evaluate_script("window.preparing()");
                let reply = proxy.clone();
                let root = root.clone();
                let chosen = chosen
                    .clone()
                    .filter(|_| folder::movable(&package.version) && installed().is_none());
                thread::spawn(move || {
                    let result =
                        install(&root, chosen.as_deref(), package, &bytes, &language, &reply);
                    let _ = reply.send_event(Message::Finished(result));
                });
            }
            Message::Installing => {
                let _ = web.evaluate_script("window.installing()");
            }
            Message::Finished(Ok(saved)) => {
                phase = Phase::Complete;
                let _ = web.evaluate_script(&format!("window.complete({saved})"));
            }
            Message::Prepared(Err(error), _, _) | Message::Finished(Err(error)) => {
                phase = Phase::Ready;
                let _ = web.evaluate_script(&format!("window.failed({})", json!(error)));
            }
            Message::Request(Request::Open) if phase == Phase::Complete => {
                if installed().is_some_and(|(_, dir)| Command::new(dir.join(EXE)).spawn().is_ok()) {
                    *flow = ControlFlow::Exit;
                } else {
                    let _ = web.evaluate_script("window.failed('open')");
                }
            }
            Message::Request(_) => {}
        }
        if closing && phase != Phase::Installing {
            *flow = ControlFlow::Exit;
        }
    })
}
