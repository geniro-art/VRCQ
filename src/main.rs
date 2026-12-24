#![cfg_attr(windows, windows_subsystem = "windows")]
#[cfg(any(windows, test))]
mod camera_frame;
#[cfg(windows)]
mod desktop;
#[cfg(windows)]
mod instance;
#[cfg(windows)]
mod logo;
#[cfg(windows)]
mod package;
#[cfg(windows)]
mod startup;
#[cfg(any(windows, test))]
mod update;
fn main() {
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--mcp-stdio")) {
        let Some(dir) = std::env::var_os("LOCALAPPDATA") else {
            eprintln!("Missing LOCALAPPDATA");
            std::process::exit(1);
        };
        if let Err(e) = vrcq::mcp::proxy(&std::path::PathBuf::from(dir).join("VRCQ")) {
            eprintln!("{e}");
            std::process::exit(1);
        }
        return;
    }
    #[cfg(windows)]
    if let Err(err) = desktop::run() {
        vrcq::win32::show_error("VRCQ", &err);
    }
    #[cfg(not(windows))]
    eprintln!("The VRCQ desktop app targets Windows. Use cargo test for the portable engine.");
}
