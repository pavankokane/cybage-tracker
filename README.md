# Cybage Tracker

A desktop application built with **Tauri v2 (Rust)** and **React** that tracks Regular Office (WFO) attendance and daily/weekly work hours by collecting attendance and swipe logs from the Cybage MIS portal.

## Features

- **Dynamic Network & VPN Handling**: Detects whether you are on the company network or an external network. On external networks, it launches a visible Chrome/Chromium window for VPN login + 2FA and transitions to headless mode (`--headless=new`) after session transfer.
- **MIS Attendance & Swipe Sync**: Scrapes monthly attendance logs and Yesterday/Today swipe records (`tripod`, `barrier`, `basement`) via Chrome DevTools Protocol (`chromiumoxide`).
- **Live WFO Metrics**: Tracks today's live work duration, current `IN`/`OUT` status, estimated 8-hour exit time, monthly log, and 24-hour weekly WFO targets.
- **Local Data & Theme Controls**: Stores credentials and synced logs locally in `localStorage` with a one-click **Wipe Data** reset and light/dark theme toggle.

## Prerequisites

- [Node.js](https://nodejs.org/) (v20+)
- [Rust & Cargo](https://www.rust-lang.org/tools/install) (stable)
- Google Chrome or Chromium installed locally (used by the Rust CDP scraper)
- **Linux system dependencies** (Ubuntu/Debian):
  ```bash
  sudo apt update && sudo apt install -y \
    libwebkit2gtk-4.1-dev build-essential curl wget file \
    libxdo-dev libssl-dev libayatana-appindicator3-dev \
    librsvg2-dev libgtk-3-dev patchelf
  ```

## Recommended IDE Setup

- [VS Code](https://code.visualstudio.com/) + [rust-analyzer](https://marketplace.visualstudio.com/items?itemName=rust-lang.rust-analyzer) + [Tauri](https://marketplace.visualstudio.com/items?itemName=tauri-apps.tauri-vscode) + [ESLint](https://marketplace.visualstudio.com/items?itemName=dbaeumer.vscode-eslint) + [Prettier](https://marketplace.visualstudio.com/items?itemName=esbenp.prettier-vscode)

## Project Setup

### Install

```bash
npm install
```

### Development

```bash
npm run tauri:dev
```

### Build

```bash
npm run tauri:build
```

Production installers and bundles are generated under `src-tauri/target/release/bundle/`.

## Releases

Pushing a version tag (`v*`) triggers the GitHub Actions workflow in [.github/workflows/release.yml](.github/workflows/release.yml) to build and attach draft release artifacts for macOS, Linux (`ubuntu-22.04`), and Windows using `tauri-apps/tauri-action`.
