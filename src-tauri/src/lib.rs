mod commands;
mod engine;
mod model;
mod settings;
mod tray;

use commands::{
    AppState, assign_video, clear_video, detect_displays, get_snapshot, set_fit, set_paused,
};
use engine::{EngineHandle, Shared};
use std::sync::Arc;
use tauri::{Manager, RunEvent, WindowEvent};

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            get_snapshot,
            detect_displays,
            assign_video,
            clear_video,
            set_fit,
            set_paused
        ])
        .setup(|app| {
            let saved = settings::load(app.handle());
            let first_run = saved.assignments.is_empty();
            let shared = Arc::new(Shared::new(saved.assignments));
            shared.attach(app.handle().clone());
            let handle = EngineHandle::start(shared.clone());
            app.manage(AppState::new(shared, handle));
            tray::build_tray(app.handle())?;
            // WebView2 is the memory hog, so start in the tray once set up.
            if first_run {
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
