//! Which process owns the foreground window. Tests replace this for `focus`.
use windows_sys::Win32::{
    Foundation::HWND,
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
    /// Whether one of this program's own windows is in front.
    pub fn own() -> bool {
        let mut pid = 0;
        unsafe { GetWindowThreadProcessId(GetForegroundWindow(), &mut pid) };
        pid == std::process::id()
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
        vrcq::win32::process_is(pid, "VRChat.exe")
    }
}
