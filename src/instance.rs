//! Both executables reserve the same per-session event while changing settings.
use std::{
    os::windows::io::{FromRawHandle, OwnedHandle},
    ptr,
};
use vrcq::win32::wide;
use windows_sys::Win32::{
    Foundation::{ERROR_ALREADY_EXISTS, GetLastError},
    System::Threading::CreateEventW,
};

#[cfg(not(test))]
pub const APP: &str = r"Local\VRCQ.Show";
#[cfg(test)]
pub const APP: &str = r"Local\VRCQ.Test.Show";

// An auto-reset event also serves as a lifetime guard in this logon session.
pub fn named_event(name: &str) -> Option<(OwnedHandle, bool)> {
    let name = wide(name);
    // SAFETY: the name is NUL-terminated. Successful handles are owned by this
    // process and dropped exactly once.
    unsafe {
        let handle = CreateEventW(ptr::null(), 0, 0, name.as_ptr());
        if handle.is_null() {
            return None;
        }
        let existing = GetLastError() == ERROR_ALREADY_EXISTS;
        Some((OwnedHandle::from_raw_handle(handle), existing))
    }
}
