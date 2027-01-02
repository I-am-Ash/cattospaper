use crate::commands::{quit_app, AppState};
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::Duration;
use tauri::{AppHandle, Manager, WebviewWindowBuilder};

static OPENING_SETTINGS: AtomicBool = AtomicBool::new(false);

/// Explorer's notification area may not be ready when Windows launches us.
pub fn ensure_tray(app: &AppHandle) {
    match build_tray(app) {
        Ok(()) => return,
        Err(err) => crate::settings::append_startup_log(app, &format!("Tray unavailable: {err}; retrying")),
    }
    let app = app.clone();
    std::thread::spawn(move || {
        let mut delay = Duration::from_secs(1);
        loop {
            std::thread::sleep(delay);
            let (tx, rx) = mpsc::sync_channel(1);
            let main_app = app.clone();
            if app.run_on_main_thread(move || {
                let result = if main_app.tray_by_id("cattos-paper-tray").is_some() {
                    Ok(())
                } else {
                    build_tray(&main_app)
                };
                let _ = tx.send(result.map_err(|err| err.to_string()));
            }).is_err() {
                break;
            }
            if matches!(rx.recv_timeout(Duration::from_secs(5)), Ok(Ok(()))) {
                crate::settings::append_startup_log(&app, "Tray recovered");
                break;
            }
            delay = (delay * 2).min(Duration::from_secs(30));
        }
    });
}

fn build_tray(app: &AppHandle) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "open-settings", "Open Settings", true, None::<&str>)?;
    let pause = MenuItem::with_id(app, "toggle-pause", "Pause / Resume", true, None::<&str>)?;
    let separator = PredefinedMenuItem::separator(app)?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &pause, &separator, &quit])?;

    let mut builder = TrayIconBuilder::with_id("cattos-paper-tray")
        .menu(&menu)
        .tooltip("Cattos Paper")
        .show_menu_on_left_click(false);
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }

    builder
        .on_menu_event(|app, event| match event.id().as_ref() {
            "open-settings" => show_settings(app),
            "toggle-pause" => toggle_pause(app),
            "quit" => quit_app(app),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_settings(tray.app_handle());
            }
        })
        .build(app)?;

    Ok(())
}

fn toggle_pause(app: &AppHandle) {
    if let Some(state) = app.try_state::<AppState>() {
        state.shared.toggle_paused();
    }
}

/// Open the settings window, recreating the WebView2 from scratch if the user
/// closed it earlier. Closing settings destroys the window entirely so only
/// the tray and engine stay resident.
pub fn show_settings(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("settings") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
        return;
    }

    // Build off this thread: doing it inside an event handler can deadlock WebView2.
    if OPENING_SETTINGS.swap(true, Ordering::AcqRel) {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        let result = app.config().app.windows.iter()
            .find(|config| config.label == "settings")
            .ok_or_else(|| "Settings window configuration is missing.".to_string())
            .and_then(|config| WebviewWindowBuilder::from_config(&app, config)
                .and_then(|builder| builder.build())
                .map_err(|err| err.to_string()));
        match result {
            Ok(window) => {
                let _ = window.set_focus();
            }
            Err(err) => crate::settings::append_startup_log(&app, &format!("Settings window failed: {err}")),
        }
        OPENING_SETTINGS.store(false, Ordering::Release);
    });
}
