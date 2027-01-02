#[cfg(target_os = "windows")]
mod cat;
mod commands;
#[cfg(target_os = "windows")]
mod dog;
mod engine;
mod model;
mod settings;
mod startup;
mod tray;

use commands::{
    assign_video, clear_video, detect_displays, get_snapshot, set_fit, set_paused,
    set_pet_mode, set_startup_enabled, AppState,
};
use engine::{EngineHandle, Shared};
use std::sync::Arc;
use tauri::{Manager, RunEvent, WindowEvent};

pub fn run() {
    let background = startup::is_background_launch(std::env::args_os());
    tauri::Builder::default()
        // A second launch opens Settings here instead of starting another engine.
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            if !startup::is_background_launch(args) {
                tray::show_settings(app);
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            get_snapshot,
            detect_displays,
            assign_video,
            clear_video,
            set_fit,
            set_paused,
            set_pet_mode,
            set_startup_enabled
        ])
        .setup(move |app| {
            let saved = settings::load(app.handle());
            settings::begin_startup_log(app.handle(), background, saved.assignments.len());
            let shared = Arc::new(Shared::new(saved.assignments, saved.pet_mode));
            let startup_enabled = startup::is_enabled().unwrap_or_else(|err| {
                settings::append_startup_log(app.handle(), &format!("Startup registration check failed: {err}"));
                false
            });
            shared.set_startup_enabled(startup_enabled);
            shared.attach(app.handle().clone());
            let handle = EngineHandle::start(shared.clone());
            #[cfg(target_os = "windows")]
            cat::start(shared.clone());
            app.manage(AppState::new(shared, handle));
            tray::ensure_tray(app.handle());
            if !background {
                tray::show_settings(app.handle());
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() != "settings" {
                return;
            }
            if let WindowEvent::CloseRequested { api, .. } = event {
                // Destroy the WebView2 window/process instead of hiding it.
                api.prevent_close();
                let _ = window.destroy();
            }
        })
        .build(tauri::generate_context!())
        .expect("error while building Cattos Paper")
        .run(|app, event| match event {
            // Closing every window only sends the app to the tray.
            RunEvent::ExitRequested {
                api, code: None, ..
            } => api.prevent_exit(),
            RunEvent::Exit => {
                if let Some(state) = app.try_state::<AppState>() {
                    state.shutdown_engine();
                }
            }
            _ => {}
        });
}
