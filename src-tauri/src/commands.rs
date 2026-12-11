//! Commands invoked by the frontend.
//!
//! All commands are `async` so they run on the async runtime instead of the
//! main (UI) thread: several of them block briefly on work that itself
//! needs the main thread (shortcut registration).

use serde::Serialize;
use tauri::{AppHandle, State};
use tauri_plugin_autostart::ManagerExt;

use crate::audio::{self, InputDevice};
use crate::dictation::{Command, Dictation, DictationStatus};
use crate::engine::EngineStatus;
use crate::error::{AppError, AppResult};
use crate::history::HistoryEntry;
use crate::models::{self, ModelError, ModelInfo, catalog};
use crate::services::{LastResult, SharedServices, events};
use crate::settings::Settings;
use crate::{hotkey, theme};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSnapshot {
    pub version: &'static str,
    pub settings: Settings,
    pub status: DictationStatus,
    pub engine: EngineStatus,
    pub last_result: LastResult,
    pub hotkey_error: Option<String>,
    pub data_dir: String,
    pub history_available: bool,
}

#[tauri::command]
pub async fn get_snapshot(services: State<'_, SharedServices>) -> AppResult<AppSnapshot> {
    Ok(AppSnapshot {
        version: env!("CARGO_PKG_VERSION"),
        settings: services.settings(),
        status: services.status.current(),
        engine: services.engine.status(),
        last_result: services.last_result(),
        hotkey_error: services.hotkey_error.lock().ok().and_then(|e| e.clone()),
        data_dir: services.data_dir.display().to_string(),
        history_available: services.history.is_some(),
    })
}

#[tauri::command]
pub async fn update_settings(
    app: AppHandle,
    services: State<'_, SharedServices>,
    settings: Settings,
) -> AppResult<Settings> {
    let next = settings.sanitized();
    let previous = services.settings();

    if next.hotkey != previous.hotkey {
        hotkey::apply(&app, &next.hotkey)?;
        if let Ok(mut e) = services.hotkey_error.lock() {
            *e = None;
        }
    }
    if next.launch_at_startup != previous.launch_at_startup {
        let autostart = app.autolaunch();
        let result = if next.launch_at_startup { autostart.enable() } else { autostart.disable() };
        result.map_err(|e| AppError::Settings(format!("could not change startup setting: {e}")))?;
    }
    if next.theme != previous.theme {
        theme::apply(&app, next.theme);
    }

    let model_changed = next.model_id != previous.model_id;
    let retention = next.history_retention_days;
    let saved = services.update_settings(|s| *s = next);

    if model_changed {
        services.load_selected_model();
    }
    if retention != previous.history_retention_days {
        prune_history(&services, retention);
    }
    Ok(saved)
}

pub fn prune_history(services: &SharedServices, retention_days: Option<u32>) {
    let (Some(days), Some(history)) = (retention_days, &services.history) else { return };
    let cutoff = crate::dictation::now_ms() - i64::from(days) * 24 * 60 * 60 * 1000;
    match history.prune_before(cutoff) {
        Ok(0) => {}
        Ok(n) => {
            log::info!("pruned {n} history entries");
            services.notify_history_changed();
        }
        Err(e) => log::error!("history prune failed: {e}"),
    }
}

#[tauri::command]
pub async fn list_microphones() -> AppResult<Vec<InputDevice>> {
    Ok(audio::list_input_devices()?)
}

#[tauri::command]
pub async fn list_models(services: State<'_, SharedServices>) -> AppResult<Vec<ModelInfo>> {
    Ok(services.models.list())
}

#[tauri::command]
pub async fn download_model(services: State<'_, SharedServices>, id: String) -> AppResult<()> {
    let spec = catalog::find(&id).ok_or_else(|| ModelError::Unknown(id.clone()))?;
    let cancel = services.models.begin_download(&id)?;
    services.emit(events::MODELS_CHANGED, ());

    let svc = services.inner().clone();
    let result = models::download(spec, services.models.dir(), cancel, move |p| {
        svc.emit(events::MODEL_PROGRESS, p);
    })
    .await;
    services.models.end_download(&id);
    services.emit(events::MODELS_CHANGED, ());
    result?;
    log::info!("model {id} downloaded and verified");

    // Make the first downloaded model usable immediately.
    let settings = services.settings();
    let selected_installed = settings
        .model_id
        .as_deref()
        .and_then(catalog::find)
        .is_some_and(|m| services.models.is_installed(m));
    if !selected_installed {
        services.update_settings(|s| s.model_id = Some(id));
    }
    services.load_selected_model();
    Ok(())
}

#[tauri::command]
pub async fn cancel_download(services: State<'_, SharedServices>, id: String) -> AppResult<()> {
    services.models.cancel_download(&id);
    Ok(())
}

#[tauri::command]
pub async fn delete_model(services: State<'_, SharedServices>, id: String) -> AppResult<()> {
    let spec = catalog::find(&id).ok_or_else(|| ModelError::Unknown(id.clone()))?;
    if services.engine.status().model_id.as_deref() == Some(spec.id) {
        services.engine.unload();
    }
    services.models.delete(spec)?;
    if services.settings().model_id.as_deref() == Some(spec.id) {
        services.update_settings(|s| s.model_id = None);
    }
    services.load_selected_model();
    services.emit(events::MODELS_CHANGED, ());
    Ok(())
}

#[tauri::command]
pub async fn list_history(
    services: State<'_, SharedServices>,
    query: Option<String>,
    limit: Option<u32>,
    offset: Option<u32>,
) -> AppResult<Vec<HistoryEntry>> {
    let Some(history) = &services.history else { return Ok(Vec::new()) };
    Ok(history.list(query.as_deref(), limit.unwrap_or(100).min(500), offset.unwrap_or(0))?)
}

#[tauri::command]
pub async fn delete_history_entry(services: State<'_, SharedServices>, id: i64) -> AppResult<()> {
    if let Some(history) = &services.history {
        history.delete(id)?;
        services.notify_history_changed();
    }
    Ok(())
}

#[tauri::command]
pub async fn clear_history(services: State<'_, SharedServices>) -> AppResult<()> {
    if let Some(history) = &services.history {
        history.clear()?;
        services.notify_history_changed();
    }
    Ok(())
}

#[tauri::command]
pub async fn copy_text(text: String) -> AppResult<()> {
    Ok(crate::insert::copy_to_clipboard(&text)?)
}

#[tauri::command]
pub async fn toggle_dictation(dictation: State<'_, Dictation>) -> AppResult<()> {
    dictation.send(Command::Toggle);
    Ok(())
}

pub struct StartupMode {
    pub show_main: bool,
}

/// Called by the main window after its first render.
#[tauri::command]
pub async fn frontend_ready(app: AppHandle, startup: State<'_, StartupMode>) -> AppResult<()> {
    if startup.show_main {
        crate::tray::show_main_window(&app);
    }
    Ok(())
}

#[tauri::command]
pub async fn retry_last(dictation: State<'_, Dictation>) -> AppResult<()> {
    dictation.send(Command::Retry);
    Ok(())
}
