// Window switching is independent of OSC. Register just one chord and release
// it when either of the two windows loses focus to an unrelated application.
use super::Focus;
use std::ptr::null_mut;
use vrcq::model::FocusKey;
use windows_sys::Win32::{
    Foundation::HWND,
    System::Threading::GetCurrentThreadId,
    UI::{
        Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent},
        Input::KeyboardAndMouse::{
            MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, RegisterHotKey, UnregisterHotKey,
        },
        WindowsAndMessaging::{
            EVENT_SYSTEM_FOREGROUND, GetClassNameW, IsIconic, IsWindowVisible, MSG, PM_REMOVE,
            PeekMessageW, PostMessageW, PostThreadMessageW, SW_RESTORE, ShowWindow,
            ShowWindowAsync, WINEVENT_OUTOFCONTEXT, WM_APP, WM_CLOSE, WM_HOTKEY,
        },
    },
};

pub(super) const ID: i32 = 0x5156;
const FOREGROUND: u32 = WM_APP + 0x515;
const EVENT_WINDOW: &str = "Tao Thread Event Target";

// Out-of-context events run on the registering thread. Queue the update so no
// Windows callback reenters a mutable borrow of the UI state.
unsafe extern "system" fn changed(
    _: HWINEVENTHOOK,
    _: u32,
    _: HWND,
    _: i32,
    _: i32,
    _: u32,
    _: u32,
) {
    unsafe {
        PostThreadMessageW(GetCurrentThreadId(), FOREGROUND, 0, 0);
    }
}

pub(super) struct Switch {
    app: HWND,
    game: HWND,
    hook: HWINEVENTHOOK,
    key: Option<FocusKey>,
    registered: bool,
    pub blocked: bool,
}

impl Switch {
    pub fn new(key: Option<FocusKey>) -> Self {
        let mut this = Self {
            app: null_mut(),
            game: null_mut(),
            hook: null_mut(),
            key,
            registered: false,
            blocked: false,
        };
        this.refresh();
        this
    }

    pub fn attach(&mut self, app: HWND) {
        self.app = app;
        self.hook = unsafe {
            SetWinEventHook(
                EVENT_SYSTEM_FOREGROUND,
                EVENT_SYSTEM_FOREGROUND,
                null_mut(),
                Some(changed),
                0,
                0,
                WINEVENT_OUTOFCONTEXT,
            )
        };
        self.refresh();
    }

    pub fn configure(&mut self, key: Option<FocusKey>) {
        if key != self.key {
            self.unregister();
            self.key = key;
            self.blocked = false;
            self.refresh();
        }
    }

    fn unregister(&mut self) {
        if self.registered {
            unsafe {
                UnregisterHotKey(null_mut(), ID);
            }
            self.registered = false;
        }
    }

    fn target(&mut self) -> Option<HWND> {
        let active = Focus::current();
        if active.is_null() {
            return None;
        }
        if active == self.app || Focus::own() {
            // Verify the process again: Windows can recycle an HWND after exit.
            return (!self.game.is_null()
                && Focus::is_game(self.game)
                && unsafe { IsWindowVisible(self.game) } != 0)
                .then_some(self.game);
        }
        if Focus::is_game(active) {
            self.game = active;
            return Some(self.app);
        }
        None
    }

    pub fn refresh(&mut self) {
        let Some(key) = self.key else { return };
        if self.target().is_none() {
            self.unregister();
        } else if !self.registered {
            let mods = MOD_NOREPEAT
                | if key.ctrl { MOD_CONTROL } else { 0 }
                | if key.shift { MOD_SHIFT } else { 0 }
                | if key.alt { MOD_ALT } else { 0 };
            self.registered = unsafe { RegisterHotKey(null_mut(), ID, mods, key.code.into()) } != 0;
            self.blocked = !self.registered;
        }
    }

    pub fn maintain(&mut self) {
        if self.hook.is_null() || self.blocked {
            self.refresh();
        }
    }

    // A background launch has no Tao loop or WebView yet. Only the registered
    // shortcut can request a window, using the usual manual-show path.
    pub fn requested(&mut self) -> bool {
        self.refresh();
        let mut msg = MSG::default();
        while unsafe { PeekMessageW(&mut msg, null_mut(), WM_HOTKEY, WM_HOTKEY, PM_REMOVE) } != 0 {
            if self.matches(&msg) && self.target().is_some() {
                return true;
            }
        }
        false
    }

    fn matches(&self, msg: &MSG) -> bool {
        msg.message == WM_HOTKEY
            && msg.wParam == ID as usize
            && self.registered
            && self
                .key
                .is_some_and(|k| k.code == (msg.lParam >> 16) as u16)
    }

    // Task managers and `taskkill` ask every top-level window to close, or only
    // the first one, which is Tao's invisible event window while the app is
    // minimized. Without it the loop never ends, so close the app instead.
    fn close_helper(&self, msg: &MSG) -> bool {
        if msg.message != WM_CLOSE || self.app.is_null() || msg.hwnd == self.app {
            return false;
        }
        let mut class = [0u16; 32];
        // SAFETY: the buffer outlives the call, and stale handles only fail.
        unsafe {
            let length = GetClassNameW(msg.hwnd, class.as_mut_ptr(), class.len() as i32);
            String::from_utf16_lossy(&class[..length.max(0) as usize]) == EVENT_WINDOW
                && PostMessageW(self.app, WM_CLOSE, 0, 0) != 0
        }
    }

    pub fn message(&mut self, msg: &MSG) -> bool {
        if !msg.hwnd.is_null() {
            return self.close_helper(msg);
        }
        if msg.message == FOREGROUND {
            self.refresh();
            return true;
        }
        if !self.matches(msg) {
            return false;
        }
        if let Some(target) = self.target().filter(|w| !w.is_null()) {
            unsafe {
                if IsIconic(target) != 0 {
                    // Restore our window on this UI thread before activation.
                    if target == self.app {
                        ShowWindow(target, SW_RESTORE);
                    } else {
                        ShowWindowAsync(target, SW_RESTORE);
                    }
                }
                Focus::activate(target);
            }
        }
        true
    }
}

impl Drop for Switch {
    fn drop(&mut self) {
        self.unregister();
        if !self.hook.is_null() {
            unsafe {
                UnhookWinEvent(self.hook);
            }
        }
    }
}
