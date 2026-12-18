# PD Manager (Power Download Manager)

<p align="center">
  <img src="docs/assets/pd-manager-hero.png" alt="PD Manager — Fast, zero-popup download manager" width="100%" />
</p>

Fast, zero-ad, zero-telemetry open-source Windows download manager built in Rust with an IDM-style Chrome/Edge **Split Inspector** browser extension, background Windows System Tray daemon, lazy category folders, NTFS sparse staging, and Remote-ZIP HTTP Range extraction.

**License:** Dual-licensed under [`MIT`](LICENSE-MIT) OR [`Apache-2.0`](LICENSE-APACHE).

---

## Why PD Manager?

<img src="docs/assets/pd-manager-compare.png" alt="PD Manager vs IDM, aria2, and Motrix" width="100%" />

## How the Engine Avoids the 99% Freeze

<img src="docs/assets/pd-manager-pipeline.png" alt="Direct-offset engine pipeline vs legacy chunk merging" width="100%" />

## Core Features

<img src="docs/assets/pd-manager-features.png" alt="PD Manager core features overview" width="100%" />

---

## Table of Contents

1. [Repository Layout (Where Everything Lives)](#repository-layout)
2. [How to Install PD Manager (Windows)](#how-to-install-pd-manager-windows)
3. [How to Install & Use the Browser Extension (Chrome / Edge)](#how-to-install--use-the-browser-extension-chrome--edge)
4. [How to Use the Software (User Guide)](#how-to-use-the-software-user-guide)
5. [CLI Reference (`pdl.exe`)](#cli-reference-pdlexe)
6. [How to Uninstall](#how-to-uninstall)
7. [Building from Source (Developers)](#building-from-source-developers)

---

## Repository Layout

| Path | What It Contains |
|---|---|
| [`installer/PD-Manager-Setup.exe`](installer/PD-Manager-Setup.exe) | Ready-to-run standalone Windows installer (`pd-manager.exe` + `pdl.exe`) |
| [`extension/dist/`](extension/dist) | Ready-to-load Chrome & Edge MV3 extension folder (`Load unpacked`) |
| [`extension/`](extension) | Extension TypeScript/Vite source + `register-native-host.ps1` |
| [`scripts/`](scripts) | Standalone [`Install PD Manager.bat`](scripts/Install%20PD%20Manager.bat) and [`Uninstall PD Manager.bat`](scripts/Uninstall%20PD%20Manager.bat) helpers |
| [`crates/`](crates) | Rust workspace crates (`pd-storage`, `pd-core`, `pd-bridge`, `pd-cli`, `pd-gui`, `pd-setup`) |
| [`benchmarks/`](benchmarks) | Local HTTP/Range/WAF/Remote-ZIP benchmark test server |
| [`ui-prototype/`](ui-prototype) | Stage 0 interactive React + TypeScript desktop UI prototype |
| [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) | Engineering architecture and design notes |

---

## How to Install PD Manager (Windows)

### Method 1 — Standalone Installer (Recommended)
1. Download or open [`installer/PD-Manager-Setup.exe`](installer/PD-Manager-Setup.exe) and double-click it.
2. Confirm installation. It installs silently to `%LOCALAPPDATA%\Programs\PDManager` and automatically sets up:
   - **Start Menu** shortcut (searchable directly via Windows Search as `PD Manager`)
   - **Desktop** shortcut (`PD Manager`)
   - **Installed Apps** entry (for easy uninstall)
   - **`pdl`** CLI added to your user `PATH`
   - **Chrome & Edge Native Messaging** (`com.pdmanager.host` pre-registered for Extension ID `gokhamgolipidcjmggfhehdmajhcdcad`)

### Method 2 — Batch Script Installer
- Double-click [`scripts/Install PD Manager.bat`](scripts/Install%20PD%20Manager.bat) (uses locally built release binaries or copies from `target\release`).

---

## How to Install & Use the Browser Extension (Chrome / Edge)

> **Important:** Always select the **`extension/dist`** subfolder (where `manifest.json` lives), **not** the outer `extension` folder.

### Loading the Extension
1. Open Chrome and go to `chrome://extensions` (or `edge://extensions` in Microsoft Edge).
2. Enable **Developer mode** using the toggle in the top-right corner.
3. Click **Load unpacked**.
4. Browse to and select the **`extension/dist`** folder inside this repository.
5. *(Recommended)* Click the Extensions puzzle icon on Chrome's toolbar and **Pin** **PD Manager** so you can view live downloads with one click.

> The extension ID is pinned to **`gokhamgolipidcjmggfhehdmajhcdcad`**, so Native Messaging works immediately after running `PD-Manager-Setup.exe` — no extra manual ID configuration is required. Clicking any download link in Chrome will even auto-start PD Manager in the background tray if it isn't already open.

---

## How to Use the Software (User Guide)

### 1. Capturing Downloads from Chrome / Edge
- **Automatic Capture:** Clicking any downloadable file link (`.zip`, `.rar`, `.7z`, `.exe`, `.msi`, `.iso`, `.mp4`, `.mkv`, `.mp3`, `.pdf`, or saved images `>= 8 KB`) automatically pauses Chrome's built-in download and opens the **PD Manager Split Inspector** popup.
- **Right-Click Menu:** Right-click any link, audio, or video on a page and select **Download with PD Manager**.
- **Bypass Capture (`Alt` Key):** Hold **`Alt`** while clicking a download link if you want Chrome to handle that single download directly (bypass key is customizable in the extension toolbar popup).
- **In the Split Inspector Capture Window:**
  - Review or edit **URL**, **File Name**, **Save To**, **Category**, and **Threads** (`1`–`16`).
  - Click **Remote ZIP** (when available on `.zip` links with Range support) to inspect files inside the archive and download **only selected files** over HTTP Range without downloading the entire archive.
  - Use **Headers & Auth** to inspect status/headers/cookies or **Integrity** to paste an expected SHA-256 hash.
  - Click **Start Download** to begin immediately, **Queue Later** to queue it, or **Use Chrome instead** to hand it back to the browser.

### 2. IDM-Style Automatic Folders & Choosing a Custom Folder
- **Lazy Category Folders (On by Default):**
  PD Manager automatically organizes downloads inside your Downloads folder — and like IDM, it **only creates each folder when you download that file type for the first time**:
  - **Pictures** (`Downloads\Pictures`) — `.jpg`, `.jpeg`, `.png`, `.webp`, `.gif`, `.svg`, `.avif`, `.bmp`, etc.
  - **Compressed** (`Downloads\Compressed`) — `.zip`, `.rar`, `.7z`, `.tar`, `.gz`, `.xz`, `.zst`, `.bz2`
  - **Documents** (`Downloads\Documents`) — `.pdf`, `.doc`, `.docx`, `.xls`, `.xlsx`, `.ppt`, `.txt`, `.csv`, `.epub`
  - **Video** (`Downloads\Video`) — `.mp4`, `.mkv`, `.webm`, `.avi`, `.mov`, `.flv`, `.wmv`
  - **Music** (`Downloads\Music`) — `.mp3`, `.flac`, `.wav`, `.aac`, `.ogg`, `.opus`, `.m4a`
  - **Programs** (`Downloads\Programs`) — `.exe`, `.msi`, `.msix`, `.iso`, `.dmg`, `.apk`
- **Choosing a Custom Folder for One Download:**
  Click the **`Folder`** button next to **Save To** (in the extension popup) or **`Folder...`** (in the desktop **+ New Download** dialog) to open Windows File Explorer and pick any folder for that download. All future downloads continue using your default category routing automatically.
- **Customizing Permanent Folders:**
  Open **Settings → Save To & Categories** in the desktop app to change the base Downloads folder, category paths, conflict policy (`Auto-Rename`, `Overwrite`, `Skip`), or toggle auto-categorization.

### 3. Background System Tray & Independent Popups
- **Closing Main Window (`X`):** Hides PD Manager to the **Windows System Tray** so downloads keep running silently in the background. Click the tray icon (or open **Open App** from the extension toolbar popup) to bring it back. Right-click the tray icon → **Quit PD Manager** to shut down completely.
- **Closing the Extension Split Inspector Popup (`X`):** Once **Start Download** is clicked, closing the browser popup does **not** pause or cancel the download — it keeps running in `pd-manager.exe`, and you can reopen the live popup anytime from the Chrome extension icon or the **`Pop`** button in the desktop app.

### 4. Speed Limits, Resuming & Refreshing Expired Links (`HTTP 403`)
- Active transfers write out-of-order multi-connection chunks into NTFS sparse **`.pdpart`** files and track byte ranges in SQLite WAL.
- If a temporary download link expires (`HTTP 401`/`403`), paste a fresh URL into the **Refresh Link** box (in the Split Inspector or desktop **Refresh** modal) and resume without losing downloaded bytes.
- Toggle global bandwidth caps from the toolbar **Limit** button, the Split Inspector **Global Speed Cap** selector, or **Settings → Connection & Speed**.

### 5. Time & Queue Scheduler + File Deletion
- Click **Scheduler** in the top toolbar to run a **Countdown Delay Timer**, configure daily **Start Time** / **Stop Time** schedules, or set an automatic completion action (**Pause All**, **Exit App**, **Sleep PC**, or **Shutdown PC** with a cancelable warning banner).
- Clicking **Del** on any entry lets you choose **Remove Entry Only** or **Delete From List & Disk** (permanently removing both `.pdpart` and final files from File Explorer).

---

## CLI Reference (`pdl.exe`)

```powershell
# Multi-connection segmented download with SHA-256 verification
pdl download "https://example.com/archive.bin" -o "$env:USERPROFILE\Downloads" -x 8 --verify-sha256 <HEX>

# Inspect a remote ZIP's contents over HTTP Range without downloading it whole
pdl inspect-zip "https://example.com/bundle.zip"
pdl inspect-zip "https://example.com/bundle.zip" --extract "data/config.json" -o config.json

# Run headless localhost bridge daemon
pdl daemon --port 17420

# Benchmark 1 vs 4 vs 8 connections against the local fixture server
node benchmarks/test-server.mjs
pdl bench "http://127.0.0.1:9780/asset.bin?size=2097152&kbps=500" --conns 1,4,8
```

---

## How to Uninstall

Choose any method:
- Windows **Settings → Apps → Installed Apps → PD Manager → Uninstall**
- Run `installer\PD-Manager-Setup.exe --uninstall`
- Double-click [`scripts/Uninstall PD Manager.bat`](scripts/Uninstall%20PD%20Manager.bat)

*(Your already completed downloaded files remain untouched in your Downloads folders.)*

---

## Building from Source (Developers)

### Prerequisites (Windows)
- **Rust** (`stable-x86_64-pc-windows-msvc`)
- **Visual Studio 2022 Build Tools** (`Microsoft.VisualStudio.Workload.VCTools`) + Windows SDK
- **CMake**, **NASM**, and **LLVM/Clang** (`LIBCLANG_PATH` pointing to LLVM `bin`)
- **Node.js & npm** (v20+)

```powershell
# 0. Clone the repository
git clone https://github.com/papigudda/PD-Manager.git
cd PD-Manager

# 1. Run Rust tests & build release binaries
cargo test --workspace
cargo build --release --bin pdl --bin pd-manager

# 2. Bundle single-file installer
$env:PD_SETUP_BUNDLE_DIR = "$PWD\target\release"
cargo build --release --bin pd-setup
Copy-Item .\target\release\pd-setup.exe .\installer\PD-Manager-Setup.exe -Force

# 3. Test & build Chrome/Edge extension
Set-Location extension
npm ci
npm test
npm run build

# 4. Run benchmark server & Stage 0 UI prototype checks
Set-Location ..
node --test benchmarks/test-server.test.mjs
Set-Location ui-prototype
npm ci
npm run typecheck
npm test
```

### Privacy & Local Storage Guarantee
- **Zero telemetry, zero ads, zero external analytics.**
- All runtime state stays strictly on your local machine under `%LOCALAPPDATA%\PDManager\`:
  - `settings.json` — User preferences and category folder paths
  - `state.sqlite` — Transfer state and resume byte intervals
  - `bridge-token.txt` — Per-install cryptographic Bearer token (`127.0.0.1` loopback bridge only; rejects non-extension web origins with `HTTP 403`)
  - `com.pdmanager.host.json` — Chrome/Edge Native Messaging host registration
