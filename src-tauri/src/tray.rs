//! System tray icon and menu.

use tauri::image::Image;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Wry};

use crate::dictation::{Command, Dictation, DictationStatus, Phase};
use crate::services::SharedServices;

const ID: &str = "echo-tray";

const ICON_IDLE: &[u8] = include_bytes!("../icons/tray/idle.png");
const ICON_RECORDING: &[u8] = include_bytes!("../icons/tray/recording.png");
const ICON_PROCESSING: &[u8] = include_bytes!("../icons/tray/processing.png");

/// Menu items whose text changes with state.
pub struct TrayItems {
    status: MenuItem<Wry>,
    toggle: MenuItem<Wry>,
    copy_last: MenuItem<Wry>,
}

pub fn show_main_window(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        // Order matters: Windows may apply the launcher's start-up show state
        // (e.g. minimized) to the first show, so restore *after* showing.
        let _ = win.show();
        if win.is_minimized().unwrap_or(false) {
            let _ = win.unminimize();
        }
        let _ = win.set_focus();
    }
}

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let status = MenuItem::with_id(app, "status", "Echo is ready", false, None::<&str>)?;
    let toggle = MenuItem::with_id(app, "toggle", "Start dictation", true, None::<&str>)?;
    let copy_last = MenuItem::with_id(app, "copy-last", "Copy last dictation", false, None::<&str>)?;
    let open = MenuItem::with_id(app, "open", "Open Echo", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit Echo", true, None::<&str>)?;
    let sep1 = PredefinedMenuItem::separator(app)?;
    let sep2 = PredefinedMenuItem::separator(app)?;
    let menu = Menu::with_items(app, &[&status, &sep1, &open, &toggle, &copy_last, &sep2, &quit])?;

    TrayIconBuilder::with_id(ID)
        .icon(Image::from_bytes(ICON_IDLE)?)
        .tooltip("Echo")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "open" => show_main_window(app),
            "toggle" => {
                if let Some(d) = app.try_state::<Dictation>() {
                    d.send(Command::Toggle);
                }
            }
            "copy-last" => {
                if let Some(services) = app.try_state::<SharedServices>() {
                    if let Some(text) = services.last_result().text {
                        if let Err(e) = crate::insert::copy_to_clipboard(&text) {
                            log::warn!("copy last failed: {e}");
                        }
                    }
                }
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                show_main_window(tray.app_handle());
            }
        })
        .build(app)?;

    app.manage(TrayItems { status, toggle, copy_last });
    Ok(())
}

fn tray(app: &AppHandle) -> Option<TrayIcon> {
    app.tray_by_id(ID)
}

pub fn update(app: &AppHandle, status: &DictationStatus, has_last: bool) {
    let (label, tooltip, icon) = match status.phase {
        Phase::Recording => ("Recording…", "Echo: recording", ICON_RECORDING),
        Phase::Processing => ("Transcribing…", "Echo: transcribing", ICON_PROCESSING),
        _ => ("Echo is ready", "Echo", ICON_IDLE),
    };
    if let Some(tray) = tray(app) {
        if let Ok(img) = Image::from_bytes(icon) {
            let _ = tray.set_icon(Some(img));
        }
        let _ = tray.set_tooltip(Some(tooltip));
    }
    if let Some(items) = app.try_state::<TrayItems>() {
        let _ = items.status.set_text(label);
        let _ = items
            .toggle
            .set_text(if status.phase == Phase::Recording { "Stop dictation" } else { "Start dictation" });
        let _ = items.copy_last.set_enabled(has_last);
    }
}
