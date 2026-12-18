# Windows Installer

- **`PD-Manager-Setup.exe`** — Standalone, zero-dependency Windows installer (`pd-manager.exe` + `pdl.exe`).
  - Double-click to install into `%LOCALAPPDATA%\Programs\PDManager`.
  - Automatically registers Start Menu Search (`PD Manager`), Desktop shortcut, Windows Installed Apps (`--uninstall` supported), `pdl` on user `PATH`, and Chrome/Edge Native Messaging host (`com.pdmanager.host`).
  - Silent CLI flags supported: `PD-Manager-Setup.exe --silent` and `PD-Manager-Setup.exe --uninstall --silent`.

Alternatively, if building from source, run [`../scripts/Install PD Manager.bat`](../scripts/Install%20PD%20Manager.bat) (or `powershell.exe -NoProfile -ExecutionPolicy Bypass -File ../scripts/install-windows.ps1`).
