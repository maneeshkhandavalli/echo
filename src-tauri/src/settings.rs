//! User preferences, persisted as JSON in the app config directory.
//!
//! Every field has a default so older/partial files keep loading after
//! upgrades (`#[serde(default)]`). Writes are atomic (temp file + rename).

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::{AppError, AppResult};

pub const DEFAULT_HOTKEY: &str = "Ctrl+Shift+Space";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RecordingMode {
    /// Record while the shortcut is held.
    PushToTalk,
    /// Press once to start, again to stop.
    Toggle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum InsertionMethod {
    /// Place text on the clipboard, send Ctrl+V, then restore the clipboard.
    Paste,
    /// Synthesize Unicode keystrokes. Never touches the clipboard.
    Type,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Theme {
    System,
    Light,
    Dark,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct TextSettings {
    /// Capitalize the first letter of each dictation.
    pub capitalize_first: bool,
    /// Remove hesitation sounds such as "um" and "uh".
    pub remove_fillers: bool,
    /// "new line" / "new paragraph" become line breaks.
    pub spoken_line_breaks: bool,
    /// "comma", "period", "question mark" … become punctuation.
    pub spoken_punctuation: bool,
    /// Append a space so consecutive dictations don't run together.
    pub trailing_space: bool,
}

impl Default for TextSettings {
    fn default() -> Self {
        Self {
            capitalize_first: true,
            remove_fillers: true,
            spoken_line_breaks: true,
            spoken_punctuation: false,
            trailing_space: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Replacement {
    pub from: String,
    pub to: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub hotkey: String,
    pub mode: RecordingMode,
    /// Input device name; `None` follows the system default.
    pub microphone: Option<String>,
    /// Selected model id from the catalog.
    pub model_id: Option<String>,
    /// ISO-639-1 code, or "auto" for detection (multilingual models only).
    pub language: String,
    pub text: TextSettings,
    /// Terms the recognizer should prefer and whose casing is enforced.
    pub vocabulary: Vec<String>,
    /// Literal, whole-word replacements applied after transcription.
    pub replacements: Vec<Replacement>,
    pub insertion: InsertionMethod,
    pub restore_clipboard: bool,
    pub launch_at_startup: bool,
    pub theme: Theme,
    pub sounds: bool,
    pub show_indicator: bool,
    pub history_enabled: bool,
    /// Delete history entries older than this many days. `None` keeps forever.
    pub history_retention_days: Option<u32>,
    /// Use the beam-search decoder: slightly more accurate, noticeably slower.
    pub high_accuracy: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            hotkey: DEFAULT_HOTKEY.to_owned(),
            mode: RecordingMode::PushToTalk,
            microphone: None,
            model_id: None,
            language: "en".to_owned(),
            text: TextSettings::default(),
            vocabulary: Vec::new(),
            replacements: Vec::new(),
            insertion: InsertionMethod::Paste,
            restore_clipboard: true,
            launch_at_startup: false,
            theme: Theme::System,
            sounds: true,
            show_indicator: true,
            history_enabled: true,
            history_retention_days: Some(30),
            high_accuracy: false,
        }
    }
}

impl Settings {
    /// Normalizes user input so the rest of the app can trust the values.
    pub fn sanitized(mut self) -> Self {
        self.hotkey = self.hotkey.trim().to_owned();
        if self.hotkey.is_empty() {
            self.hotkey = DEFAULT_HOTKEY.to_owned();
        }
        self.language = self.language.trim().to_lowercase();
        if self.language.is_empty() {
            self.language = "en".to_owned();
        }
        let mut seen = std::collections::HashSet::new();
        self.vocabulary = self
            .vocabulary
            .into_iter()
            .map(|t| t.trim().to_owned())
            .filter(|t| !t.is_empty() && seen.insert(t.to_lowercase()))
            .collect();
        self.replacements = self
            .replacements
            .into_iter()
            .map(|r| Replacement { from: r.from.trim().to_owned(), to: r.to.trim().to_owned() })
            .filter(|r| !r.from.is_empty())
            .collect();
        if let Some(0) = self.history_retention_days {
            self.history_retention_days = None;
        }
        self
    }
}

/// Loads and saves [`Settings`] at a fixed path.
pub struct SettingsStore {
    path: PathBuf,
}

impl SettingsStore {
    pub fn new(dir: &Path) -> Self {
        Self { path: dir.join("settings.json") }
    }

    /// Loads settings, falling back to defaults when the file is missing.
    /// A corrupt file is preserved as `settings.json.bak` rather than lost.
    pub fn load(&self) -> Settings {
        match fs::read_to_string(&self.path) {
            Ok(raw) => match serde_json::from_str::<Settings>(&raw) {
                Ok(s) => s.sanitized(),
                Err(e) => {
                    log::warn!("settings file is invalid ({e}); using defaults");
                    let _ = fs::rename(&self.path, self.path.with_extension("json.bak"));
                    Settings::default()
                }
            },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Settings::default(),
            Err(e) => {
                log::warn!("could not read settings ({e}); using defaults");
                Settings::default()
            }
        }
    }

    pub fn save(&self, settings: &Settings) -> AppResult<()> {
        if let Some(dir) = self.path.parent() {
            fs::create_dir_all(dir)?;
        }
        let json = serde_json::to_string_pretty(settings)
            .map_err(|e| AppError::Settings(e.to_string()))?;
        let tmp = self.path.with_extension("json.tmp");
        fs::write(&tmp, json)?;
        fs::rename(&tmp, &self.path)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_fields_use_defaults() {
        let s: Settings = serde_json::from_str(r#"{"hotkey":"Alt+F9"}"#).unwrap();
        assert_eq!(s.hotkey, "Alt+F9");
        assert_eq!(s.mode, RecordingMode::PushToTalk);
        assert!(s.text.capitalize_first);
    }

    #[test]
    fn sanitize_dedupes_vocabulary_case_insensitively() {
        let s = Settings {
            vocabulary: vec![" Rust ".into(), "rust".into(), "".into(), "Tauri".into()],
            hotkey: "  ".into(),
            history_retention_days: Some(0),
            ..Settings::default()
        }
        .sanitized();
        assert_eq!(s.vocabulary, vec!["Rust", "Tauri"]);
        assert_eq!(s.hotkey, DEFAULT_HOTKEY);
        assert_eq!(s.history_retention_days, None);
    }

    #[test]
    fn round_trip_and_corrupt_file_recovery() {
        let dir = tempfile::tempdir().unwrap();
        let store = SettingsStore::new(dir.path());
        assert_eq!(store.load(), Settings::default());

        let custom = Settings { language: "de".into(), ..Settings::default() };
        store.save(&custom).unwrap();
        assert_eq!(store.load(), custom);

        fs::write(dir.path().join("settings.json"), "{not json").unwrap();
        assert_eq!(store.load(), Settings::default());
        assert!(dir.path().join("settings.json.bak").exists());
    }
}
