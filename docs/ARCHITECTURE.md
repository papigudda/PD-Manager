# PD Manager (Power Download Manager) — Master Engineering Plan

**Brand / Repository:** `PD Manager` (`Power Download Manager`) · GitHub slug: `pd-manager`  
**Binaries:** `pd-manager` (Desktop GUI + Tray) & `pdl` (CLI / Headless Daemon)  
**License:** Dual `MIT OR Apache-2.0`  
**Staging Extension:** `.pdpart`  
**Build Order:** **Interactive Web UI Prototype (Design Sign-Off)** → **Windows Final Release (`v0.1`–`v1.0`)** → **Linux & macOS Releases + Power Protocols (`v1.5`–`v2.0`)**

---

## 1. Design Pillars

1. **Sub-15 MB Idle Memory Footprint:** Keep the resident background engine and system tray icon under `15 MB` idle RAM by separating the background core from the GPU GUI window (spawned/dropped cleanly on tray open/close).
2. **Browser-Grade Networking (`401`/`403` Resilience):** Use `wreq` (BoringSSL via `btls`) + HTTP/3 QUIC to emulate genuine Chrome/Edge/Firefox TLS (JA3/JA4), HTTP/2 `SETTINGS`, and header order in-process—solving WAF/Cloudflare/CDN blocks without a headless browser.
3. **Zero-Merge-Freeze Storage Pipeline:** Eliminate the classic "stuck at 99% merging chunks" stall via RAM write coalescing, direct-offset writes into `.pdpart` staging files, and atomic rename on completion.
4. **Adaptive, Anti-Slop Native UI (`Iced`):** Craft and sign off on the exact visual design via an interactive Web UI prototype first (Stage 0), then translate it 1:1 into pure Rust `Iced` with 60/120fps `Canvas` segment visualization and full keyboard control.
5. **Absolute Privacy & Signed Trust:** Strictly zero telemetry, reproducible GitHub Actions builds, SHA-256 attestations, and Authenticode code signing (e.g., SignPath for open source).

---

## 2. Architecture & Crate Workspace Layout

Keep all 6 crates decoupled from day one so Windows ships first cleanly and Linux/macOS port without touching `pd-core`:

```text
pd-manager/
├── crates/
│   ├── pd-core/           # Tokio runtime: wreq/QUIC client, EWMA work-stealing, AIMD scaling, HTML block guard
│   ├── pd-storage/        # RAM ring-buffer cache, sparse/IOCP/io_uring direct-offset writer, SQLite WAL resume
│   ├── pd-protocols/      # Multi-mirror hedging, Remote-ZIP EOCD inspector, HLS/DASH + on-demand ffmpeg, librqbit
│   ├── pd-bridge/         # Native Messaging host, authenticated local WS/REST API, local MCP server
│   ├── pd-gui/            # Pure Rust Iced desktop app + lazy tray window + 4 adaptive aspect-ratio layouts
│   └── pd-cli/            # Static CLI/TUI binary (`pdl`) + headless daemon mode
├── ui-prototype/          # Stage 0 interactive Web UI prototype (deleted or archived after UI sign-off)
├── extension/             # Chrome/Edge (then Firefox) Manifest V3 browser extension (TypeScript)
├── benchmarks/            # Local HTTP/1.1–3 test server + automated benchmark suite vs. IDM & aria2
└── .github/workflows/     # Reproducible builds, SignPath Windows signing, SHA-256 attestations
```

### Key Architectural Choices
- **GUI Framework & License (`Iced` + `MIT OR Apache-2.0`):**
  - Matches `tokio`, `wreq`, and `librqbit` (`Apache-2.0`) with zero GPLv3 copyleft or commercial attribution friction.
  - 100% pure Rust Elm architecture (`State -> Message -> Update -> View`) + GPU `Canvas` for live per-segment waterfall bars and ~11–15 MB minimal release footprint.
  - Decoupled `pd-gui` boundary ensures screen-reader users have native access via `pdl` CLI/TUI and the browser extension, while tracking upstream `Iced` `AccessKit` support (or `toddy-iced`) at Stage 3.
