//! Which process owns the foreground window. Tests replace this for `focus`.
use windows_sys::Win32::{
    Foundation::{CloseHandle, HWND},
    System::Threading::{
        OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
    },
    UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId, SetForegroundWindow},
};

#[derive(Default)]
pub(super) struct Focus {
    window: usize,
    pub pid: u32,
    game: bool,
}
impl Focus {
    // Only query the filename when the foreground process changes. No title,
    // typed text, or system-wide keyboard hooks are used.
    pub fn game(&mut self) -> bool {
        unsafe {
            let w = GetForegroundWindow();
            let mut pid = 0;
            GetWindowThreadProcessId(w, &mut pid);
            if self.window == w as usize && self.pid == pid {
                return self.game;
            }
            self.window = w as usize;
            self.pid = pid;
            self.game = Self::process_is_game(pid);
            self.game
        }
    }
    pub fn current() -> HWND {
        unsafe { GetForegroundWindow() }
    }
    pub fn activate(window: HWND) {
        unsafe {
            SetForegroundWindow(window);
        }
    }
    pub fn is_game(window: HWND) -> bool {
        let mut pid = 0;
        unsafe {
            GetWindowThreadProcessId(window, &mut pid);
        }
        Self::process_is_game(pid)
    }
    fn process_is_game(pid: u32) -> bool {
        let mut game = false;
        unsafe {
            let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if !process.is_null() {
                let mut name = [0u16; 1024];
                let mut length = name.len() as u32;
                if QueryFullProcessImageNameW(process, 0, name.as_mut_ptr(), &mut length) != 0 {
                    game = String::from_utf16_lossy(&name[..length as usize])
                        .rsplit('\\')
                        .next()
                        .is_some_and(|base| base.eq_ignore_ascii_case("VRChat.exe"));
                }
                CloseHandle(process);
            }
        }
        game
    }
}
