use crate::engine::{EngineHandle, Shared};
use crate::model::{FitMode, PetMode, Snapshot};
use crate::settings::{self, Settings};
use crate::startup;
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Manager, State};

pub struct AppState {
    pub shared: Arc<Shared>,
    engine: Mutex<Option<EngineHandle>>,
}

impl AppState {
    pub fn new(shared: Arc<Shared>, engine: EngineHandle) -> Self {
        Self {
            shared,
            engine: Mutex::new(Some(engine)),
        }
    }

    /// Stop the engine thread and let every wallpaper detach before exit.
    pub fn shutdown_engine(&self) {
        if let Ok(mut guard) = self.engine.lock() {
            if let Some(mut handle) = guard.take() {
                handle.shutdown();
            }
        }
    }
}

pub fn persist(app: &AppHandle, shared: &Shared) {
    let settings = Settings {
        assignments: shared.persisted_assignments(),
        pet_mode: shared.pet_mode(),
    };
    if let Err(err) = settings::save(app, &settings) {
        eprintln!("Cattos Paper: could not save settings: {err}");
    }
}

#[tauri::command]
pub fn get_snapshot(state: State<'_, AppState>) -> Snapshot {
    state.shared.snapshot()
}

#[tauri::command]
pub async fn detect_displays(state: State<'_, AppState>) -> Result<Snapshot, String> {
    let shared = state.shared.clone();
    tauri::async_runtime::spawn_blocking(move || shared.detect_displays())
        .await
        .map_err(|err| err.to_string())
}

#[tauri::command]
pub fn assign_video(
    app: AppHandle,
    state: State<'_, AppState>,
    monitor_id: String,
    video_path: String,
) -> Result<Snapshot, String> {
    let snapshot = state.shared.assign_video(&monitor_id, &video_path)?;
    persist(&app, &state.shared);
    Ok(snapshot)
}

#[tauri::command]
pub fn clear_video(
    app: AppHandle,
    state: State<'_, AppState>,
    monitor_id: String,
) -> Result<Snapshot, String> {
    let snapshot = state.shared.clear_video(&monitor_id)?;
    persist(&app, &state.shared);
    Ok(snapshot)
}

#[tauri::command]
pub fn set_fit(
    app: AppHandle,
    state: State<'_, AppState>,
    monitor_id: String,
    fit: FitMode,
) -> Result<Snapshot, String> {
    let snapshot = state.shared.set_fit(&monitor_id, fit)?;
    persist(&app, &state.shared);
    Ok(snapshot)
}

#[tauri::command]
pub fn set_paused(state: State<'_, AppState>, paused: bool) -> Snapshot {
    state.shared.set_paused(paused)
}

#[tauri::command]
pub fn set_pet_mode(
    app: AppHandle,
    state: State<'_, AppState>,
    mode: PetMode,
) -> Snapshot {
    let snapshot = state.shared.set_pet_mode(mode);
    persist(&app, &state.shared);
    snapshot
}

#[tauri::command]
pub fn set_startup_enabled(
    state: State<'_, AppState>,
    app: AppHandle,
    enabled: bool,
) -> Result<Snapshot, String> {
    startup::set_enabled(enabled)?;
    settings::append_startup_log(&app, if enabled { "Startup registered" } else { "Startup removed" });
    Ok(state.shared.set_startup_enabled(enabled))
}

/// Tray "Quit": tear the engine down on its own thread, then exit.
pub fn quit_app(app: &AppHandle) {
    if let Some(state) = app.try_state::<AppState>() {
        state.shutdown_engine();
    }
    app.exit(0);
}