- **Single Async Runtime (`tokio`):** Standardize networking, protocols (`librqbit`), and bridge IPC on `tokio`, isolating platform-native disk I/O (`FSCTL_SET_SPARSE` / overlapped IOCP on Windows, `io_uring` on Linux, `pwrite` on macOS) behind a bounded `bytes::Bytes` channel in `pd-storage`.
- **Windows Toolchain Note (`wreq` / `btls`):** Compiling BoringSSL on Windows requires `MSVC Build Tools`, `CMake 3.15+`, `NASM`, and `LLVM/libclang`. Verify and cache this in Stage 1 CI/contributing docs.

---

## 3. Core Engine, Storage & Browser Bridge Spec

### A. Adaptive Download Engine (`pd-core`)
1. **Preflight Probe:** `HEAD` (falling back to `GET` `Range: bytes=0-0`) to resolve redirects, `Content-Disposition` filename, `Content-Length`, `Accept-Ranges`, `ETag`, and `Last-Modified`.
2. **HTML Block-Page Guard:** Inspect incoming `Content-Type` and initial 1–4 KB magic bytes; automatically reject fake `200 OK` HTML/CAPTCHA/WAF block pages before corrupting binary targets.
3. **AIMD Auto-Tuning:** Start at `4` connections (`1` if no `Accept-Ranges` or `< 2 MiB`). Scale up when EWMA throughput rises `> 10%` with zero errors; multiplicatively halve on `429`/`503` or tail latency spikes, honoring `Retry-After`.
4. **Proportional EWMA Work-Stealing:** Idle workers steal tail bytes from the slowest active worker proportionally (`remaining_B * (A_bps / (A_bps + B_bps))`), skipped if remaining time `< 2 * (RTT + TLS_handshake)` or slice `< min_split_size` (`1 MiB`).

### B. Zero-Merge Storage Pipeline (`pd-storage`)
1. **Staging & Atomic Rename:** Write all bytes to `<target>.pdpart` so Explorer thumbnailers and Windows Defender real-time scans don't lock or thrash partial downloads; atomically rename only after completion and checksum verification.
2. **Platform Allocation Strategy:**
   - **Windows (Standard User):** Use `FSCTL_SET_SPARSE` paired with **1–4 MiB aligned RAM-coalesced flushes**. *(Avoids the Windows NTFS `SetEndOfFile` trap where writing at high offsets triggers synchronous zero-filling of all preceding bytes, without requiring Admin `SeManageVolumePrivilege` for `SetFileValidData`.)*
   - **Windows (Optional Elevated/Service Mode):** `SetEndOfFile` + `SetFileValidData` for contiguous zero-fragmentation allocation.
   - **Linux / macOS (Stage 5):** `fallocate` + `io_uring` on Linux; `fcntl(F_PREALLOCATE)` + `pwrite` on macOS.
3. **RAM Write-Coalescing Ring Buffer:** Buffer `bytes::Bytes` chunks in a configurable memory pool (`32 MiB` default, `8–128 MiB` range) and flush sequentially per segment to cut disk write amplification.
4. **Crash-Safe SQLite WAL Resume:** Persist `[start, end)` byte bitmaps, `ETag`, `Last-Modified`, `Content-Length`, originating page URL, and safe header context. On resume, verify `ETag`/`Last-Modified` (or re-fetch a `4 KiB` overlap check if headers are absent).

