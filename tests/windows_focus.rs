#![cfg(windows)]
// The Win32 focus fixture stays within its own UI thread. GetActiveWindow and
// SetActiveWindow let it run even when the test runner lacks foreground rights.
// No key events are injected, and no running VRChat client is accessed.
use std::{cell::Cell, ptr::null_mut, thread, time::Duration};
use vrcq::model::FocusKey;
use windows_sys::{
    Win32::{Foundation::HWND, UI::WindowsAndMessaging::*},
    core::w,
};

#[path = "../src/desktop/focus.rs"]
mod focus;
thread_local! { static GAME:Cell<HWND> = const {Cell::new(null_mut())}; }
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetActiveWindow, SetActiveWindow};
struct Focus;
impl Focus {
    fn current() -> HWND {
        unsafe { GetActiveWindow() }
    }
    fn activate(window: HWND) {
        unsafe {
            SetActiveWindow(window);
        }
    }
    fn own() -> bool {
        false
    }
    fn is_game(window: HWND) -> bool {
        GAME.get() == window
    }
}

fn pump(switch: &mut focus::Switch) {
    let mut msg = MSG::default();
    for _ in 0..10 {
        unsafe {
            while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                if !switch.message(&msg) {
                    DispatchMessageW(&msg);
                }
            }
        }
        thread::sleep(Duration::from_millis(8));
    }
}

#[test]
#[ignore = "requires an interactive Windows desktop"]
fn restores_and_switches_between_only_our_two_windows() {
    use windows_sys::Win32::System::Threading::GetCurrentThreadId;
    let make = |caption| unsafe {
        let w = CreateWindowExW(
            0,
            w!("STATIC"),
            caption,
            WS_OVERLAPPEDWINDOW,
            30,
            30,
            220,
            72,
            null_mut(),
            null_mut(),
            null_mut(),
            null_mut(),
        );
        assert!(!w.is_null());
        ShowWindow(w, SW_SHOW);
        w
    };
    let other = make(w!("Other - VRCQ test"));
    let app = make(w!("App - VRCQ test"));
    let game = make(w!("Game - VRCQ test"));
    GAME.set(game);
    let key = FocusKey::parse("Ctrl+Shift+Q").unwrap();
    let mut switch = focus::Switch::new(key);
    switch.attach(app);
    let chord = MSG {
        message: WM_HOTKEY,
        wParam: focus::ID as usize,
        lParam: (0x51 << 16) | 6,
        ..Default::default()
    };
    unsafe {
        ShowWindow(app, SW_MINIMIZE);
        Focus::activate(game);
        switch.refresh();
        pump(&mut switch);
        assert_eq!(Focus::current(), game);
        switch.maintain();
        assert!(!switch.blocked);
        assert!(switch.message(&chord));
        pump(&mut switch);
        assert_eq!(IsIconic(app), 0);
        assert_eq!(Focus::current(), app);
        assert!(switch.message(&chord));
        pump(&mut switch);
        assert_eq!(Focus::current(), game);
        switch.configure(None);
        assert!(!switch.message(&chord));
        switch.configure(FocusKey::parse("Alt+F8").unwrap());
        assert!(!switch.message(&chord));
        switch.configure(key);
        Focus::activate(other);
        switch.refresh();
        pump(&mut switch);
        assert!(!switch.message(&chord));
        assert_eq!(Focus::current(), other);
        drop(switch);
        Focus::activate(game);
        let mut hidden = focus::Switch::new(key);
        PostThreadMessageW(GetCurrentThreadId(), WM_HOTKEY, chord.wParam, chord.lParam);
        assert!(hidden.requested());
        drop(hidden);
        for w in [app, game, other] {
            DestroyWindow(w);
        }
    }
}
