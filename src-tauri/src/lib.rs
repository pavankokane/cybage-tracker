mod scraper;

use scraper::{AppState, Credentials, ScrapedData, ScraperResponse, ScraperStatus};
use std::sync::Arc;
use tauri::State;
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
            let _ = app;
            Ok(())
        })
        .manage(state)
        .invoke_handler(tauri::generate_handler![get_scraper_data, trigger_refresh, wipe_data])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
