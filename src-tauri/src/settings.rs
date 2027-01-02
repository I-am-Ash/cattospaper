use crate::engine::is_supported_video;
use crate::model::{Assignment, PetMode};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use tauri::{AppHandle, Manager};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub assignments: HashMap<String, Assignment>,
    pub pet_mode: PetMode,
}

fn settings_path(app: &AppHandle) -> Option<PathBuf> {
    app.path()
        .app_config_dir()
        .ok()
        .map(|dir| dir.join("settings.json"))
}

pub fn load(app: &AppHandle) -> Settings {
    let Some(path) = settings_path(app) else {
        return Settings::default();
    };
    let Ok(raw) = fs::read_to_string(&path) else {
        return Settings::default();
    };
    match serde_json::from_str::<Settings>(&raw) {
        Ok(mut settings) => {
            // Drop entries that could never play so a hand-edited file cannot
            // point the engine at arbitrary files.
            settings.assignments.retain(|_, assignment| {
                assignment
                    .video_path
                    .as_deref()
                    .is_some_and(is_supported_video)
            });
            settings
        }
        Err(err) => {
            eprintln!("Cattos Paper: ignoring unreadable settings file: {err}");
            Settings::default()
        }
    }
}

pub fn save(app: &AppHandle, settings: &Settings) -> Result<(), String> {
    let path = settings_path(app).ok_or("Couldn't locate the settings folder.")?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|err| err.to_string())?;
    }
    let json = serde_json::to_string_pretty(settings).map_err(|err| err.to_string())?;
    fs::write(&path, json).map_err(|err| err.to_string())
}

/// Keep a small local log from the most recent process launch. No telemetry.
fn startup_log_path(app: &AppHandle) -> Option<PathBuf> {
    app.path().app_config_dir().ok().map(|dir| dir.join("startup.log"))
}

pub fn begin_startup_log(app: &AppHandle, background: bool, count: usize) {
    let Some(path) = startup_log_path(app) else { return; };
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let mode = if background { "Windows login (background)" } else { "Manual launch" };
    let _ = fs::write(path, format!("{mode}; saved wallpapers: {count}\n"));
}

pub fn append_startup_log(app: &AppHandle, message: &str) {
    use std::io::Write;
    let Some(path) = startup_log_path(app) else { return; };
    if let Ok(mut file) = fs::OpenOptions::new().create(true).append(true).open(path) {
        if file.metadata().map(|meta| meta.len()).unwrap_or(65536) < 65536 {
            let _ = writeln!(file, "{message}");
        }
    }
}
