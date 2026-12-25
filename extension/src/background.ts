import {
  bridgeGetSettings,
  bridgeListTasks,
  ensureConnectedBridge,
  loadPrefs,
  savePrefs,
  type BridgeConfig,
} from './bridgeClient';
import {
  isFreshCreatedDownload,
  isHoldKeyPressed,
  type ModifierState,
  parseExtensionTokens,
  RequestHeaderCache,
  shouldInterceptDownload,
} from './headerCache';

export interface CaptureSession {
  captureId: string;
  chromeDownloadId?: number;
  url: string;
  originPageUrl?: string;
  filename?: string;
  totalBytes?: number;
  headers: Record<string, string>;
  createdAtMs: number;
}

interface PopupWindowRecord {
  captureId?: string;
  taskId?: string;
  chromeDownloadId?: number;
  committed: boolean;
}

const CAPTURES_KEY = 'pdCaptures';
const WINDOWS_KEY = 'pdPopupWindows';
const SEEN_DOWNLOADS_KEY = 'pdSeenDownloadIds';
const STARTUP_AT_KEY = 'pdStartupAtMs';
const MAX_SEEN_DOWNLOAD_IDS = 250;
const MENU_DOWNLOAD_ID = 'pd-download-with-manager';

const headerCache = new RequestHeaderCache(60_000, 300);
const capturedDownloadIds = new Set<number>();
const evaluatingDownloadIds = new Set<number>();
let modState: ModifierState = { alt: false, ctrl: false, shift: false };
let lastSettingsSyncMs = 0;

async function isDownloadAlreadySeen(downloadId: number): Promise<boolean> {
  const stored = await chrome.storage.session.get(SEEN_DOWNLOADS_KEY);
  const existing = (stored[SEEN_DOWNLOADS_KEY] as number[] | undefined) ?? [];
  return existing.includes(downloadId);
}

async function markDownloadCaptured(downloadId: number): Promise<void> {
  capturedDownloadIds.add(downloadId);
  if (capturedDownloadIds.size > MAX_SEEN_DOWNLOAD_IDS) {
    const oldest = capturedDownloadIds.values().next().value;
    if (oldest !== undefined) capturedDownloadIds.delete(oldest);
  }
  const stored = await chrome.storage.session.get(SEEN_DOWNLOADS_KEY);
  const existing = (stored[SEEN_DOWNLOADS_KEY] as number[] | undefined) ?? [];
  if (existing.includes(downloadId)) {
    return;
  }
  const updated = [...existing, downloadId];
  if (updated.length > MAX_SEEN_DOWNLOAD_IDS) {
    updated.splice(0, updated.length - MAX_SEEN_DOWNLOAD_IDS);
  }
  await chrome.storage.session.set({ [SEEN_DOWNLOADS_KEY]: updated });
}

async function saveCapture(session: CaptureSession): Promise<void> {
  const stored = await chrome.storage.session.get(CAPTURES_KEY);
  const map = (stored[CAPTURES_KEY] as Record<string, CaptureSession> | undefined) ?? {};
  map[session.captureId] = session;
  await chrome.storage.session.set({ [CAPTURES_KEY]: map });
}

async function getCapture(captureId: string): Promise<CaptureSession | undefined> {
  const stored = await chrome.storage.session.get(CAPTURES_KEY);
  const map = (stored[CAPTURES_KEY] as Record<string, CaptureSession> | undefined) ?? {};
  return map[captureId];
}

async function removeCapture(captureId: string): Promise<void> {
  const stored = await chrome.storage.session.get(CAPTURES_KEY);
  const map = (stored[CAPTURES_KEY] as Record<string, CaptureSession> | undefined) ?? {};
  delete map[captureId];
  await chrome.storage.session.set({ [CAPTURES_KEY]: map });
}

