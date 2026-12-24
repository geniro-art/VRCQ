//! Both executables reserve the same per-session event while changing settings.
use std::{
    os::windows::io::{FromRawHandle, OwnedHandle},
    ptr,
};
use windows_sys::{
    Win32::{
        Foundation::{ERROR_ALREADY_EXISTS, GetLastError},
        System::Threading::CreateEventW,
    },
    core::{PCWSTR, w},
};

#[cfg(not(test))]
pub const APP: PCWSTR = w!("Local\\VRCQ.Show");
#[cfg(test)]
pub const APP: PCWSTR = w!("Local\\VRCQ.Test.Show");

// An auto-reset event also serves as a lifetime guard in this logon session.
pub fn named_event(name: PCWSTR) -> Option<(OwnedHandle, bool)> {
    // SAFETY: callers pass valid NUL-terminated names; successful handles are
    // owned by this process and dropped exactly once.
    unsafe {
        let handle = CreateEventW(ptr::null(), 0, 0, name);
        if handle.is_null() {
            return None;
        }
        let existing = GetLastError() == ERROR_ALREADY_EXISTS;
        Some((OwnedHandle::from_raw_handle(handle), existing))
    }
}
