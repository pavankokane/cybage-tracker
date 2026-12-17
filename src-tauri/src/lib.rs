mod scraper;

use scraper::{AppState, Credentials, ScrapedData, ScraperResponse, ScraperStatus};
use std::sync::Arc;
use tauri::{
    tray::TrayIconBuilder, Emitter, Manager, State, WebviewUrl, WebviewWindowBuilder, WindowEvent,
};
use tokio::sync::Mutex;

#[tauri::command]
async fn get_scraper_data(state: State<'_, Arc<Mutex<AppState>>>) -> Result<ScraperResponse, String> {
    let guard = state.lock().await;
    Ok(ScraperResponse {
        scraper: guard.scraper.clone(),
        payload: guard.payload.clone(),
    })
}

#[tauri::command]
async fn trigger_refresh(
    app: tauri::AppHandle,
    state: State<'_, Arc<Mutex<AppState>>>,
    mode: Option<String>,
    credentials: Option<Credentials>,
) -> Result<serde_json::Value, String> {
    {
        let mut guard = state.lock().await;
        if guard.scraper.status == "running" {
            return Ok(serde_json::json!({ "success": false }));
        }
        guard.payload.attendance_rows.clear();
        guard.payload.timetable_rows.clear();
    }

    let state_clone = Arc::clone(&state);
    let safe_mode = mode.unwrap_or_else(|| "wfo".to_string());
    let safe_creds = credentials.unwrap_or_default();

    tokio::spawn(async move {
        scraper::run_scraper_logic(app, state_clone, safe_mode, safe_creds).await;
    });

    Ok(serde_json::json!({ "success": true }))
}

#[tauri::command]
async fn wipe_data(state: State<'_, Arc<Mutex<AppState>>>) -> Result<(), String> {
    let mut guard = state.lock().await;
    guard.scraper = ScraperStatus::default();
    guard.payload = ScrapedData::default();
    Ok(())
}

#[tauri::command]
async fn is_widget_open(app: tauri::AppHandle) -> bool {
    app.get_webview_window("widget").is_some()
}

#[tauri::command]
async fn toggle_widget(
    app: tauri::AppHandle,
    state: State<'_, Arc<Mutex<AppState>>>,
) -> Result<bool, String> {
    if let Some(win) = app.get_webview_window("widget") {
        let _ = win.close();
        let _ = app.emit("widget-visibility-changed", false);
        return Ok(false);
    }

    let pinned = state.lock().await.widget_pinned;
    let app_handle = app.clone();
    let state_clone = Arc::clone(&state);
    let win = WebviewWindowBuilder::new(&app, "widget", WebviewUrl::App("index.html?widget=1".into()))
        .title("Cybage Tracker Widget")
        .inner_size(340.0, 260.0)
        .min_inner_size(280.0, 48.0)
        .resizable(false)
        .decorations(false)
        .transparent(true)
        .always_on_top(pinned)
        .visible_on_all_workspaces(pinned)
        .skip_taskbar(true)
        .build()
        .map_err(|e| format!("Failed to open widget window: {}", e))?;

    let win_for_events = win.clone();
    win.on_window_event(move |event| match event {
        WindowEvent::Destroyed => {
            let _ = app_handle.emit("widget-visibility-changed", false);
        }
        WindowEvent::Focused(false) => {
            let state_inner = Arc::clone(&state_clone);
            let win_inner = win_for_events.clone();
            tauri::async_runtime::spawn(async move {
                let is_pinned = state_inner.lock().await.widget_pinned;
                if is_pinned {
                    let _ = win_inner.set_always_on_top(true);
                    let _ = win_inner.set_visible_on_all_workspaces(true);
                }
            });
        }
        _ => {}
    });

    let _ = app.emit("widget-visibility-changed", true);
    Ok(true)
}