async function setWindowRecord(winId: number, rec: PopupWindowRecord): Promise<void> {
  const stored = await chrome.storage.session.get(WINDOWS_KEY);
  const map = (stored[WINDOWS_KEY] as Record<string, PopupWindowRecord> | undefined) ?? {};
  map[String(winId)] = rec;
  await chrome.storage.session.set({ [WINDOWS_KEY]: map });
}

async function getWindowRecordByCapture(
  captureId: string,
): Promise<[string, PopupWindowRecord] | undefined> {
  const stored = await chrome.storage.session.get(WINDOWS_KEY);
  const map = (stored[WINDOWS_KEY] as Record<string, PopupWindowRecord> | undefined) ?? {};
  return Object.entries(map).find(([, r]) => r.captureId === captureId);
}

async function getWindowRecordByChromeDownloadId(
  chromeDownloadId: number,
): Promise<[string, PopupWindowRecord] | undefined> {
  const stored = await chrome.storage.session.get(WINDOWS_KEY);
  const map = (stored[WINDOWS_KEY] as Record<string, PopupWindowRecord> | undefined) ?? {};
  return Object.entries(map).find(([, r]) => r.chromeDownloadId === chromeDownloadId);
}

async function popWindowRecord(winId: number): Promise<PopupWindowRecord | undefined> {
  const stored = await chrome.storage.session.get(WINDOWS_KEY);
  const map = (stored[WINDOWS_KEY] as Record<string, PopupWindowRecord> | undefined) ?? {};
  const rec = map[String(winId)];
  if (rec) {
    delete map[String(winId)];
    await chrome.storage.session.set({ [WINDOWS_KEY]: map });
  }
  return rec;
}

function registerContextMenus() {
  try {
    chrome.contextMenus.removeAll(() => {
      chrome.contextMenus.create({
        id: MENU_DOWNLOAD_ID,
        title: 'Download with PD Manager',
        contexts: ['link', 'video', 'audio'],
      });
    });
  } catch {
    // Ignore contextMenu duplicate edge cases
  }
}

async function cleanupOrphanedCapturePopups(): Promise<void> {
  try {
    const baseUrl = chrome.runtime.getURL('capture.html');
    const tabs = await chrome.tabs.query({ url: `${baseUrl}*` });
    const stored = await chrome.storage.session.get(CAPTURES_KEY);
    const captures = (stored[CAPTURES_KEY] as Record<string, CaptureSession> | undefined) ?? {};
    for (const tab of tabs) {
      if (tab.id === undefined || !tab.url) continue;
      try {
        const parsed = new URL(tab.url);
        const capId = parsed.searchParams.get('captureId');
        if (capId && !captures[capId]) {
          await chrome.tabs.remove(tab.id);
        }
      } catch {
        // Ignore malformed extension tab URL
      }
    }
  } catch {
    // Ignore tabs query/remove permission edge cases
  }
}

chrome.runtime.onInstalled.addListener(() => {
  registerContextMenus();
  void cleanupOrphanedCapturePopups();
});
chrome.runtime.onStartup.addListener(() => {
  registerContextMenus();
  void chrome.storage.session.set({ [STARTUP_AT_KEY]: Date.now() });
  void cleanupOrphanedCapturePopups();
});
registerContextMenus();

async function attachCookiesIfMissing(
  targetUrl: string,
  headers: Record<string, string>,
): Promise<Record<string, string>> {
  if (headers.Cookie || headers.cookie) {
    return headers;
  }
  try {
    const cookies = await chrome.cookies.getAll({ url: targetUrl });
    if (cookies.length > 0) {
      headers.Cookie = cookies.map((c) => `${c.name}=${c.value}`).join('; ');
    }
  } catch {
    // cookies API may be unavailable on special schemes
  }
  return headers;
}

