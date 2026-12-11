//! Keeps native window chrome (title bar) in step with the chosen theme.
//! The web content themes itself from the same setting.

use tauri::{AppHandle, Manager, Runtime};

use crate::settings::Theme;

pub fn apply<R: Runtime>(app: &AppHandle<R>, theme: Theme) {
    let native = match theme {
        Theme::System => None,
        Theme::Light => Some(tauri::Theme::Light),
        Theme::Dark => Some(tauri::Theme::Dark),
    };
    for (_, window) in app.webview_windows() {
        let _ = window.set_theme(native);
    }
}
