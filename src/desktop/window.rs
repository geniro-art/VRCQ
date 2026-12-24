//! Native window chrome: theme, backdrop material and title-bar actions.
use tao::{
    event_loop::ControlFlow,
    platform::windows::WindowExtWindows,
    window::{Icon, ResizeDirection, Theme, Window},
};
use vrcq::model::{Effect, Res, ThemeMode};

pub(super) fn icon() -> Option<Icon> {
    Icon::from_rgba(crate::logo::pixels(), 64, 64).ok()
}
pub(super) fn theme(mode: ThemeMode) -> Option<Theme> {
    match mode {
        ThemeMode::System => None,
        ThemeMode::Light => Some(Theme::Light),
        ThemeMode::Dark => Some(Theme::Dark),
    }
}

// Older Windows releases can refuse the backdrop. In that case the WebView
// draws the same opaque background as the browser preview.
pub(super) fn backdrop(window: &Window, effect: Effect) -> bool {
    use windows_sys::Win32::{Graphics::Dwm::*, UI::Controls::MARGINS};
    let material = match effect {
        Effect::Glass | Effect::LiquidGlass => DWMSBT_TRANSIENTWINDOW,
        Effect::Mica => DWMSBT_MAINWINDOW,
        _ => DWMSBT_NONE,
    };
    let hwnd = window.hwnd() as _;
    let enabled = material != DWMSBT_NONE;
    let margins = MARGINS {
        cxLeftWidth: if enabled { -1 } else { 0 },
        ..Default::default()
    };
    // Both calls synchronously read stack values on the window's UI thread.
    let applied = unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_SYSTEMBACKDROP_TYPE as u32,
            std::ptr::from_ref(&material).cast(),
            size_of_val(&material) as u32,
        ) >= 0
            && DwmExtendFrameIntoClientArea(hwnd, &margins) >= 0
    };
    effect == Effect::Transparent || (enabled && applied)
}

// Keep window operations on the UI thread, outside the OSC worker lock.
pub(super) fn action(window: &Window, name: &str, flow: &mut ControlFlow) -> Res<()> {
    match name {
        "pin" => window.set_always_on_top(!window.is_always_on_top()),
        "minimize" => window.set_minimized(true),
        "maximize" => window.set_maximized(!window.is_maximized()),
        "close" => *flow = ControlFlow::Exit,
        "drag" => window.drag_window().map_err(|e| e.to_string())?,
        // The WebView covers the top edge. Tao keeps the other resize borders.
        "nw" | "n" | "ne" if !window.is_maximized() => {
            let direction = match name {
                "nw" => ResizeDirection::NorthWest,
                "ne" => ResizeDirection::NorthEast,
                _ => ResizeDirection::North,
            };
            window
                .drag_resize_window(direction)
                .map_err(|e| e.to_string())?;
        }
        _ => return Err("Unknown window action".into()),
    }
    Ok(())
}
