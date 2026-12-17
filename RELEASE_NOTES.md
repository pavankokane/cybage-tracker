# 🚀 Cybage Tracker v1.0.6

This release introduces a floating **Desktop Widget** with a compact pill mode, live menu bar / system tray work timer, office-network & macOS compatibility fixes, and optimized production binaries.

## ✨ What's New

### 🪟 Always-on-Top Desktop Widget & Compact Pill Mode

- **Floating Desktop Widget:** Launch or hide the widget directly from the **Cybage Attendance Hub** (**🖥️ Launch Desktop Widget** / **📌 Hide Desktop Widget**) or from the dashboard top bar.
- **Live Daily & Weekly Metrics:** Displays Today's Time, `IN` / `OUT` / `NO SWIPES` badge, Daily 8h Goal gradient progress bar, Estimated Exit Time, and Weekly 24h target progress.
- **Compact Pill Mode (`↙` / `⤢`):** Shrinks into a sleek `320×54` floating pill with live time, exit estimate, quick sync (`↻`), expand (`⤢`), open main window (`↗`), and a bottom-edge Daily Goal bar.
- **Live Sync Status:** Shows live scraper progress logs in the widget footer while syncing.
- **Ubuntu Wayland & macOS Pinning:** Automatically runs via XWayland (`GDK_BACKEND=x11`) on Linux and enables `visible_on_all_workspaces` + focus re-pinning so the pinned widget stays in front of all windows.

### ⏱️ Menu Bar & System Tray Live Timer

- Displays Today's live working hours (`00h 00m`) directly in the macOS menu bar and Linux AppIndicator top bar alongside quick tray actions (**Toggle Desktop Widget**, **Open Cybage Tracker**, **Quit**).

---

## 🔧 Improvements & Bug Fixes

### 🌐 Office Network Detection & macOS Support

- Upgraded `chromiumoxide` to `0.9.1`, fixing the HTTP Basic Auth interception hang on direct office-network connections.
- Updated `is_company_network_available` to check DNS on `:443`, macOS `dscacheutil` fallback, and proxy-aware HTTP→HTTPS `curl` probes, with automatic HTTP → HTTPS fallback when loading the MIS portal.
- Added native macOS menu shortcuts (`Cmd+C`, `Cmd+V`, `Cmd+A`, `Cmd+Q`), `Info.plist` local-network / ATS permissions, and fallback Chrome/Chromium/Edge/Brave path detection.
- Fixed white rubber-band overscroll background on macOS by syncing `html`/`body` theme colors and setting `overscroll-behavior: none`.

### ⚡ Production Optimizations

- Enabled Rust release LTO (`lto = true`), single codegen unit, size optimization (`opt-level = "s"`), `panic = "abort"`, and symbol stripping (`strip = true`) for smaller, faster release binaries.
- Updated the GitHub Actions release pipeline to use `pnpm` and Node 24-compatible actions.

---

## 📖 Full Changelog

https://github.com/pavankokane/cybage-tracker/compare/v1.0.5...v1.0.6
