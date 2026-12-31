//! Native window chrome: theme, backdrop material and title-bar actions.
use tao::{
    dpi::{LogicalSize, PhysicalPosition},
    event_loop::ControlFlow,
    platform::windows::WindowExtWindows,
    window::{Icon, ResizeDirection, Theme, Window},
};
use vrcq::model::{Effect, Res, ThemeMode};

pub(super) fn icon() -> Option<Icon> {
    Icon::from_rgba(vrcq::logo::pixels(), 64, 64).ok()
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
pub(super) fn action(
    window: &Window,
    name: &str,
    least: &mut Option<u32>,
    flow: &mut ControlFlow,
) -> Res<()> {
    if let Some(width) = name.strip_prefix("least:") {
        *least = Some(width.parse().map_err(|_| "Expected a width")?);
        settle_least(window, least);
        return Ok(());
    }
    match name {
        "pin" => window.set_always_on_top(!window.is_always_on_top()),
        "minimize" => window.set_minimized(true),
        "maximize" => window.set_maximized(!window.is_maximized()),
        "close" => *flow = ControlFlow::Exit,
        "drag" => window.drag_window().map_err(|e| e.to_string())?,
        // The WebView can cover the native borders on an undecorated window.
        _ => {
            let direction = match name {
                "nw" => ResizeDirection::NorthWest,
                "n" => ResizeDirection::North,
                "ne" => ResizeDirection::NorthEast,
                "e" => ResizeDirection::East,
                "se" => ResizeDirection::SouthEast,
                "s" => ResizeDirection::South,
                "sw" => ResizeDirection::SouthWest,
                "w" => ResizeDirection::West,
                _ => return Err("Unknown window action".into()),
            };
            if !window.is_maximized() {
                window
                    .drag_resize_window(direction)
                    .map_err(|e| e.to_string())?;
            }
        }
    }
    Ok(())
}

pub(super) const LEAST: LogicalSize<f64> = LogicalSize::new(568., 480. + super::TITLEBAR_HEIGHT);

/// Tao resizes the window for a new minimum, which would end its maximized
/// state. So a width set meanwhile waits until the window is restored.
pub(super) fn settle_least(window: &Window, least: &mut Option<u32>) {
    if !window.is_maximized()
        && !window.is_minimized()
        && let Some(width) = least.take()
    {
        set_least(window, width);
    }
}

/// The open pages decide how narrow the window can get. It grows at once if it
/// is narrower, and never past the screen.
fn set_least(window: &Window, width: u32) {
    let scale = window.scale_factor();
    let monitor = window.current_monitor();
    let screen = monitor
        .as_ref()
        .map_or(f64::INFINITY, |m| f64::from(m.size().width) / scale);
    let width = f64::from(width).min(screen).max(LEAST.width);
    window.set_min_inner_size(Some(LogicalSize::new(width, LEAST.height)));
    let size = window.inner_size().to_logical::<f64>(scale);
    if size.width >= width {
        return;
    }
    window.set_inner_size(LogicalSize::new(width, size.height));
    // Keep the right edge on the screen.
    if let (Some(monitor), Ok(at)) = (monitor, window.outer_position()) {
        let right = monitor.position().x + monitor.size().width as i32;
        let x =
            at.x.min(right - (width * scale) as i32)
                .max(monitor.position().x);
        if x < at.x {
            window.set_outer_position(PhysicalPosition::new(x, at.y));
        }
    }
}