#[tauri::command]
async fn set_widget_pin(
    app: tauri::AppHandle,
    state: State<'_, Arc<Mutex<AppState>>>,
    pinned: bool,
) -> Result<(), String> {
    state.lock().await.widget_pinned = pinned;
    if let Some(win) = app.get_webview_window("widget") {
        let _ = win.set_always_on_top(pinned);
        let _ = win.set_visible_on_all_workspaces(pinned);
        if pinned {
            let _ = win.set_focus();
        }
    }
    Ok(())
}

#[tauri::command]
async fn set_widget_compact(
    app: tauri::AppHandle,
    state: State<'_, Arc<Mutex<AppState>>>,
    compact: bool,
) -> Result<(), String> {
    let pinned = state.lock().await.widget_pinned;
    if let Some(win) = app.get_webview_window("widget") {
        let (width, height) = if compact { (320.0, 54.0) } else { (340.0, 260.0) };
        let _ = win.set_resizable(true);
        let _ = win.set_min_size(Some(tauri::LogicalSize::new(280.0, 48.0)));
        let _ = win.set_size(tauri::LogicalSize::new(width, height));
        let _ = win.set_resizable(false);
        let _ = win.set_always_on_top(pinned);
        let _ = win.set_visible_on_all_workspaces(pinned);
    }
    Ok(())
}

#[tauri::command]
async fn update_tray_title(app: tauri::AppHandle, title: String) -> Result<(), String> {
    if let Some(tray) = app.tray_by_id("main-tray") {
        let _ = tray.set_title(Some(&title));
        let _ = tray.set_tooltip(Some(format!("Cybage Tracker — {}", title)));
    }
    Ok(())
}

#[tauri::command]
async fn focus_main_window(app: tauri::AppHandle) -> Result<(), String> {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.unminimize();
        let _ = win.show();
        let _ = win.set_focus();
    }
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let state = Arc::new(Mutex::new(AppState::default()));

    tauri::Builder::default()
        .setup(|app| {
            #[cfg(target_os = "macos")]
            {
                let menu = tauri::menu::Menu::default(app.handle())?;
                app.set_menu(menu)?;
            }

            let toggle_item =
                tauri::menu::MenuItem::with_id(app, "toggle-widget", "Toggle Desktop Widget", true, None::<&str>)?;
            let show_item =
                tauri::menu::MenuItem::with_id(app, "open-main", "Open Cybage Tracker", true, None::<&str>)?;
            let quit_item =
                tauri::menu::MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
            let tray_menu =
                tauri::menu::Menu::with_items(app, &[&toggle_item, &show_item, &quit_item])?;

            let mut tray_builder = TrayIconBuilder::with_id("main-tray")
                .title("00h 00m")
                .tooltip("Cybage Tracker")
                .menu(&tray_menu)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "toggle-widget" => {
                        let app_handle = app.clone();
                        tauri::async_runtime::spawn(async move {
                            let state = app_handle.state::<Arc<Mutex<AppState>>>();
                            let _ = toggle_widget(app_handle.clone(), state).await;
                        });
                    }
                    "open-main" => {
                        let app_handle = app.clone();
                        tauri::async_runtime::spawn(async move {
                            let _ = focus_main_window(app_handle).await;
                        });
                    }
                    "quit" => {
                        app.exit(0);
                    }
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let tauri::tray::TrayIconEvent::Click { .. } = event {
                        let app_handle = tray.app_handle().clone();
                        tauri::async_runtime::spawn(async move {
                            let state = app_handle.state::<Arc<Mutex<AppState>>>();
                            let _ = toggle_widget(app_handle.clone(), state).await;
                        });
                    }
                });
            if let Some(icon) = app.default_window_icon().cloned() {
                tray_builder = tray_builder.icon(icon);
            }
            let _ = tray_builder.build(app);

            Ok(())
        })
        .manage(state)
        .invoke_handler(tauri::generate_handler![
            get_scraper_data,
            trigger_refresh,
            wipe_data,
            is_widget_open,
            toggle_widget,
            set_widget_pin,
            set_widget_compact,
            update_tray_title,
            focus_main_window
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
