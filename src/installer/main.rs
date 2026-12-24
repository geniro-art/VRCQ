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
        use windows_sys::{
            Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MessageBoxW},
            core::w,
        };
        let text: Vec<u16> = message.encode_utf16().chain([0]).collect();
        unsafe {
            MessageBoxW(
                std::ptr::null_mut(),
                text.as_ptr(),
                w!("VRCQ Installer"),
                MB_ICONERROR,
            );
        }
    }
    #[cfg(not(windows))]
    eprintln!("The VRCQ installer targets Windows x64.");
}
