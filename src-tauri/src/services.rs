//! Long-lived services shared by the controller, commands and UI glue.

use std::sync::{Arc, Mutex, RwLock};

use serde::Serialize;
use tauri::{AppHandle, Emitter};

use crate::dictation::StatusHub;
use crate::engine::EngineWorker;
use crate::history::History;
use crate::models::{ModelStore, catalog};
use crate::settings::{Settings, SettingsStore};

pub mod events {
    pub const DICTATION_STATUS: &str = "dictation://status";
    pub const AUDIO_LEVEL: &str = "audio://level";
    pub const ENGINE_STATUS: &str = "engine://status";
    pub const MODEL_PROGRESS: &str = "models://progress";
    pub const MODELS_CHANGED: &str = "models://changed";
    pub const HISTORY_CHANGED: &str = "history://changed";
    pub const SETTINGS_CHANGED: &str = "settings://changed";
}

/// The most recent completed transcription, kept in memory regardless of
/// history settings so it can always be copied again from the tray.
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LastResult {
    pub text: Option<String>,
    /// Whether audio from a failed transcription is held for a retry.
    pub can_retry: bool,
}

#[derive(Default)]
pub struct Recovery {
    pub last_text: Option<String>,
    /// 16 kHz audio of the last *failed* job, held in memory only.
    pub retry_audio: Option<Vec<f32>>,
}

pub struct Services {
    pub app: AppHandle,
    pub settings: RwLock<Settings>,
    pub settings_store: SettingsStore,
    pub engine: EngineWorker,
    pub models: ModelStore,
    pub history: Option<History>,
    pub status: StatusHub,
    pub recovery: Mutex<Recovery>,
    /// Set when the configured shortcut could not be registered.
    pub hotkey_error: Mutex<Option<String>>,
    pub data_dir: std::path::PathBuf,
}

pub type SharedServices = Arc<Services>;

impl Services {
    pub fn settings(&self) -> Settings {
        self.settings.read().map(|s| s.clone()).unwrap_or_default()
    }

    pub fn emit<S: Serialize + Clone>(&self, event: &str, payload: S) {
        if let Err(e) = self.app.emit(event, payload) {
            log::debug!("emit {event} failed: {e}");
        }
    }

    pub fn last_result(&self) -> LastResult {
        let r = self.recovery.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        LastResult { text: r.last_text.clone(), can_retry: r.retry_audio.is_some() }
    }

    /// Loads the configured model, or the first installed one if the
    /// configured model is missing. Returns the id that is being loaded.
    pub fn load_selected_model(&self) -> Option<String> {
        let settings = self.settings();
        let spec = settings
            .model_id
            .as_deref()
            .and_then(catalog::find)
            .filter(|m| self.models.is_installed(m))
            .or_else(|| catalog::CATALOG.iter().find(|m| self.models.is_installed(m)))?;

        if settings.model_id.as_deref() != Some(spec.id) {
            self.update_settings(|s| s.model_id = Some(spec.id.to_owned()));
        }
        let status = self.engine.status();
        let already = status.model_id.as_deref() == Some(spec.id)
            && matches!(status.state, crate::engine::LoadState::Ready | crate::engine::LoadState::Loading);
        if !already {
            self.engine.load(spec.id.to_owned(), spec.engine, self.models.path_for(spec));
        }
        Some(spec.id.to_owned())
    }

    /// Applies a change, persists it and notifies the UI.
    pub fn update_settings(&self, f: impl FnOnce(&mut Settings)) -> Settings {
        let updated = {
            let mut guard = self.settings.write().unwrap_or_else(std::sync::PoisonError::into_inner);
            let mut next = guard.clone();
            f(&mut next);
            *guard = next.sanitized();
            guard.clone()
        };
        if let Err(e) = self.settings_store.save(&updated) {
            log::error!("failed to save settings: {e}");
        }
        self.emit(events::SETTINGS_CHANGED, updated.clone());
        updated
    }

    pub fn notify_history_changed(&self) {
        self.emit(events::HISTORY_CHANGED, ());
    }
}
