# PD Manager Browser Extension (Chrome & Edge MV3)

IDM-style **Split Inspector** browser integration for PD Manager (`Power Download Manager`).

## Quick Install (Unpacked)

1. Open `chrome://extensions` (Chrome) or `edge://extensions` (Edge).
2. Enable **Developer mode** (top-right).
3. Click **Load unpacked** and select the **[`dist/`](dist)** folder inside this directory.
4. *(Recommended)* Pin **PD Manager** to your browser toolbar.

> **Important:** Select `extension/dist`, **not** the outer `extension` folder.
> The Extension ID is pinned to **`gokhamgolipidcjmggfhehdmajhcdcad`**, which `PD-Manager-Setup.exe` automatically registers for Native Messaging (`com.pdmanager.host`).

## Build from Source

```powershell
npm ci
npm test
npm run build
```
