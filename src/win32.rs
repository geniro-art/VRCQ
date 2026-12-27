//! Small Win32 helpers shared by the desktop app and the installer.
use windows_sys::Win32::{
    Foundation::CloseHandle,
    System::Threading::{
        OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
    },
    UI::WindowsAndMessaging::{MB_ICONERROR, MessageBoxW},
};

/// UTF-16 with the terminating NUL that Win32 expects.
pub fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

pub fn show_error(title: &str, text: &str) {
    // SAFETY: both strings are NUL-terminated and outlive the modal call.
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            wide(text).as_ptr(),
            wide(title).as_ptr(),
            MB_ICONERROR,
        );
    }
}

/// Whether the process runs an executable with this file name.
pub fn process_is(pid: u32, exe: &str) -> bool {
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
            .is_some_and(|base| base.eq_ignore_ascii_case(exe))
}
