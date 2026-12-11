//! The floating recording indicator.
//!
//! The indicator is a small transparent, always-on-top, click-through window
//! that is shown once without activation and then stays put; the frontend
//! animates the pill in and out. It must never take keyboard focus,
//! because focus decides where the dictated text goes. On Windows this is
//! guaranteed with `WS_EX_NOACTIVATE` and `SW_SHOWNOACTIVATE`.

use tauri::{AppHandle, Manager, Runtime, WebviewWindow};

pub const LABEL: &str = "indicator";
/// Distance from the bottom of the work area, in physical pixels at 100 %.
const BOTTOM_MARGIN: f64 = 72.0;

pub fn window<R: Runtime>(app: &AppHandle<R>) -> Option<WebviewWindow<R>> {
    app.get_webview_window(LABEL)
}

pub fn init<R: Runtime>(app: &AppHandle<R>) {
    let Some(win) = window(app) else { return };
    let _ = win.set_ignore_cursor_events(true);
    #[cfg(windows)]
    win32::make_non_activating(&win);
    position_near_focus(app);
    #[cfg(windows)]
    win32::show_without_focus(&win);
    #[cfg(not(windows))]
    let _ = win.show();
}

/// Moves the indicator to the bottom-centre of the monitor the user is
/// working on (the one containing the foreground window).
pub fn position_near_focus<R: Runtime>(app: &AppHandle<R>) {
    let Some(win) = window(app) else { return };
    #[cfg(windows)]
    {
        let Some(work) = win32::foreground_work_area() else { return };
        let Ok(size) = win.outer_size() else { return };
        let scale = win.scale_factor().unwrap_or(1.0);
        let x = work.left + (work.right - work.left - size.width as i32) / 2;
        let y = work.bottom - size.height as i32 - (BOTTOM_MARGIN * scale) as i32;
        win32::move_without_focus(&win, x, y);
    }
    #[cfg(not(windows))]
    let _ = win;
}

#[cfg(windows)]
mod win32 {
    use tauri::{Runtime, WebviewWindow};
    use windows::Win32::Foundation::{HWND, RECT};
    use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTOPRIMARY, MONITORINFO, MonitorFromWindow};
    use windows::Win32::UI::WindowsAndMessaging::{
        GWL_EXSTYLE, GetForegroundWindow, GetWindowLongPtrW, HWND_TOPMOST, SW_SHOWNOACTIVATE, SWP_NOACTIVATE,
        SWP_NOSIZE, SetWindowLongPtrW, SetWindowPos, ShowWindow, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
        WS_EX_TOPMOST, WS_EX_TRANSPARENT,
    };

    fn hwnd<R: Runtime>(win: &WebviewWindow<R>) -> Option<HWND> {
        win.hwnd().ok().map(|h| HWND(h.0))
    }

    pub fn make_non_activating<R: Runtime>(win: &WebviewWindow<R>) {
        let Some(h) = hwnd(win) else { return };
        unsafe {
            let style = GetWindowLongPtrW(h, GWL_EXSTYLE);
            let extra = (WS_EX_NOACTIVATE.0 | WS_EX_TOOLWINDOW.0 | WS_EX_TOPMOST.0 | WS_EX_TRANSPARENT.0) as isize;
            SetWindowLongPtrW(h, GWL_EXSTYLE, style | extra);
        }
    }

    pub fn show_without_focus<R: Runtime>(win: &WebviewWindow<R>) {
        if let Some(h) = hwnd(win) {
            unsafe {
                let _ = ShowWindow(h, SW_SHOWNOACTIVATE);
            }
        }
    }

    pub fn move_without_focus<R: Runtime>(win: &WebviewWindow<R>, x: i32, y: i32) {
        if let Some(h) = hwnd(win) {
            unsafe {
                let _ = SetWindowPos(h, Some(HWND_TOPMOST), x, y, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE);
            }
        }
    }

    pub fn foreground_work_area() -> Option<RECT> {
        unsafe {
            let monitor = MonitorFromWindow(GetForegroundWindow(), MONITOR_DEFAULTTOPRIMARY);
            let mut info = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
            GetMonitorInfoW(monitor, &mut info).as_bool().then_some(info.rcWork)
        }
    }
}
