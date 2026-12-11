//! Global shortcut registration.
//!
//! Windows `RegisterHotKey` only fires for the exact combination, and it
//! claims that combination system-wide, so other applications never see
//! it. Echo therefore registers just two things: the user's dictation
//! shortcut (always), and Esc, only while a recording is active, so
//! that it can be cancelled without stealing Esc the rest of the time.

use std::str::FromStr;
use std::sync::Mutex;

use tauri::{AppHandle, Manager, Runtime};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Shortcut, ShortcutEvent, ShortcutState};

use crate::dictation::{Command, Dictation};
use crate::error::{AppError, AppResult};

#[derive(Default)]
pub struct HotkeyState {
    main: Mutex<Option<Shortcut>>,
}

fn cancel_shortcut() -> Shortcut {
    Shortcut::new(None, Code::Escape)
}

pub fn parse(spec: &str) -> AppResult<Shortcut> {
    let shortcut = Shortcut::from_str(spec).map_err(|e| AppError::Shortcut(format!("\"{spec}\" is not a valid shortcut ({e})")))?;
    if shortcut.mods.is_empty() && !matches!(shortcut.key, Code::F13 | Code::F14 | Code::F15 | Code::F16 | Code::F17 | Code::F18 | Code::F19 | Code::F20 | Code::F21 | Code::F22 | Code::F23 | Code::F24 | Code::Pause | Code::ScrollLock) {
        // A bare key like "Space" or "A" would make that key unusable in
        // every other application.
        return Err(AppError::Shortcut("Add a modifier such as Ctrl, Alt or Shift.".into()));
    }
    Ok(shortcut)
}

/// Shortcut event handler installed on the plugin.
pub fn handle<R: Runtime>(app: &AppHandle<R>, shortcut: &Shortcut, event: ShortcutEvent) {
    let Some(dictation) = app.try_state::<Dictation>() else { return };
    if *shortcut == cancel_shortcut() {
        if event.state == ShortcutState::Pressed {
            dictation.send(Command::Cancel);
        }
        return;
    }
    let is_main = app
        .try_state::<HotkeyState>()
        .and_then(|s| s.main.lock().ok().map(|m| m.as_ref() == Some(shortcut)))
        .unwrap_or(false);
    if is_main {
        dictation.send(match event.state {
            ShortcutState::Pressed => Command::Press,
            ShortcutState::Released => Command::Release,
        });
    }
}

/// Registers `spec` as the dictation shortcut, replacing the previous one.
/// On failure the previous shortcut stays active. Must not be called from
/// the main thread.
pub fn apply<R: Runtime>(app: &AppHandle<R>, spec: &str) -> AppResult<()> {
    let shortcut = parse(spec)?;
    let state = app.state::<HotkeyState>();
    let mut current = state.main.lock().map_err(|_| AppError::Shortcut("state poisoned".into()))?;
    if current.as_ref() == Some(&shortcut) {
        return Ok(());
    }
    let gs = app.global_shortcut();
    gs.register(shortcut).map_err(|e| {
        AppError::Shortcut(format!("{spec} is already used by another application ({e})."))
    })?;
    if let Some(old) = current.take() {
        let _ = gs.unregister(old);
    }
    *current = Some(shortcut);
    log::info!("dictation shortcut set to {spec}");
    Ok(())
}

/// Claims Esc only while recording.
pub fn set_cancel_enabled<R: Runtime>(app: &AppHandle<R>, enabled: bool) {
    let gs = app.global_shortcut();
    let shortcut = cancel_shortcut();
    let result = if enabled { gs.register(shortcut) } else { gs.unregister(shortcut) };
    if let Err(e) = result {
        log::debug!("cancel shortcut {}: {e}", if enabled { "register" } else { "unregister" });
    }
}