### C. Browser Extension & Security (`extension` + `pd-bridge`)
1. **Full Auth Context:** Passive `webRequest.onBeforeSendHeaders` short-TTL cache forwards `Cookie`, `Referer`, `User-Agent`, and `Authorization` headers when `downloads.onCreated` hands off to `pd-manager`.
2. **Hardened Dual Bridge:** Native Messaging (`stdio`) primary + authenticated local WebSocket (`127.0.0.1` only, strict `chrome-extension://`/`moz-extension://` `Origin` validation, and per-install HMAC/Bearer token).
3. **Zero-Nag UX & Silent Link Refresh:** Hold `Alt` to bypass interception, minimum size filter, domain allow/block lists, **Recent Save Folders** dropdown, and **1-Click Silent Expired-Link Refresh** on `401`/`403`/`410`.

---

## 4. Staged Roadmap & Verification Gates

| Stage | Milestone | Deliverables | Exit Gate (Must Pass Before Proceeding) |
| :--- | :--- | :--- | :--- |
| **Stage 0** | **Interactive Web UI Prototype** *(First)* | Live interactive Web UI covering all 4 adaptive layouts (**Floating Pill** `< 260px`, **Snap Sidebar** `260–640px`, **Full Desktop** `640–1400px`, **Ultrawide Pro** `> 1400px`), simulated segment waterfall, New Download dialog, Settings, Dark/Light themes, and Error/Paused/Expired-Link states. | Explicit user design sign-off on layout, typography, colors, and interactions before writing Rust GUI or extension code. |
| **Stage 1** | **Windows Benchmark Lab** | Windows build setup verification (`MSVC`, `CMake`, `NASM`, `LLVM/libclang`); local HTTP/1.1–3 test server (throttling, packet loss, `429`, expiring tokens); side-by-side benchmark harness against IDM & `aria2`. | Reproducible baseline table (wall time, peak/idle RAM, CPU %, disk bytes written) on 1 GB local + CDN transfers. |
| **Stage 2** | **Windows Core CLI (`v0.1`)** | `pd-core` + `pd-storage` + `pd-cli` (`pdl`): `wreq` BoringSSL impersonation, HTTP/1–3, EWMA work-stealing, AIMD scaling, HTML block guard, `FSCTL_SET_SPARSE` + RAM ring buffer, SQLite WAL resume, SHA-256/BLAKE3 verification. | Beats `aria2` and matches/beats IDM on 1 GB benchmark; `< 15 MB` peak CLI RAM; survives forced termination and resumes with matching SHA-256. |
| **Stage 3** | **Windows Native GUI (`v0.5`)** | `pd-gui` (`pd-manager`) in `Iced` matching approved Stage 0 Web UI 1:1: all 4 breakpoints, 60/120fps segment waterfall `Canvas`, keyboard shortcuts, queue/scheduler, speed limits, Recent Save Folders, tray-resident lazy window lifecycle. | `< 15 MB` idle tray RAM (window closed); `< 1%` UI CPU at 1 Gbps; 1:1 visual parity with approved Stage 0 UI. |
| **Stage 4** | **Windows Final Release + Chrome Extension (`v1.0`)** | Chrome/Edge MV3 extension, Windows Native Messaging + auth WS bridge, header/cookie capture, hold-`Alt` bypass, 1-Click Link Refresh, Windows SmartScreen code signing (SignPath), GitHub Actions Windows installer & portable `.zip`. | Zero `403` failures on authenticated hosts where Chrome succeeds; zero-nag capture; signed public Windows `v1.0` GitHub release + published benchmarks. |
| **Stage 5** | **Linux, macOS & Power Protocols (`v1.5`–`v2.0`)** | **Linux** (`io_uring` + `fallocate`, Firefox MV3 + Flatpak/Snap WS bridge, Flatpak/AppImage/`.deb`/`.rpm`/AUR) & **macOS** (`F_PREALLOCATE`, Apple Notarization); multi-mirror hedging, Remote-ZIP EOCD extraction, HLS/DASH + on-demand `ffmpeg`, REST/MCP server, `librqbit` torrents. | Cross-platform parity across Windows, Linux, and macOS with fuzz-tested parsers and unified multi-protocol queue. |