chrome.contextMenus.onClicked.addListener((info, tab) => {
  if (info.menuItemId !== MENU_DOWNLOAD_ID) return;
  const targetUrl = info.linkUrl || info.srcUrl;
  if (!targetUrl || !/^https?:\/\//i.test(targetUrl)) return;
  void (async () => {
    const hdrs = await attachCookiesIfMissing(targetUrl, headerCache.get(targetUrl));
    await openCapturePopupWindow({
      url: targetUrl,
      originPageUrl: info.pageUrl || tab?.url,
      headers: hdrs,
    });
  })();
});

chrome.webRequest.onBeforeSendHeaders.addListener(
  (details) => {
    if (details.requestHeaders && /^https?:\/\//i.test(details.url)) {
      headerCache.record(details.url, details.requestHeaders);
    }
    return undefined;
  },
  { urls: ['<all_urls>'] },
  ['requestHeaders', 'extraHeaders'],
);

chrome.downloads.onCreated.addListener((item) => {
  void handleDownloadCreated(item);
});

chrome.downloads.onChanged.addListener((delta) => {
  if (!delta.filename?.current) return;
  if (capturedDownloadIds.has(delta.id) || evaluatingDownloadIds.has(delta.id)) return;
  void (async () => {
    try {
      const items = await chrome.downloads.search({ id: delta.id });
      const item = items[0];
      if (item) {
        await handleDownloadCreated(item);
      }
    } catch {
      // ignore transient search errors
    }
  })();
});

chrome.windows.onRemoved.addListener((winId) => {
  void (async () => {
    const rec = await popWindowRecord(winId);
    if (!rec) return;
    if (!rec.committed && typeof rec.chromeDownloadId === 'number') {
      // Capture dialog closed before starting download: cleanly discard Chrome stub
      try {
        await chrome.downloads.cancel(rec.chromeDownloadId);
        await chrome.downloads.erase({ id: rec.chromeDownloadId });
      } catch {
        // Ignore already finished/cancelled
      }
    }
    if (rec.captureId) {
      await removeCapture(rec.captureId);
    }
    // Note: if rec.committed is true, the download is owned by pd-manager.exe
    // in the system tray and keeps downloading smoothly even after popup closes!
  })();
});

async function openCapturePopupWindow(params: {
  url: string;
  originPageUrl?: string;
  filename?: string;
  totalBytes?: number;
  headers: Record<string, string>;
  chromeDownloadId?: number;
}): Promise<void> {
  if (typeof params.chromeDownloadId === 'number') {
    const existingWin = await getWindowRecordByChromeDownloadId(params.chromeDownloadId);
    if (existingWin) {
      const existingWinId = Number(existingWin[0]);
      try {
        await chrome.windows.update(existingWinId, { focused: true });
        return;
      } catch {
        await popWindowRecord(existingWinId);
      }
    }
  }

  const captureId = `cap-${Date.now()}-${Math.random().toString(36).slice(2, 8)}`;
  const session: CaptureSession = {
    captureId,
    chromeDownloadId: params.chromeDownloadId,
    url: params.url,
    originPageUrl: params.originPageUrl,
    filename: params.filename,
    totalBytes: params.totalBytes,
    headers: params.headers,
    createdAtMs: Date.now(),
  };
  await saveCapture(session);

  const popupUrl = chrome.runtime.getURL(`capture.html?captureId=${encodeURIComponent(captureId)}`);
  const win = await chrome.windows.create({
    url: popupUrl,
    type: 'popup',
    width: 924,
    height: 604,
    focused: true,
  });
  if (win?.id !== undefined) {
    await setWindowRecord(win.id, {
      captureId,
      chromeDownloadId: params.chromeDownloadId,
      committed: false,
    });
  }
}

async function openTaskPopupWindow(taskId: string): Promise<void> {
  const popupUrl = chrome.runtime.getURL(`capture.html?taskId=${encodeURIComponent(taskId)}`);
  const win = await chrome.windows.create({
    url: popupUrl,
    type: 'popup',
    width: 924,
    height: 604,
    focused: true,
  });
  if (win?.id !== undefined) {
    await setWindowRecord(win.id, {
      taskId,
      committed: true,
    });
  }
}

async function handleDownloadCreated(item: chrome.downloads.DownloadItem): Promise<void> {
  const nowMs = Date.now();
  if (!isFreshCreatedDownload(item, nowMs, chrome.runtime.id)) {
    return;
  }
  if (capturedDownloadIds.has(item.id) || evaluatingDownloadIds.has(item.id)) {
    return;
  }
  evaluatingDownloadIds.add(item.id);
  try {
    if (await isDownloadAlreadySeen(item.id)) {
      capturedDownloadIds.add(item.id);
      return;
    }
    const startupStored = await chrome.storage.session.get(STARTUP_AT_KEY);
    const startupAtMs =
      typeof startupStored[STARTUP_AT_KEY] === 'number'
        ? (startupStored[STARTUP_AT_KEY] as number)
        : undefined;
    if (!isFreshCreatedDownload(item, Date.now(), chrome.runtime.id, startupAtMs)) {
      return;
    }

    const prefs = await loadPrefs();
    const targetUrl = item.finalUrl || item.url;
    const holdPressed = isHoldKeyPressed(prefs.holdKeyBypass, modState);
    const shouldCapture = shouldInterceptDownload(
      targetUrl,
      item.filename || '',
      item.totalBytes ?? item.fileSize ?? -1,
      prefs,
      holdPressed,
      item.mime || '',
    );

    if (!shouldCapture) return;

    await markDownloadCaptured(item.id);

    try {
      await chrome.downloads.pause(item.id);
    } catch {
      // Some streams complete immediately or cannot pause
    }

    try {
      await ensureConnectedBridge(prefs);
    } catch {
      // Desktop app & Native Host unavailable -> seamlessly resume native browser download
      try {
        await chrome.downloads.resume(item.id);
      } catch {
        // Ignore
      }
      return;
    }

    const capturedHeaders = await attachCookiesIfMissing(targetUrl, headerCache.get(targetUrl));
    if (item.referrer && !capturedHeaders.Referer) {
      capturedHeaders.Referer = item.referrer;
    }

    const baseName = item.filename ? item.filename.split(/[\\/]/).pop() : undefined;
    await openCapturePopupWindow({
      url: targetUrl,
      originPageUrl: item.referrer || undefined,
      filename: baseName,
      totalBytes: item.totalBytes > 0 ? item.totalBytes : undefined,
      headers: capturedHeaders,
      chromeDownloadId: item.id,
    });
  } finally {
    evaluatingDownloadIds.delete(item.id);
  }
}

async function syncDesktopCapturePrefs(cfg: BridgeConfig, force = false): Promise<void> {
  const now = Date.now();
  if (!force && now - lastSettingsSyncMs < 30_000) {
    return;
  }
  lastSettingsSyncMs = now;
  try {
    const remote = await bridgeGetSettings(cfg);
    const parsed = parseExtensionTokens(remote.captured_extensions ?? '');
    const prefs = await loadPrefs();
    const prev = prefs.extraExtensions ?? [];
    if (parsed.join(',') !== prev.join(',')) {
      await savePrefs({ ...prefs, extraExtensions: parsed });
    }
  } catch {
    // ignore transient settings sync failure
  }
}

async function refreshActionBadge(cfg: BridgeConfig, syncSettings = false): Promise<void> {
  try {
    if (syncSettings) {
      await syncDesktopCapturePrefs(cfg, true);
    } else {
      void syncDesktopCapturePrefs(cfg, false);
    }
    const tasks = await bridgeListTasks(cfg);
    const active = tasks.filter(
      (t) => t.status === 'downloading' || t.status === 'probing',
    ).length;
    await chrome.action.setBadgeText({ text: active > 0 ? String(active) : '' });
    if (active > 0) {
      await chrome.action.setBadgeBackgroundColor({ color: '#2563EB' });
    }
  } catch {
    // ignore offline badge refresh
  }
}

setInterval(() => {
  void loadPrefs()
    .then((p) => (p.bridgeToken ? refreshActionBadge({ port: p.bridgePort, token: p.bridgeToken }) : undefined))
    .catch(() => {});
}, 2500);

chrome.runtime.onMessage.addListener((message, _sender, sendResponse) => {
  if (message?.type === 'pd_hold_key_state') {
    modState = {
      alt: Boolean(message.alt),
      ctrl: Boolean(message.ctrl),
      shift: Boolean(message.shift),
    };
    return false;
  }

  if (message?.type === 'pd_ensure_bridge') {
    void loadPrefs()
      .then((prefs) => ensureConnectedBridge(prefs))
      .then(async (cfg) => {
        await refreshActionBadge(cfg, true);
        sendResponse({ ok: true, config: cfg });
      })
      .catch((err: unknown) => sendResponse({ ok: false, error: String(err) }));
    return true;
  }

  if (message?.type === 'pd_get_capture_session') {
    const captureId = String(message.captureId ?? '');
    void (async () => {
      try {
        const session = captureId ? await getCapture(captureId) : undefined;
        if (captureId && !session) {
          sendResponse({ ok: false, missingSession: true, error: 'Capture session expired.' });
          return;
        }
        const prefs = await loadPrefs();
        const cfg = await ensureConnectedBridge(prefs);
        sendResponse({ ok: true, config: cfg, session });
      } catch (err) {
        sendResponse({ ok: false, error: String(err) });
      }
    })();
    return true;
  }

  if (message?.type === 'pd_commit_chrome_handoff') {
    const captureId = String(message.captureId ?? '');
    const taskId = typeof message.taskId === 'string' ? message.taskId : undefined;
    void (async () => {
      const entry = await getWindowRecordByCapture(captureId);
      if (entry) {
        const [winKey, rec] = entry;
        rec.committed = true;
        rec.taskId = taskId;
        await setWindowRecord(Number(winKey), rec);
        if (typeof rec.chromeDownloadId === 'number') {
          try {
            await chrome.downloads.cancel(rec.chromeDownloadId);
            await chrome.downloads.erase({ id: rec.chromeDownloadId });
          } catch {
            // ignore
          }
        }
      }
      sendResponse({ ok: true });
    })();
    return true;
  }

  if (message?.type === 'pd_cancel_chrome_handoff') {
    const captureId = String(message.captureId ?? '');
    const fallbackBrowser = Boolean(message.useBrowserFallback);
    void (async () => {
      const entry = await getWindowRecordByCapture(captureId);
      if (entry) {
        const [winKey, rec] = entry;
        rec.committed = fallbackBrowser;
        await setWindowRecord(Number(winKey), rec);
        if (typeof rec.chromeDownloadId === 'number') {
          try {
            if (fallbackBrowser) {
              await chrome.downloads.resume(rec.chromeDownloadId);
            } else {
              await chrome.downloads.cancel(rec.chromeDownloadId);
              await chrome.downloads.erase({ id: rec.chromeDownloadId });
            }
          } catch {
            // ignore
          }
        }
      }
      await removeCapture(captureId);
      sendResponse({ ok: true });
    })();
    return true;
  }

  if (message?.type === 'pd_open_task_popup') {
    const taskId = String(message.taskId ?? '');
    void openTaskPopupWindow(taskId)
      .then(() => sendResponse({ ok: true }))
      .catch((err) => sendResponse({ ok: false, error: String(err) }));
    return true;
  }

  if (message?.type === 'pd_open_capture_url') {
    const url = String(message.url ?? '');
    void openCapturePopupWindow({
      url,
      headers: headerCache.get(url),
    })
      .then(() => sendResponse({ ok: true }))
      .catch((err) => sendResponse({ ok: false, error: String(err) }));
    return true;
  }

  return false;
});
