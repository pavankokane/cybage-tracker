# 🚀 Cybage Tracker v1.0.6

This release migrates **Cybage Tracker** from Electron to **Tauri v2 (Rust) + React**, dramatically reducing installer size and memory usage while delivering faster native performance and an improved Regular Office (WFO) tracking workflow.

## ✨ What's New

### 🦀 Native Rust + Tauri v2 Architecture

- Rewrote the desktop backend in **Rust** using **Tauri v2**, replacing Electron and `electron-builder` with lightweight native OS webviews and installers (~5 MB `.deb`/`.rpm` vs ~80 MB previously).
- Replaced Puppeteer with native **Chrome DevTools Protocol (`chromiumoxide`)** automation on a Tokio async runtime.
- Updated IPC communication between the Rust backend and React frontend to use Tauri `invoke` commands and `scraper-status-updated` events.

### 🛡️ Resilient VPN & 2FA Session Handoff

- **Browser-Level Cookie Transfer:** Captures and restores full browser session cookies (`same_site` preserved) via `browser.get_cookies()` / `browser.set_cookies()` when transitioning from the visible 2FA browser to headless mode (`--headless=new`).
- **Isolated Browser Profiles:** Assigns a unique temporary `user_data_dir` per Chrome launch and waits for clean process exit to prevent `SingletonLock` collisions.
- **Auto-Focus & Auto-Navigate:** After session transfer completes, the app automatically focuses the main window and switches directly to the **Regular Office Tracking (WFO)** view.

---

## 🔧 Improvements

### 🏢 Streamlined WFO Focus

- Removed the **Hybrid Tracking (WFO + WFH)** option and ESPlus WFH scraping code while preserving the **Cybage Attendance Hub** home screen and 24-hour weekly WFO target tracking.

### 🧹 Complete Wipe Data Reset

- Clicking **Wipe Data** now clears all stored credentials, cached attendance/timetable logs in `localStorage`, live dashboard metrics/reports, and backend `AppState` via the `wipe_data` command.

### 🎨 UI & Asset Polish

- Fixed desktop window bottom background styling in `index.css`.
- Generated complete cross-platform Tauri app icons (`32x32`, `128x128`, `128x128@2x`, `.icns`, `.ico`) in `src-tauri/icons/`.
- Updated GitHub Actions release pipeline (`tauri-apps/tauri-action`) for macOS, Linux, and Windows builds.

---

## 📌 Notes

- ✅ Backward compatible with existing `localStorage` data structures.
- 🖥️ Requires Google Chrome or Chromium installed on the system for MIS portal synchronization.
- 🌍 Eliminates Electron runtime overhead with native Rust + system WebView execution.

---

## 📖 Full Changelog

https://github.com/pavankokane/cybage-tracker/compare/v1.0.5...v1.0.6
