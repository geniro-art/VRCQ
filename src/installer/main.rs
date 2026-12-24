#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(any(windows, test))]
mod catalog;
#[cfg(any(windows, test))]
mod folder;
#[cfg(windows)]
mod http;
#[cfg(windows)]
#[path = "../instance.rs"]
mod instance;
#[cfg(windows)]
#[path = "../logo.rs"]
mod logo;
#[cfg(windows)]
mod running;
#[cfg(windows)]
mod windows;

fn main() {
    #[cfg(windows)]
    if let Err(message) = windows::run() {
        vrcq::win32::show_error("VRCQ Setup", &message);
    }
    #[cfg(not(windows))]
    eprintln!("The VRCQ installer targets Windows x64.");
}
