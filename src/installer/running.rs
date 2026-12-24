//! Close VRCQ before replacing it. Like the in-app updater, wait for a normal
//! exit so the app can release held inputs. Never terminate the process.
use super::instance::{APP, named_event};
use std::{
    os::windows::io::{AsRawHandle, OwnedHandle},
    thread,
    time::{Duration, Instant},
};
use vrcq::release::{Result, windows::EXE};
use windows_sys::{
    Win32::{
        Foundation::{CloseHandle, HWND, LPARAM},
        System::Threading::{
            OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW, SetEvent,
        },
        UI::WindowsAndMessaging::{
            EnumWindows, GetWindowTextW, GetWindowThreadProcessId, IsWindowVisible, PostMessageW,
            WM_CLOSE,
        },
    },
    core::BOOL,
};

fn is_app(pid: u32) -> bool {
    let mut name = [0u16; 1024];
    let mut length = name.len() as u32;
    // SAFETY: the buffer outlives the call, and the handle is closed once.
    let read = unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if process.is_null() {
            return false;
        }
        let read = QueryFullProcessImageNameW(process, 0, name.as_mut_ptr(), &mut length);
        CloseHandle(process);
        read
    };
    read != 0
        && String::from_utf16_lossy(&name[..length as usize])
            .rsplit('\\')
            .next()
            .is_some_and(|base| base.eq_ignore_ascii_case(EXE))
}

// Skip hidden helper windows. Extra VRCQ windows are named "VRCQ · 2" and so on.
unsafe extern "system" fn close_window(window: HWND, count: LPARAM) -> BOOL {
    let mut title = [0u16; 32];
    let mut pid = 0;
    // SAFETY: `count` points to the usize in close_windows for the whole call.
    unsafe {
        let length = GetWindowTextW(window, title.as_mut_ptr(), title.len() as i32);
        let title = String::from_utf16_lossy(&title[..length.max(0) as usize]);
        if IsWindowVisible(window) != 0 && (title == "VRCQ" || title.starts_with("VRCQ · ")) {
            GetWindowThreadProcessId(window, &mut pid);
            if is_app(pid) {
                PostMessageW(window, WM_CLOSE, 0, 0);
                *(count as *mut usize) += 1;
            }
        }
    }
    1
}

fn close_windows() -> usize {
    let mut count = 0usize;
    // SAFETY: EnumWindows calls back synchronously, while `count` is alive.
    unsafe { EnumWindows(Some(close_window), &raw mut count as LPARAM) };
    count
}

/// Returns the guard that keeps VRCQ from starting again during setup.
pub fn close() -> Result<OwnedHandle> {
    let until = Instant::now() + Duration::from_secs(20);
    let mut shown = false;
    loop {
        let open = close_windows();
        let (guard, existing) = named_event(APP).ok_or("running")?;
        if open == 0 && !existing {
            return Ok(guard);
        }
        if open == 0 && !shown {
            // A background instance has no window to close until it is shown.
            unsafe { SetEvent(guard.as_raw_handle()) };
            shown = true;
        }
        drop(guard);
        if Instant::now() >= until {
            return Err("running");
        }
        thread::sleep(Duration::from_millis(200));
    }
}
