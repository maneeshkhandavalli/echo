//! Echo: local-first, system-wide voice typing.
//!
//! Module map:
//! * `audio`     – microphone capture, resampling, speech detection
//! * `engine`    – speech recognition behind the `Transcriber` trait
//! * `models`    – model catalog, verified downloads, storage
//! * `text`      – deterministic post-processing of transcripts
//! * `insert`    – delivering text into the focused application
//! * `dictation` – the controller state machine and job pipeline
//! * `history`   – local SQLite history (text only)
//! * `hotkey`, `tray`, `overlay`, `theme` – desktop shell integration
//! * `commands`  – the frontend API

mod audio;
mod commands;
mod dictation;
mod engine;
mod error;
mod feedback;
mod history;
mod hotkey;
mod insert;
mod models;
mod overlay;
#[cfg(test)]
mod pipeline_tests;
mod services;
mod settings;
mod text;
mod theme;
mod tray;

use std::sync::{Arc, Mutex, RwLock};

use tauri::{AppHandle, Manager, RunEvent, WindowEvent};

use dictation::{Dictation, StatusHub};
use engine::EngineWorker;
use services::{Recovery, Services, SharedServices, events};

/// Launch argument used by "start with Windows" to stay in the tray.
const BACKGROUND_ARG: &str = "--background";

struct DesktopShell {
    app: AppHandle,
}

impl dictation::Shell for DesktopShell {
    fn recording_changed(&self, recording: bool) {
        if recording {
            overlay::position_near_focus(&self.app);
        }
        hotkey::set_cancel_enabled(&self.app, recording);
    }
}

fn setup(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let handle = app.handle().clone();
    let config_dir = app.path().app_config_dir()?;
    let data_dir = app.path().app_data_dir()?;

    let settings_store = settings::SettingsStore::new(&config_dir);
    let settings = settings_store.load();
    let history = match history::History::open(&data_dir.join("history.sqlite3")) {
        Ok(h) => Some(h),
        Err(e) => {
            log::error!("history unavailable: {e}");
            None
        }
    };

    let status_app = handle.clone();
    let status = StatusHub::new(move |status| {
        use tauri::Emitter;
        let _ = status_app.emit(events::DICTATION_STATUS, status);
        let has_last = status_app
            .try_state::<SharedServices>()
            .is_some_and(|s| s.last_result().text.is_some());
        tray::update(&status_app, status, has_last);
    });
    let engine_app = handle.clone();
    let engine = EngineWorker::spawn(move |status| {
        use tauri::Emitter;
        let _ = engine_app.emit(events::ENGINE_STATUS, status);
    });

    let services: SharedServices = Arc::new(Services {
        app: handle.clone(),
        settings: RwLock::new(settings.clone()),
        settings_store,
        engine,
        models: models::ModelStore::new(data_dir.join("models")),
        history,
        status,
        recovery: Mutex::new(Recovery::default()),
        hotkey_error: Mutex::new(None),
        data_dir,
    });
    app.manage(services.clone());
    commands::prune_history(&services, settings.history_retention_days);

    feedback::prepare();
    tray::create(&handle)?;
    // Windows are declared with `create: false` and built only now, after
    // all state is managed, so no page can call a command before the
    // backend is ready.
    for config in app.config().app.windows.clone() {
        tauri::WebviewWindowBuilder::from_config(&handle, &config)?.build()?;
    }
    overlay::init(&handle);
    theme::apply(&handle, settings.theme);
    app.manage(Dictation::spawn(services.clone(), DesktopShell { app: handle.clone() }));

    // Shortcut registration blocks on the main thread, so it happens here,
    // off the main thread, together with the (slow) model load.
    let bg_handle = handle.clone();
    std::thread::spawn(move || {
        if let Err(e) = hotkey::apply(&bg_handle, &settings.hotkey) {
            log::error!("{e}");
            if let Ok(mut slot) = services.hotkey_error.lock() {
                *slot = Some(e.to_string());
            }
        }
        services.load_selected_model();
    });

    // The main window is shown by `commands::frontend_ready` once the page
    // has rendered, avoiding a blank flash, unless we start in the tray.
    let background = std::env::args().any(|a| a == BACKGROUND_ARG);
    app.manage(commands::StartupMode { show_main: !background });
    Ok(())
}

pub fn run() {
    let log_plugin = tauri_plugin_log::Builder::new()
        .level(log::LevelFilter::Info)
        .level_for("whisper_rs", log::LevelFilter::Warn)
        .max_file_size(1_000_000)
        .rotation_strategy(tauri_plugin_log::RotationStrategy::KeepOne)
        .build();

    let app = tauri::Builder::default()
        // Must be registered first: a second launch just focuses this one.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| tray::show_main_window(app)))
        .plugin(log_plugin)
        .plugin(tauri_plugin_global_shortcut::Builder::new().with_handler(hotkey::handle).build())
        .plugin(tauri_plugin_autostart::Builder::new().arg(BACKGROUND_ARG).build())
        .manage(hotkey::HotkeyState::default())
        .setup(setup)
        .on_window_event(|window, event| {
            // Closing the main window keeps Echo running in the tray.
            if let WindowEvent::CloseRequested { api, .. } = event {
                if window.label() == "main" {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_snapshot,
            commands::update_settings,
            commands::list_microphones,
            commands::list_models,
            commands::download_model,
            commands::cancel_download,
            commands::delete_model,
            commands::list_history,
            commands::delete_history_entry,
            commands::clear_history,
            commands::copy_text,
            commands::toggle_dictation,
            commands::retry_last,
            commands::frontend_ready,
        ])
        .build(tauri::generate_context!())
        .expect("failed to build Echo");

    app.run(|_app, event| {
        if let RunEvent::ExitRequested { api, code: None, .. } = event {
            // No windows visible is not a reason to quit; only "Quit" is.
            api.prevent_exit();
        }
    });
}
