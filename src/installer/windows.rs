use super::{catalog::Package, http, instance, logo};
use serde::Deserialize;
use serde_json::json;
use std::{
    cell::Cell,
    env,
    path::{Path, PathBuf},
    process::Command,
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
use vrcq::release::{Result, SETUP, version, windows::launch};
use windows_sys::Win32::Graphics::Dwm::{DWMWA_CAPTION_COLOR, DwmSetWindowAttribute};
use winreg::{RegKey, enums::HKEY_CURRENT_USER};
use wry::{NewWindowResponse, WebContext, WebViewBuilder};

// Match --bg in the WebView while retaining native caption buttons and Snap.
fn caption_color(window: &Window, theme: Theme) {
    let color = u32::from_le_bytes(if theme == Theme::Dark {
        [0x14, 0x19, 0x1e, 0]
    } else {
        [0xfa, 0xfb, 0xfc, 0]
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

fn installed() -> Option<String> {
    let key = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey_with_flags(
            r"Software\Microsoft\Windows\CurrentVersion\Uninstall\VRCQ",
            winreg::enums::KEY_QUERY_VALUE,
        )
        .ok()?;
    let current: String = key.get_value("DisplayVersion").ok()?;
    version(&current).ok()?;
    Some(current)
}

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "lowercase", deny_unknown_fields)]
enum Request {
    List,
    Install { version: String, language: String },
    Open,
}

enum Message {
    Request(Request),
    Versions(Result<Vec<Package>>),
    Download(usize, usize),
    Prepared(Result<Vec<u8>>, Package, String),
    Installing,
    Finished(Result<bool>),
}

#[derive(PartialEq)]
enum Phase {
    Ready,
    Listing,
    Preparing,
    Installing,
    Complete,
}

fn app_path(root: &Path) -> PathBuf {
    root.with_file_name("Programs")
        .join("VRCQ")
        .join("VRCQ.exe")
}

fn install(
    root: &Path,
    package: Package,
    bytes: &[u8],
    language: &str,
    proxy: &EventLoopProxy<Message>,
) -> Result<bool> {
    package.check(bytes)?;
    // A live app could overwrite the language or keep using the previous version.
    let Some((_guard, false)) = instance::named_event(instance::APP) else {
        return Err("running");
    };
    let dir = root.join("Installer");
    let mut child = launch(&dir, bytes, |path| {
        let _ = proxy.send_event(Message::Installing);
        Command::new(path).arg("/S").spawn().map_err(|_| "start")
    })?;
    let status = child.wait().map_err(|_| "install")?;
    let _ = std::fs::remove_file(dir.join(SETUP));
    if !status.success()
        || installed().as_deref() != Some(package.version.as_str())
        || !app_path(root).is_file()
    {
        return Err("install");
    }
    // A malformed settings file must not be reset, or turn a successful install into a retry.
    Ok(Config::set_language(root, language).is_ok())
}

pub fn run() -> std::result::Result<(), String> {
    let root =
        PathBuf::from(env::var_os("LOCALAPPDATA").ok_or("LOCALAPPDATA unavailable")?).join("VRCQ");
    let event_loop = EventLoopBuilder::<Message>::with_user_event().build();
    let window = WindowBuilder::new()
        .with_title("VRCQ Installer")
        .with_window_icon(Icon::from_rgba(logo::pixels(), 64, 64).ok())
        .with_inner_size(LogicalSize::new(480., 540.))
        .with_min_inner_size(LogicalSize::new(430., 500.))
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
                let versions: Vec<_> = packages.iter().map(|p| &p.version).collect();
                let data = json!({"versions": versions, "online":online, "installed":installed()});
                let _ = web.evaluate_script(&format!("window.catalog({data})"));
            }
            Message::Request(Request::Install { version, language })
                if phase == Phase::Ready
                    && let Some(package) =
                        packages.iter().find(|p| p.version == version).cloned()
                    && matches!(language.as_str(), "ja" | "en") =>
            {
                phase = Phase::Preparing;
                let reply = proxy.clone();
                thread::spawn(move || {
                    let result = http::download(&package, |read| {
                        let _ = reply.send_event(Message::Download(read, package.size));
                    });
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
                thread::spawn(move || {
                    let result = install(&root, package, &bytes, &language, &reply);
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
                if Command::new(app_path(&root)).spawn().is_ok() {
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
