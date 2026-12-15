use chromiumoxide::browser::{Browser, BrowserConfig};
use chromiumoxide::cdp::browser_protocol::network::CookieParam;
use chromiumoxide::handler::viewport::Viewport;
use chromiumoxide::Page;
use futures::StreamExt;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::sync::Arc;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::Mutex;

pub const MIS_URL: &str = "http://cybagemis.cybage.com/Framework/Iframe.aspx";

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Credentials {
    pub username: Option<String>,
    pub password: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScraperStatus {
    pub status: String,
    pub logs: Vec<String>,
}

impl Default for ScraperStatus {
    fn default() -> Self {
        Self {
            status: "idle".to_string(),
            logs: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ScrapedData {
    pub attendance_rows: Vec<Value>,
    pub timetable_rows: Vec<Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScraperResponse {
    pub scraper: ScraperStatus,
    pub payload: ScrapedData,
}

#[derive(Debug, Default)]
pub struct AppState {
    pub scraper: ScraperStatus,
    pub payload: ScrapedData,
}

async fn emit_update(app: &AppHandle, state: &Arc<Mutex<AppState>>) {
    let guard = state.lock().await;
    let payload = ScraperResponse {
        scraper: guard.scraper.clone(),
        payload: guard.payload.clone(),
    };
    let _ = app.emit("scraper-status-updated", payload);
}

pub async fn push_log(app: &AppHandle, state: &Arc<Mutex<AppState>>, msg: impl Into<String>) {
    {
        let mut guard = state.lock().await;
        guard.scraper.logs.push(msg.into());
    }
    emit_update(app, state).await;
}

pub async fn is_company_network_available() -> bool {
    let host = url::Url::parse(MIS_URL)
        .ok()
        .and_then(|u| u.host_str().map(|s| s.to_string()))
        .unwrap_or_else(|| "cybagemis.cybage.com".to_string());

    let addr = format!("{}:80", host);
    if let Ok(Ok(mut iter)) =
        tokio::time::timeout(Duration::from_secs(4), tokio::net::lookup_host(addr)).await
    {
        iter.next().is_some()
    } else {
        false
    }
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
async fn launch_browser(headless: bool) -> Result<(Browser, tokio::task::JoinHandle<()>), String> {
    let unique_id = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let user_data_dir = std::env::temp_dir().join(format!("cybage-tracker-chrome-{}", unique_id));

    let mut builder = BrowserConfig::builder()
        .user_data_dir(user_data_dir)
        .window_size(1920, 1080)
        .viewport(Some(Viewport {
            width: 1920,
            height: 1080,
            device_scale_factor: None,
            emulating_mobile: false,
            is_landscape: true,
            has_touch: false,
        }))
        .arg("--no-sandbox")
        .arg("--disable-setuid-sandbox")
        .arg("--disable-blink-features=AutomationControlled")
        .arg("--disable-gpu")
        .arg("--disable-dev-shm-usage")
        .arg("--disable-background-networking")
        .arg("--disable-default-apps")
        .arg("--disable-sync")
        .arg("--disable-extensions")
        .arg("--mute-audio")
        .arg("--no-first-run")
        .arg("--no-default-browser-check")
        .arg("--disable-popup-blocking")
        .arg("--disable-background-timer-throttling")
        .arg("--disable-renderer-backgrounding");

    if headless {
        builder = builder.new_headless_mode();
    } else {
        builder = builder.with_head();
    }

    let config = builder
        .build()
        .map_err(|e| format!("Failed to build browser config: {}", e))?;

    let (browser, mut handler) = Browser::launch(config)
        .await
        .map_err(|e| format!("Failed to launch Chrome/Chromium: {}", e))?;

    let handle = tokio::spawn(async move {
        while let Some(_h) = handler.next().await {}
    });

    Ok((browser, handle))
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
async fn wait_for_selector(page: &Page, selector: &str, timeout_ms: u64) -> Result<(), String> {
    let deadline = tokio::time::Instant::now() + Duration::from_millis(timeout_ms);
    let sel_json = serde_json::to_string(selector).unwrap_or_else(|_| "\"\"".to_string());
    let script = format!("Boolean(document.querySelector({}))", sel_json);
    loop {
        if let Ok(res) = page.evaluate(script.as_str()).await {
            if res.into_value::<bool>().unwrap_or(false) {
                return Ok(());
            }
        }
        if tokio::time::Instant::now() >= deadline {
            let current_url = page
                .url()
                .await
                .ok()
                .flatten()
                .unwrap_or_else(|| "<unknown>".to_string());
            return Err(format!(
                "Timeout waiting for selector: {} (url: {})",
                selector, current_url
            ));
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
async fn eval_in_target(page: &Page, is_iframe: bool, script: &str) -> Result<Value, String> {
    let wrapped = if is_iframe {
        format!(
            r#"(() => {{
                const iframe = document.querySelector("iframe[name='RPTN_Reportpage']");
                const doc = iframe ? (iframe.contentDocument || iframe.contentWindow.document) : document;
                return (function(document) {{ {} }})(doc);
            }})()"#,
            script
        )
    } else {
        format!(r#"(() => {{ {} }})()"#, script)
    };

    page.evaluate(wrapped)
        .await
        .map(|res| res.into_value::<Value>().unwrap_or(Value::Null))
        .map_err(|e| format!("JS evaluation error: {}", e))
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
async fn wait_for_target_selector(
    page: &Page,
    is_iframe: bool,
    selector: &str,
    timeout_ms: u64,
) -> Result<(), String> {
    let deadline = tokio::time::Instant::now() + Duration::from_millis(timeout_ms);
    let sel_json = serde_json::to_string(selector).unwrap_or_else(|_| "\"\"".to_string());
    let script = format!("return !!document.querySelector({});", sel_json);

    loop {
        if let Ok(Value::Bool(true)) = eval_in_target(page, is_iframe, &script).await {
            return Ok(());
        }
        if tokio::time::Instant::now() >= deadline {
            let current_url = page
                .url()
                .await
                .ok()
                .flatten()
                .unwrap_or_else(|| "<unknown>".to_string());
            let title = page
                .evaluate("document.title")
                .await
                .ok()
                .and_then(|v| v.into_value::<String>().ok())
                .unwrap_or_else(|| "<unknown>".to_string());
            return Err(format!(
                "Timeout waiting for target selector: {} (url: {}, title: {})",
                selector, current_url, title
            ));
        }
        tokio::time::sleep(Duration::from_millis(300)).await;
    }
}

pub async fn run_scraper_logic(
    app: AppHandle,
    state: Arc<Mutex<AppState>>,
    _mode: String,
    credentials: Credentials,
) {
    {
        let mut guard = state.lock().await;
        guard.scraper.status = "running".to_string();
        guard.scraper.logs = vec![
            "🚀 Initializing Dynamic Cross-Platform Environment (Rust/CDP)...".to_string(),
        ];
    }
    emit_update(&app, &state).await;

    let result = run_scraper_inner(&app, &state, &credentials).await;

    match result {
        Ok(()) => {
            {
                let mut guard = state.lock().await;
                guard.scraper.status = "success".to_string();
                guard
                    .scraper
                    .logs
                    .push("🎉 Synchronization complete! Ready to view.".to_string());
            }
            emit_update(&app, &state).await;
        }
        Err(err) => {
            {
                let mut guard = state.lock().await;
                guard.scraper.status = "failed".to_string();
                guard
                    .scraper
                    .logs
                    .push(format!("❌ Pipeline Automation Error: {}", err));
            }
            emit_update(&app, &state).await;
        }
    }
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
async fn run_scraper_inner(
    app: &AppHandle,
    state: &Arc<Mutex<AppState>>,
    credentials: &Credentials,
) -> Result<(), String> {
    push_log(app, state, "🔍 Analyzing network environment...").await;
    let is_on_network = is_company_network_available().await;
    let needs_vpn = !is_on_network;

    push_log(
        app,
        state,
        format!(
            "📡 Network Status: {}",
            if is_on_network {
                "Company Network (Direct)"
            } else {
                "External Network (Requires VPN)"
            }
        ),
    )
    .await;
    push_log(
        app,
        state,
        format!(
            "⚙️ Launching browser in {} mode.",
            if is_on_network { "HEADLESS" } else { "VISIBLE" }
        ),
    )
    .await;

    let (mut browser, mut handler_task) = launch_browser(is_on_network).await?;

    let username = credentials.username.clone().unwrap_or_default();
    let password = credentials.password.clone().unwrap_or_default();

    let mut page;
    let use_iframe: bool;

    if needs_vpn {
        push_log(app, state, "🚨 Portal returned 404/Timeout. Redirecting to VPN...").await;
        page = browser
            .new_page("https://ctvpn.cybage.com/sslvpn/Login/Login")
            .await
            .map_err(|e| format!("Failed to open VPN page: {}", e))?;

        wait_for_selector(&page, "#userName", 20_000)
            .await
            .map_err(|e| {
                format!("VPN Portal unreachable ({})", e)
            })?;

        push_log(app, state, "🔐 Entering credentials automatically...").await;
        if let Ok(el) = page.find_element("#userName").await {
            let _ = el.click().await;
            let _ = el.type_str(&username).await;
        }
        if let Ok(el) = page.find_element("#passwordDisplayed").await {
            let _ = el.click().await;
            let _ = el.type_str(&password).await;
        }
        if let Ok(el) = page.find_element("#LoginButton").await {
            let _ = el.click().await;
        }

        push_log(
            app,
            state,
            "📱 2FA REQUIRED: Please complete 2FA in the opened browser window. (Waiting 5 mins...)",
        )
        .await;

        let mut two_factor_passed = false;
        let max_attempts = 60;
        for attempt in 1..=max_attempts {
            if let Ok(Some(current_url)) = page.url().await {
                let lower = current_url.to_lowercase();
                if lower.contains("sslvpn/portal") || lower.contains("report%20builder") {
                    two_factor_passed = true;
                    break;
                }
            }
            push_log(
                app,
                state,
                format!(
                    "⏳ Checking 2FA status... (Attempt {}/{} - Waiting 5s)",
                    attempt, max_attempts
                ),
            )
            .await;
            tokio::time::sleep(Duration::from_secs(5)).await;
        }

        if !two_factor_passed {
            let _ = browser.close().await;
            handler_task.abort();
            return Err(
                "2FA timed out. Please run the sync again and complete 2FA within 5 minutes."
                    .to_string(),
            );
        }

        push_log(app, state, "✅ 2FA passed! Capturing session credentials...").await;
        let cookies = browser.get_cookies().await.unwrap_or_default();
        let cookie_count = cookies.len();

        push_log(
            app,
            state,
            format!("👻 Transitioning to stealth (headless) mode ({} cookies)...", cookie_count),
        )
        .await;
        let _ = browser.close().await;
        let _ = browser.wait().await;
        handler_task.abort();
        tokio::time::sleep(Duration::from_millis(500)).await;

        let (new_browser, new_handler) = launch_browser(true).await?;
        browser = new_browser;
        handler_task = new_handler;

        let cookie_params: Vec<CookieParam> = cookies
            .into_iter()
            .map(|c| {
                let mut param = CookieParam::new(c.name, c.value);
                param.domain = Some(c.domain);
                param.path = Some(c.path);
                param.secure = Some(c.secure);
                param.http_only = Some(c.http_only);
                param.same_site = c.same_site;
                param
            })
            .collect();
        browser
            .set_cookies(cookie_params)
            .await
            .map_err(|e| format!("Failed to restore session cookies: {}", e))?;

        push_log(app, state, "✅ Session transferred. Routing to Report Builder...").await;
        if let Some(win) = app.get_webview_window("main") {
            let _ = win.set_focus();
        }
        page = browser
            .new_page("https://ctvpn.cybage.com/sslvpn/PT/https://cybagemis.cybage.com/Report%20Builder/RPTN/Reportpage.aspx")
            .await
            .map_err(|e| format!("Failed to open Report Builder: {}", e))?;
        tokio::time::sleep(Duration::from_secs(3)).await;
        use_iframe = false;
    } else {
        page = browser
            .new_page("about:blank")
            .await
            .map_err(|e| format!("Failed to open new page: {}", e))?;
        let _ = page
            .authenticate(chromiumoxide::auth::Credentials {
                username: username.clone(),
                password: password.clone(),
            })
            .await;

        push_log(app, state, "🌐 Connecting directly to target MIS framework servers...").await;
        page.goto(MIS_URL)
            .await
            .map_err(|e| format!("Failed to load MIS URL: {}", e))?;

        push_log(app, state, "1. Evaluating localized portal page layouts...").await;
        tokio::time::sleep(Duration::from_secs(2)).await;
        let _ = eval_in_target(
            &page,
            false,
            r#"
            const links = Array.from(document.querySelectorAll('a'));
            const rb = links.find(a => a.textContent && a.textContent.trim() === 'Report Builder');
            if (rb) rb.click();
            "#,
        )
        .await;
        tokio::time::sleep(Duration::from_secs(2)).await;

        push_log(app, state, "3. Accessing navigation components inside Frame...").await;
        wait_for_selector(&page, "iframe[name='RPTN_Reportpage']", 15_000).await?;
        use_iframe = true;
    }

    // Expand tree and click Attendance Log
    wait_for_target_selector(&page, use_iframe, "#TempleteTreeViewn3", 30_000).await?;
    let _ = eval_in_target(
        &page,
        use_iframe,
        "document.querySelector('#TempleteTreeViewn3')?.click();",
    )
    .await;
    tokio::time::sleep(Duration::from_millis(1500)).await;

    wait_for_target_selector(&page, use_iframe, "#TempleteTreeViewt4", 10_000).await?;
    let _ = eval_in_target(
        &page,
        use_iframe,
        "document.querySelector('#TempleteTreeViewt4')?.click();",
    )
    .await;
    tokio::time::sleep(Duration::from_secs(2)).await;

    let now = chrono::Local::now().date_naive();
    let today_date = now.format("%d-%b-%Y").to_string();
    let first_of_month = chrono::Datelike::with_day(&now, 1).unwrap_or(now);
    let days_from_mon = chrono::Datelike::weekday(&first_of_month).num_days_from_monday() as i64;
    let start_monday = first_of_month - chrono::Duration::days(days_from_mon);
    let first_date = start_monday.format("%d-%b-%Y").to_string();

    push_log(
        app,
        state,
        format!("5. Setting query date constraints: {} to {}", first_date, today_date),
    )
    .await;

    wait_for_target_selector(&page, use_iframe, "input[id$='_FromDateCalender_DTB']", 15_000).await?;
    let set_dates_js = format!(
        r#"
        const fromEl = document.querySelector("input[id$='_FromDateCalender_DTB']");
        if (fromEl) {{
            fromEl.value = {};
            fromEl.dispatchEvent(new Event('change', {{ bubbles: true }}));
        }}
        const toEl = document.querySelector("input[id$='_ToDateCalender_DTB']");
        if (toEl) {{
            toEl.value = {};
            toEl.dispatchEvent(new Event('change', {{ bubbles: true }}));
        }}
        "#,
        serde_json::to_string(&first_date).unwrap(),
        serde_json::to_string(&today_date).unwrap()
    );
    let _ = eval_in_target(&page, use_iframe, &set_dates_js).await;
    tokio::time::sleep(Duration::from_millis(1500)).await;

    push_log(app, state, "6. Deploying document structure generators...").await;
    wait_for_target_selector(&page, use_iframe, "input[title='Generate Report']", 10_000).await?;
    let _ = eval_in_target(
        &page,
        use_iframe,
        "document.querySelector(\"input[title='Generate Report']\")?.click();",
    )
    .await;

    push_log(app, state, "7. Building records table grid layout rows...").await;
    wait_for_target_selector(&page, use_iframe, "td[id$='ReportCell']", 60_000).await?;
    tokio::time::sleep(Duration::from_secs(5)).await;

    push_log(app, state, "8. Formatting text rows into structured JSON segments...").await;
    let parsed_attendance = eval_in_target(
        &page,
        use_iframe,
        r#"
        const dataTable = Array.from(document.querySelectorAll("td[id$='ReportCell']")).pop();
        if (!dataTable) return [];
        const rows = Array.from(dataTable.querySelectorAll('tr'));
        const headers = [
            'Employee ID', 'Employee Name', 'Date', 'Swipe Count', 'In Time', 'Out Time',
            'Total Working Hours - Swipes', 'Actual Working Hours - Swipes (A)',
            'Total Working Hours - WFH', 'Actual Working Hours - WFH (B)',
            'Actual Working Hours Swipe (A) + WFH (B) (HH:MM)', 'Status',
            'First Half Status', 'Second Half Status'
        ];
        return rows.map((row) => {
            const cells = Array.from(row.querySelectorAll('th, td'));
            const rowData = cells.map((cell) => (cell.innerText || '').trim());
            if (rowData.length >= 12 && rowData[2].includes('-')) {
                const rowDict = {};
                headers.forEach((h, idx) => {
                    if (idx < rowData.length) {
                        rowDict[h] = h === 'Date' ? rowData[idx].replace(/[\s/]/g, '-') : rowData[idx];
                    }
                });
                return rowDict;
            }
            return null;
        }).filter(Boolean);
        "#,
    )
    .await
    .unwrap_or(Value::Array(vec![]));

    if let Value::Array(rows) = parsed_attendance {
        let mut guard = state.lock().await;
        guard.payload.attendance_rows = rows;
    }

    // Swipe Log Extraction (Yesterday & Today)
    push_log(app, state, "10. Fetching active swipe logs...").await;
    let mut all_swipe_data: Vec<Value> = Vec::new();

    if wait_for_target_selector(&page, use_iframe, "#BackImage", 15_000).await.is_ok() {
        let _ = eval_in_target(&page, use_iframe, "document.querySelector('#BackImage')?.click();").await;
        tokio::time::sleep(Duration::from_secs(3)).await;

        if wait_for_target_selector(&page, use_iframe, "#TempleteTreeViewt7", 15_000).await.is_ok() {
            let _ = eval_in_target(
                &page,
                use_iframe,
                "document.querySelector('#TempleteTreeViewt7')?.click();",
            )
            .await;
            tokio::time::sleep(Duration::from_secs(3)).await;

            for (val, name) in [("0", "Yesterday"), ("1", "Today")] {
                push_log(app, state, format!("--> Selecting '{}' from dropdown...", name)).await;
                if wait_for_target_selector(&page, use_iframe, "select[title='Day']", 15_000).await.is_ok() {
                    let select_js = format!(
                        r#"
                        const dropdown = document.querySelector("select[title='Day']");
                        if (dropdown) {{
                            dropdown.value = {};
                            dropdown.dispatchEvent(new Event('change', {{ bubbles: true }}));
                        }}
                        "#,
                        serde_json::to_string(val).unwrap()
                    );
                    let _ = eval_in_target(&page, use_iframe, &select_js).await;
                    tokio::time::sleep(Duration::from_millis(1500)).await;

                    let _ = eval_in_target(
                        &page,
                        use_iframe,
                        "document.querySelector(\"input[title='Generate Report']\")?.click();",
                    )
                    .await;
                    push_log(app, state, format!("   ⏳ Waiting for {} portal to respond...", name)).await;
                    tokio::time::sleep(Duration::from_secs(5)).await;

                    let no_data = eval_in_target(
                        &page,
                        use_iframe,
                        "return document.body.innerText.includes('Sorry, data is not available');",
                    )
                    .await
                    .ok()
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);

                    if no_data {
                        push_log(app, state, format!("   ⚠️ No data found for {}.", name)).await;
                    } else if wait_for_target_selector(&page, use_iframe, "td[id$='ReportCell']", 30_000)
                        .await
                        .is_ok()
                    {
                        tokio::time::sleep(Duration::from_secs(2)).await;
                        let parsed = eval_in_target(
                            &page,
                            use_iframe,
                            r#"
                            const todayTables = document.querySelectorAll("td[id$='ReportCell']");
                            const activeTable = todayTables[todayTables.length - 1];
                            if (!activeTable) return [];
                            const allRows = Array.from(activeTable.querySelectorAll("tr"));
                            const extracted = [];
                            for (const row of allRows) {
                                const cells = Array.from(row.querySelectorAll('th, td'));
                                const rowData = cells.map((cell) => (cell.innerText || '').trim());
                                if (rowData.length >= 5 && (
                                    rowData[2].toLowerCase().includes('tripod') ||
                                    rowData[2].toLowerCase().includes('barrier') ||
                                    rowData[2].toLowerCase().includes('basement')
                                )) {
                                    extracted.push({
                                        'Employee ID': rowData[0],
                                        Date: rowData[1].replace(/[\s/]/g, '-'),
                                        'Machine Name': rowData[2],
                                        Direction: rowData[3],
                                        Time: rowData[4]
                                    });
                                }
                            }
                            return extracted;
                            "#,
                        )
                        .await
                        .unwrap_or(Value::Array(vec![]));

                        if let Value::Array(swipes) = parsed {
                            push_log(
                                app,
                                state,
                                format!("   ✅ Captured {} valid swipes for {}.", swipes.len(), name),
                            )
                            .await;
                            all_swipe_data.extend(swipes);
                        }
                    }

                    if val != "1" {
                        let _ = eval_in_target(&page, use_iframe, "document.querySelector('#BackImage')?.click();").await;
                        tokio::time::sleep(Duration::from_secs(3)).await;
                    }
                }
            }
        }
    }

    {
        let mut guard = state.lock().await;
        guard.payload.timetable_rows = all_swipe_data;
    }

    let _ = browser.close().await;
    handler_task.abort();

    Ok(())
}
