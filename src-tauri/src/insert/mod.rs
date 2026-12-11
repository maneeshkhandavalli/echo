//! Delivering text into whichever application has keyboard focus.
//!
//! Strategy (Windows):
//! * **Paste** (default): snapshot every clipboard format, put the text on
//!   the clipboard flagged as excluded from clipboard history / cloud sync,
//!   synthesize Ctrl+V, then restore the snapshot, but only if nothing else
//!   has touched the clipboard in the meantime. Fast for any length of text,
//!   and Unicode-exact because the target app reads UTF-16 directly.
//! * **Type**: synthesize one Unicode key event per UTF-16 unit. Never touches
//!   the clipboard; useful for apps that block paste.
//!
//! Both methods wait for the user to physically release modifier keys first,
//! so a still-held Shift or Win cannot turn Ctrl+V into a different shortcut.

#[cfg(windows)]
mod clipboard;
#[cfg(windows)]
mod keyboard;

use std::time::Duration;

use serde::Serialize;

use crate::settings::InsertionMethod;

#[derive(Debug, thiserror::Error)]
pub enum InsertError {
    #[error("No application has keyboard focus.")]
    NoTarget,
    #[error("Windows blocked the keystrokes. The focused app may be running as administrator.")]
    Blocked,
    #[error("The clipboard is in use by another application.")]
    ClipboardBusy,
    #[error("Text insertion failed: {0}")]
    Failed(String),
    #[error("Text insertion is not supported on this platform.")]
    #[cfg_attr(windows, allow(dead_code))]
    Unsupported,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum InsertOutcome {
    /// The text was delivered to the focused application.
    Inserted,
    /// Delivery failed; the text was left on the clipboard for manual paste.
    CopiedToClipboard,
    /// Delivery failed and the clipboard could not be used either.
    Failed,
}

/// How long the target app gets to read the clipboard before it is restored.
#[cfg(windows)]
const PASTE_SETTLE: Duration = Duration::from_millis(350);
#[cfg(windows)]
const MODIFIER_RELEASE_TIMEOUT: Duration = Duration::from_millis(1500);

/// Inserts `text` into the focused application.
#[cfg(windows)]
pub fn insert_text(text: &str, method: InsertionMethod, restore_clipboard: bool) -> Result<(), InsertError> {
    if text.is_empty() {
        return Ok(());
    }
    if !keyboard::has_foreground_window() {
        return Err(InsertError::NoTarget);
    }
    keyboard::wait_for_modifiers_released(MODIFIER_RELEASE_TIMEOUT);

    match method {
        InsertionMethod::Type => keyboard::type_text(text),
        InsertionMethod::Paste => {
            let snapshot = if restore_clipboard { clipboard::Snapshot::capture().ok() } else { None };
            let sequence = clipboard::set_text(text, true)?;
            // On failure the text stays on the clipboard for a manual paste.
            keyboard::send_paste()?;
            if let Some(snapshot) = snapshot {
                // Restore off-thread so the caller can report success right
                // away; the target app reads the clipboard asynchronously.
                std::thread::spawn(move || {
                    std::thread::sleep(PASTE_SETTLE);
                    if clipboard::sequence_number() == sequence {
                        if let Err(e) = snapshot.restore() {
                            log::warn!("clipboard restore failed: {e}");
                        }
                    } else {
                        log::info!("clipboard changed after paste; not restoring");
                    }
                });
            }
            Ok(())
        }
    }
}

#[cfg(not(windows))]
pub fn insert_text(_text: &str, _method: InsertionMethod, _restore: bool) -> Result<(), InsertError> {
    Err(InsertError::Unsupported)
}

/// Puts text on the clipboard for the user to paste manually. Used as the
/// fallback when insertion fails and for "Copy" buttons in the UI.
#[cfg(windows)]
pub fn copy_to_clipboard(text: &str) -> Result<(), InsertError> {
    clipboard::set_text(text, false).map(|_| ())
}

#[cfg(not(windows))]
pub fn copy_to_clipboard(_text: &str) -> Result<(), InsertError> {
    Err(InsertError::Unsupported)
}

/// Delivers text, falling back to the clipboard so a finished transcription
/// is never silently lost.
pub fn deliver(text: &str, method: InsertionMethod, restore_clipboard: bool) -> (InsertOutcome, Option<InsertError>) {
    match insert_text(text, method, restore_clipboard) {
        Ok(()) => (InsertOutcome::Inserted, None),
        Err(e) => {
            log::warn!("insertion failed: {e}");
            match copy_to_clipboard(text) {
                Ok(()) => (InsertOutcome::CopiedToClipboard, Some(e)),
                Err(_) => (InsertOutcome::Failed, Some(e)),
            }
        }
    }
}

#[cfg(all(test, windows))]
mod tests;
