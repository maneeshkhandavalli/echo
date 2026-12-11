//! Real insertion into a live window. Ignored by default: it opens a small
//! test window, takes focus and types into it.
//! `cargo test --release insert::tests -- --ignored --nocapture --test-threads=1`

use super::*;
use std::path::PathBuf;
use std::process::Command;
use std::time::{Duration, Instant};
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowTextW};

const TARGET_TITLE: &str = "Echo insertion test";
const SENTINEL: &str = "clipboard-before-dictation ✓";

fn foreground_title() -> String {
    let mut buf = [0u16; 256];
    // SAFETY: plain Win32 queries with a correctly sized buffer.
    let n = unsafe { GetWindowTextW(GetForegroundWindow(), &mut buf) };
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}

/// Opens the target window, runs `act` once it has focus, and returns the
/// window's final text and the clipboard text at exit.
fn with_target(act: impl FnOnce()) -> (String, String) {
    let out = std::env::temp_dir().join(format!("echo-insert-{}.txt", std::process::id()));
    let _ = std::fs::remove_file(&out);
    let script = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/support/text-target.ps1");
    let mut child = Command::new("powershell")
        .args(["-NoProfile", "-STA", "-ExecutionPolicy", "Bypass", "-File"])
        .arg(&script)
        .arg("-Out")
        .arg(&out)
        .args(["-Seconds", "5"])
        .spawn()
        .expect("powershell");
    let deadline = Instant::now() + Duration::from_secs(10);
    while foreground_title() != TARGET_TITLE {
        assert!(Instant::now() < deadline, "test window never got focus (now: {:?})", foreground_title());
        std::thread::sleep(Duration::from_millis(50));
    }
    std::thread::sleep(Duration::from_millis(200));
    act();
    child.wait().unwrap();
    let raw = std::fs::read_to_string(&out).expect("target output");
    let _ = std::fs::remove_file(&out);
    let raw = raw.trim_start_matches('\u{feff}');
    let (text, clip) = raw.split_once('\0').unwrap();
    (text.replace("\r\n", "\n"), clip.to_owned())
}

const SAMPLE: &str = "Héllo wörld — 日本語 🎤 naïve\nSecond line.";

#[test]
#[ignore = "drives a real window"]
fn paste_inserts_exact_text_and_restores_clipboard() {
    clipboard::set_text(SENTINEL, false).unwrap();
    let (text, clip) = with_target(|| insert_text(SAMPLE, InsertionMethod::Paste, true).unwrap());
    assert_eq!(text, SAMPLE);
    assert_eq!(clip, SENTINEL, "clipboard was not restored");
}

#[test]
#[ignore = "drives a real window"]
fn typing_inserts_exact_text_without_touching_clipboard() {
    clipboard::set_text(SENTINEL, false).unwrap();
    let (text, clip) = with_target(|| insert_text(SAMPLE, InsertionMethod::Type, true).unwrap());
    assert_eq!(text, SAMPLE);
    assert_eq!(clip, SENTINEL);
}

