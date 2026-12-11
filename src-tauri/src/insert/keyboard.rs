//! Synthesized keyboard input via `SendInput`.

use std::time::{Duration, Instant};

use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_KEYUP,
    KEYEVENTF_UNICODE, SendInput, VIRTUAL_KEY, VK_CONTROL, VK_LCONTROL, VK_LMENU, VK_LSHIFT, VK_LWIN,
    VK_RCONTROL, VK_RETURN, VK_RMENU, VK_RSHIFT, VK_RWIN, VK_SHIFT, VK_V,
};
use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

use super::InsertError;

/// Unicode events sent per `SendInput` batch when typing.
const TYPE_BATCH: usize = 64;

const MODIFIERS: [VIRTUAL_KEY; 8] =
    [VK_LSHIFT, VK_RSHIFT, VK_LCONTROL, VK_RCONTROL, VK_LMENU, VK_RMENU, VK_LWIN, VK_RWIN];

pub fn has_foreground_window() -> bool {
    !unsafe { GetForegroundWindow() }.is_invalid()
}

fn is_down(vk: VIRTUAL_KEY) -> bool {
    (unsafe { GetAsyncKeyState(i32::from(vk.0)) } as u16 & 0x8000) != 0
}

/// Blocks until no modifier key is physically held, or until `timeout`.
pub fn wait_for_modifiers_released(timeout: Duration) {
    let deadline = Instant::now() + timeout;
    while MODIFIERS.iter().any(|&vk| is_down(vk)) {
        if Instant::now() >= deadline {
            log::info!("modifier keys still held; inserting anyway");
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn key(vk: VIRTUAL_KEY, up: bool) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: 0,
                dwFlags: if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) },
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

fn unicode(unit: u16, up: bool) -> INPUT {
    let flags = if up { KEYEVENTF_UNICODE | KEYEVENTF_KEYUP } else { KEYEVENTF_UNICODE };
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT { wVk: VIRTUAL_KEY(0), wScan: unit, dwFlags: flags, time: 0, dwExtraInfo: 0 },
        },
    }
}

fn send(inputs: &[INPUT]) -> Result<(), InsertError> {
    let sent = unsafe { SendInput(inputs, std::mem::size_of::<INPUT>() as i32) };
    if sent as usize == inputs.len() { Ok(()) } else { Err(InsertError::Blocked) }
}

pub fn send_paste() -> Result<(), InsertError> {
    send(&[key(VK_CONTROL, false), key(VK_V, false), key(VK_V, true), key(VK_CONTROL, true)])
}

/// Types text as Unicode key events. Newlines are sent as Shift+Enter, which
/// inserts a line break in chat apps instead of sending the message, and
/// behaves like Enter in editors and word processors.
pub fn type_text(text: &str) -> Result<(), InsertError> {
    let mut batch: Vec<INPUT> = Vec::with_capacity(TYPE_BATCH * 2);
    let flush = |batch: &mut Vec<INPUT>| -> Result<(), InsertError> {
        if !batch.is_empty() {
            send(batch)?;
            batch.clear();
            // Give the target's message loop a moment to keep up.
            std::thread::sleep(Duration::from_millis(5));
        }
        Ok(())
    };

    for c in text.chars() {
        match c {
            '\r' => {}
            '\n' => {
                flush(&mut batch)?;
                send(&[key(VK_SHIFT, false), key(VK_RETURN, false), key(VK_RETURN, true), key(VK_SHIFT, true)])?;
            }
            _ => {
                let mut buf = [0u16; 2];
                // Surrogate pairs: both key-downs, then both key-ups, so the
                // target receives the pair as one character.
                let units = c.encode_utf16(&mut buf);
                batch.extend(units.iter().map(|&u| unicode(u, false)));
                batch.extend(units.iter().map(|&u| unicode(u, true)));
                if batch.len() >= TYPE_BATCH * 2 {
                    flush(&mut batch)?;
                }
            }
        }
    }
    flush(&mut batch)
}
