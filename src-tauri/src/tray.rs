use crate::commands::{quit_app, AppState};
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};

pub fn build_tray(app: &AppHandle) -> tauri::Result<()> {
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
    let app = app.clone();
    std::thread::spawn(move || {
        match WebviewWindowBuilder::new(&app, "settings", WebviewUrl::App("index.html".into()))
            .title("Cattos Paper")
            .inner_size(1200.0, 780.0)
            .min_inner_size(1000.0, 680.0)
            .center()
            .build()
        {
            Ok(window) => {
                let _ = window.set_focus();
            }
            Err(err) => eprintln!("Cattos Paper: could not open settings: {err}"),
        }
    });
}
