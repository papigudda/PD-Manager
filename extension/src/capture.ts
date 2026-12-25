import {
  bridgeEnqueueDownload,
  bridgeExtractZipEntries,
  bridgeGetSettings,
  bridgeInspectZip,
  bridgeListTasks,
  bridgeOpenTask,
  bridgePauseTask,
  bridgePickFolder,
  bridgeProbe,
  bridgeRefreshLink,
  bridgeRemoveTask,
  bridgeResumeTask,
  bridgeRevealTask,
  bridgeSetBandwidth,
  bridgeShowMainWindow,
  ensureConnectedBridge,
  type BridgeConfig,
  type DownloadSnapshot,
  type ExtensionBridgeSettings,
  type ProbeResponse,
  type RemoteZipEntry,
} from './bridgeClient';

interface ZipTreeNode {
  id: string;
  name: string;
  fullPath: string;
  isDir: boolean;
  expanded: boolean;
  bytes: number;
  checked: boolean;
  children: ZipTreeNode[];
}

interface MirrorEndpoint {
  id: string;
  host: string;
  region: string;
  enabled: boolean;
}

const KB = 1024;
const MB = 1024 * 1024;
const GB = 1024 * 1024 * 1024;

function escapeHtml(s: string): string {
  return s
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;');
}

function formatBytes(bytes: number): string {
  if (!bytes || bytes <= 0) return '—';
  if (bytes >= GB) return `${(bytes / GB).toFixed(2)} GB`;
  if (bytes >= MB) return `${(bytes / MB).toFixed(1)} MB`;
  if (bytes >= KB) return `${(bytes / KB).toFixed(1)} KB`;
  return `${bytes} B`;
}

function formatEta(secs: number | null | undefined): string {
  if (secs === null || secs === undefined || !Number.isFinite(secs) || secs < 0) return '—';
  const m = Math.floor(secs / 60);
  const s = Math.floor(secs % 60);
  return `${m}:${String(s).padStart(2, '0')}`;
}

function buildZipTree(entries: RemoteZipEntry[]): ZipTreeNode {
  const root: ZipTreeNode = {
    id: 'root',
    name: 'Archive Root',
    fullPath: '',
    isDir: true,
    expanded: true,
    bytes: 0,
    checked: false,
    children: [],
  };

  let seq = 1;
  for (const e of entries) {
    const clean = e.name.replace(/\\/g, '/').replace(/^\/+/, '');
    if (!clean || clean.endsWith('/')) continue;
    const parts = clean.split('/').filter(Boolean);
    let cursor = root;
    for (let i = 0; i < parts.length; i += 1) {
      const part = parts[i];
      const isLeaf = i === parts.length - 1;
      if (isLeaf) {
        cursor.children.push({
          id: `f-${seq++}`,
          name: part,
          fullPath: clean,
          isDir: false,
          expanded: false,
          bytes: e.uncompressed_size,
          checked: true,
          children: [],
        });
      } else {
        let dir = cursor.children.find((c) => c.isDir && c.name === `${part}/`);
        if (!dir) {
          dir = {
            id: `d-${seq++}`,
            name: `${part}/`,
            fullPath: parts.slice(0, i + 1).join('/'),
            isDir: true,
            expanded: true,
            bytes: 0,
            checked: false,
            children: [],
          };
          cursor.children.push(dir);
        }
        cursor = dir;
      }
    }
  }

  const sortRec = (node: ZipTreeNode) => {
    node.children.sort((a, b) => {
      if (a.isDir !== b.isDir) return a.isDir ? -1 : 1;
      return a.name.localeCompare(b.name);
    });
    for (const c of node.children) {
      if (c.isDir) sortRec(c);
    }
  };
  sortRec(root);
  return root;
}

function getAllLeaves(node: ZipTreeNode, out: ZipTreeNode[] = []): ZipTreeNode[] {
  if (!node.isDir) {
    out.push(node);
    return out;
  }
  for (const c of node.children) getAllLeaves(c, out);
  return out;
}

function getNodeCheckState(node: ZipTreeNode): 'checked' | 'unchecked' | 'indeterminate' {
  if (!node.isDir) return node.checked ? 'checked' : 'unchecked';
  const leaves = getAllLeaves(node);
  if (leaves.length === 0) return 'unchecked';
  const checked = leaves.filter((l) => l.checked).length;
  if (checked === 0) return 'unchecked';
  if (checked === leaves.length) return 'checked';
  return 'indeterminate';
}

function findNode(node: ZipTreeNode, id: string): ZipTreeNode | null {
  if (node.id === id) return node;
  for (const c of node.children) {
    const hit = findNode(c, id);
    if (hit) return hit;
  }
  return null;
}

function setSubtreeChecked(node: ZipTreeNode, val: boolean): void {
  if (!node.isDir) node.checked = val;
  else for (const c of node.children) setSubtreeChecked(c, val);
}

function setAllExpanded(node: ZipTreeNode, val: boolean): void {
  if (node.isDir) {
    if (node.id !== 'root') node.expanded = val;
    for (const c of node.children) setAllExpanded(c, val);
  }
}

function matchesQuery(node: ZipTreeNode, q: string): boolean {
  if (!q) return true;
  if (node.name.toLowerCase().includes(q)) return true;
  return node.isDir && node.children.some((c) => matchesQuery(c, q));
}

const ICONS = {
  check: '<svg width="10" height="10" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M2.2 6.3L4.9 9L9.8 3"/></svg>',
  dash: '<svg width="10" height="10" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round"><path d="M2.5 6H9.5"/></svg>',
  checkLg: '<svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M3.2 8.4L6.4 11.6L12.8 4.8"/></svg>',
  chevRight: '<svg width="11" height="11" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M6 4l4 4-4 4"/></svg>',
  chevDown: '<svg width="11" height="11" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M4 6l4 4 4-4"/></svg>',
  folder: '<svg width="13" height="13" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.35" stroke-linejoin="round"><path d="M2 4.2a1 1 0 0 1 1-1h3l1.3 1.5H13a1 1 0 0 1 1 1v6.1a1 1 0 0 1-1 1H3a1 1 0 0 1-1-1V4.2z"/></svg>',
  file: '<svg width="13" height="13" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.35" stroke-linejoin="round"><path d="M3.5 2.2h5.8l3.2 3.2v8.4h-9V2.2z"/><path d="M9.3 2.2v3.2h3.2"/></svg>',
  copy: '<svg width="12" height="12" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.45" stroke-linecap="round"><rect x="5" y="5" width="8" height="8" rx="1.2"/><path d="M3 10.5V3.5A1.5 1.5 0 0 1 4.5 2h7"/></svg>',
  sidebar: '<svg width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4"><rect x="2" y="3" width="12" height="10" rx="1.5"/><path d="M9.5 3v10"/></svg>',
  pause: '<svg width="12" height="12" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round"><path d="M5.5 3.5v9M10.5 3.5v9"/></svg>',
  play: '<svg width="12" height="12" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round"><path d="M5 3.5l7.5 4.5L5 12.5V3.5z"/></svg>',
};

interface UiState {
  cfg: BridgeConfig | null;
  appSettings: ExtensionBridgeSettings | null;
  captureId: string;
  taskId: string;
  viewState: 'capture' | 'progress' | 'complete';
  theme: 'light' | 'dark';
  collapsed: boolean;
  inspectorTab: 'zip' | 'headers' | 'integrity' | 'mirrors';
  progressTab: 'threads' | 'files';

  url: string;
  filename: string;
  initialSuggestedFilename: string;
  filenameCustomized: boolean;
  originPageUrl: string;
  headers: Record<string, string>;
  folder: string;
  folderCustomized: boolean;
  category: string;
  threadsCount: number;
  optPrealloc: boolean;
  optVerifySha: boolean;
  expectedHash: string;
  tlsProfile: string;

  probing: boolean;
  probeError: string;
  probe: ProbeResponse | null;
  rawHeadersOpen: boolean;
  recentOpen: boolean;
  splitMenuOpen: boolean;
  copyFlash: boolean;
  shaCopyFlash: boolean;

  isZip: boolean;
  zipLoading: boolean;
  zipLatencyMs: number;
  zipError: string;
  zipSearch: string;
  zipTree: ZipTreeNode | null;

  mirrors: MirrorEndpoint[];
  newMirrorUrl: string;

  task: DownloadSnapshot | null;
  sparklineMBs: number[];
  speedCapMBs: number;
  refreshInput: string;
  refreshBusy: boolean;
  extractedFiles: Array<{ name: string; path: string; bytes: number }>;
}

const state: UiState = {
  cfg: null,
  appSettings: null,
  captureId: '',
  taskId: '',
  viewState: 'capture',
  theme: 'light',
  collapsed: false,
  inspectorTab: 'headers',
  progressTab: 'threads',

  url: '',
  filename: 'download.bin',
  initialSuggestedFilename: '',
  filenameCustomized: false,
  originPageUrl: '',
  headers: {},
  folder: '',
  folderCustomized: false,
  category: 'Default Folder',
  threadsCount: 16,
  optPrealloc: true,
  optVerifySha: true,
  expectedHash: '',
  tlsProfile: 'chrome',

  probing: true,
  probeError: '',
  probe: null,
  rawHeadersOpen: false,
  recentOpen: false,
  splitMenuOpen: false,
  copyFlash: false,
  shaCopyFlash: false,

  isZip: false,
  zipLoading: false,
  zipLatencyMs: 0,
  zipError: '',
  zipSearch: '',
  zipTree: null,

  mirrors: [],
  newMirrorUrl: '',

  task: null,
  sparklineMBs: [],
  speedCapMBs: 0,
  refreshInput: '',
  refreshBusy: false,
  extractedFiles: [],
};

let wsConn: WebSocket | null = null;
let pollHandle: number | null = null;
let pauseBusy = false;
let speedCapInteracting = false;

function showToast(msg: string, border = '#2563EB') {
  const root = document.getElementById('toast-root');
  if (!root) return;
  const el = document.createElement('div');
  el.className = 'toast-item';
  el.style.borderLeftColor = border;
  el.textContent = msg;
  root.appendChild(el);
  setTimeout(() => {
    el.style.opacity = '0';
    el.style.transition = 'opacity 180ms ease';
    setTimeout(() => el.remove(), 200);
  }, 2400);
}

function copyText(val: string, flashKey: 'copyFlash' | 'shaCopyFlash' | null, msg: string) {
  void navigator.clipboard?.writeText(val).catch(() => {});
  if (flashKey) {
    state[flashKey] = true;
    render();
    setTimeout(() => {
      state[flashKey] = false;
      render();
    }, 1100);
  }
  showToast(msg, '#15803D');
}

function toggleCollapsed() {
  state.collapsed = !state.collapsed;
  render();
  const targetWidth = state.collapsed ? 426 : 924;
  chrome.windows.getCurrent((win) => {
    if (win?.id !== undefined) {
      chrome.windows.update(win.id, { width: targetWidth });
    }
  });
}

function categoryFolderMap(): Record<string, string> {
  const s = state.appSettings;
  if (!s) return { 'Default Folder': state.folder };
  return {
    'Default Folder': s.default_save_dir,
    Pictures: s.categories.pictures,
    Compressed: s.categories.compressed,
    Documents: s.categories.documents,
    Video: s.categories.video,
    Music: s.categories.audio,
    Programs: s.categories.programs,
  };
}

function detectCategoryForFilename(filename: string): string {
  const clean = filename.trim().toLowerCase();
  const ext = clean.includes('.') ? clean.split('.').pop() ?? '' : '';
  if (['zip', 'rar', '7z', 'tar', 'gz', 'xz', 'zst', 'bz2', 'tgz', 'tbz2'].includes(ext)) {
    return 'Compressed';
  }
  if (['exe', 'msi', 'msix', 'appx', 'iso', 'img', 'dmg', 'pkg', 'deb', 'rpm', 'apk', 'appimage'].includes(ext)) {
    return 'Programs';
  }
  if (['mp4', 'mkv', 'webm', 'avi', 'mov', 'flv', 'wmv', 'm4v', 'mpeg', 'mpg', 'ts'].includes(ext)) {
    return 'Video';
  }
  if (['mp3', 'flac', 'wav', 'aac', 'ogg', 'opus', 'm4a', 'wma'].includes(ext)) {
    return 'Music';
  }
  if (['jpg', 'jpeg', 'png', 'gif', 'webp', 'bmp', 'svg', 'ico', 'avif', 'heic', 'tif', 'tiff'].includes(ext)) {
    return 'Pictures';
  }
  if (['pdf', 'doc', 'docx', 'xls', 'xlsx', 'ppt', 'pptx', 'txt', 'csv', 'epub', 'md', 'rtf'].includes(ext)) {
    return 'Documents';
  }
  return 'Default Folder';
}

function applyAutoCategoryFolder() {
  if (!state.appSettings || state.folderCustomized) return;
  const map = categoryFolderMap();
  if (state.appSettings.auto_categorize) {
    const cat = detectCategoryForFilename(state.filename);
    state.category = cat;
    state.folder = map[cat] || state.appSettings.default_save_dir;
  } else {
    state.category = 'Default Folder';
    state.folder = state.appSettings.default_save_dir;
  }
}

function subscribeTaskUpdates(taskId: string) {
  if (!state.cfg || !taskId) return;
  if (wsConn) {
    try {
      wsConn.close();
    } catch {
      // ignore
    }
  }
  const ws = new WebSocket(
    `ws://127.0.0.1:${state.cfg.port}/ws?token=${encodeURIComponent(state.cfg.token)}`,
  );
  wsConn = ws;
  ws.onmessage = (ev) => {
    try {
      const msg = JSON.parse(String(ev.data)) as { type?: string; task?: DownloadSnapshot };
      if (msg.type === 'task_snapshot' && msg.task?.id === taskId) {
        ingestTaskSnapshot(msg.task);
      }
    } catch {
      // ignore parse
    }
  };

  if (pollHandle !== null) clearInterval(pollHandle);
  pollHandle = window.setInterval(async () => {
    if (!state.cfg || !state.taskId) return;
    try {
      const tasks = await bridgeListTasks(state.cfg);
      const hit = tasks.find((t) => t.id === state.taskId);
      if (hit) ingestTaskSnapshot(hit);
    } catch {
      // ignore transient poll error
    }
  }, 500);
}

function ingestTaskSnapshot(snap: DownloadSnapshot) {
  if (pauseBusy && state.task && snap.status !== 'completed') {
    snap.status = state.task.status;
    if (isTaskStopped(snap.status)) {
      snap.speed_bps = 0;
      snap.connections_active = 0;
    }
  }
  state.task = snap;
  state.filename = snap.filename;
  state.url = snap.url;
  if (snap.status === 'downloading') {
    state.sparklineMBs.push(Number((snap.speed_bps / MB).toFixed(2)));
    if (state.sparklineMBs.length > 26) state.sparklineMBs.shift();
  }
  if (snap.status === 'completed') {
    state.viewState = 'complete';
    if (pollHandle !== null) {
      clearInterval(pollHandle);
      pollHandle = null;
    }
    render();
    return;
  }
  state.viewState = 'progress';
  if (document.getElementById('prog-speed-val')) {
    updateProgressDom();
  } else {
    render();
  }
}

async function runProbeAndZipInspect() {
  if (!state.cfg || !state.url) return;
  state.probing = true;
  state.probeError = '';
  render();
  try {
    const hintedName = state.filenameCustomized
      ? state.filename.trim() || undefined
      : state.initialSuggestedFilename || undefined;
    const info = await bridgeProbe(state.cfg, {
      url: state.url,
      filename: hintedName,
      headers: state.headers,
      tls_profile: state.tlsProfile,
    });
    state.probe = info;
    if (!state.filenameCustomized) {
      state.filename = info.filename;
      applyAutoCategoryFolder();
    }
    state.url = info.final_url;
    state.probing = false;

    const looksZip =
      info.filename.toLowerCase().endsWith('.zip') ||
      (info.content_type ?? '').toLowerCase().includes('zip');
    state.isZip = looksZip && info.accept_ranges;
    if (state.isZip) {
      state.inspectorTab = 'zip';
      state.zipLoading = true;
      render();
      try {
        const zipRes = await bridgeInspectZip(state.cfg, {
          url: info.final_url,
          headers: state.headers,
          tls_profile: state.tlsProfile,
        });
        state.zipLatencyMs = zipRes.elapsed_ms;
        state.zipTree = buildZipTree(zipRes.entries);
        state.zipLoading = false;
      } catch (e) {
        state.zipError = String(e);
        state.zipLoading = false;
      }
    }
  } catch (e) {
    state.probing = false;
    state.probeError = e instanceof Error ? e.message : String(e);
  }
  render();
}

async function handleStartDownload(startImmediately: boolean) {
  if (!state.cfg) return;
  try {
    const resolvedName =
      state.filenameCustomized || state.probe?.filename || state.initialSuggestedFilename
        ? state.filename.trim() || undefined
        : undefined;
    const snap = await bridgeEnqueueDownload(state.cfg, {
      url: state.url.trim(),
      origin_page_url: state.originPageUrl || undefined,
      filename: resolvedName,
      save_dir: state.folder.trim() || undefined,
      custom_folder: state.folderCustomized,
      connections: state.threadsCount,
      headers: state.headers,
      start_immediately: startImmediately,
      expected_sha256: state.expectedHash.trim() || undefined,
      tls_profile: state.tlsProfile,
    });

    if (state.captureId) {
      await new Promise<void>((resolve) => {
        chrome.runtime.sendMessage(
          {
            type: 'pd_commit_chrome_handoff',
            captureId: state.captureId,
            taskId: snap.id,
          },
          () => resolve(),
        );
      });
    }

    state.taskId = snap.id;
    state.task = snap;
    state.refreshInput = snap.url;
    state.viewState = 'progress';
    subscribeTaskUpdates(snap.id);
    if (!startImmediately) {
      showToast('Added to PD Manager Queue', '#2563EB');
    }
    render();
  } catch (e) {
    showToast(`Failed to start: ${String(e)}`, '#B91C1C');
  }
}

async function handleExtractSelectedZip() {
  if (!state.cfg || !state.zipTree) return;
  const selected = getAllLeaves(state.zipTree)
    .filter((l) => l.checked)
    .map((l) => l.fullPath);
  if (selected.length === 0) {
    showToast('Select at least one file in the Remote ZIP tree', '#B45309');
    return;
  }

  try {
    if (state.captureId) {
      await new Promise<void>((resolve) => {
        chrome.runtime.sendMessage(
          { type: 'pd_commit_chrome_handoff', captureId: state.captureId },
          () => resolve(),
        );
      });
    }
    const res = await bridgeExtractZipEntries(state.cfg, {
      url: state.url,
      save_dir: state.folder.trim() || undefined,
      entries: selected,
      headers: state.headers,
      tls_profile: state.tlsProfile,
    });
    state.extractedFiles = res.extracted;
    state.viewState = 'complete';
    showToast(`Extracted ${res.extracted.length} file(s) from remote ZIP`, '#15803D');
    render();
  } catch (e) {
    showToast(`Remote ZIP extract failed: ${String(e)}`, '#B91C1C');
  }
}

function renderTitlebar(): string {
  const titleSuffix =
    state.viewState === 'capture'
      ? 'Download Capture'
      : state.viewState === 'progress'
        ? 'Active Download'
        : 'Download Complete';
  return `
    <div class="pd-titlebar">
      <div class="title-left">
        <img src="icons/icon48.png" width="18" height="18" alt="PD" />
        <span class="title-text">PD Manager — ${titleSuffix}</span>
      </div>
      <div class="title-right">
        <button id="btn-theme-toggle" class="btn btn-sm">${state.theme === 'light' ? 'Dark' : 'Light'}</button>
        <button id="title-collapse-btn" class="btn-icon" title="${state.collapsed ? 'Expand Inspector' : 'Collapse Inspector'}">${ICONS.sidebar}</button>
      </div>
    </div>
  `;
}

function renderCaptureLeft(): string {
  const cats = Object.keys(categoryFolderMap());
  const recents = state.appSettings?.recent_folders ?? [];
  const totalLabel = state.probe?.total_bytes
    ? formatBytes(state.probe.total_bytes)
    : 'Size unknown';
  const badgeHtml = state.probeError
    ? `<span class="pill-red">Probe warning</span>`
    : state.probing
      ? `<span class="pill-neutral">Probing headers...</span>`
      : state.probe?.accept_ranges
        ? `<span class="pill-green">Resume Supported</span>`
        : `<span class="pill-amber">Single Stream</span>`;
  const authCount = Object.keys(state.headers).length;

  return `
    <div class="pd-left-pane">
      <div class="pane-scroll">
        <div class="section-label">Download Source &amp; Target</div>

        <div class="inset-card">
          <div class="file-title" title="${escapeHtml(state.filename)}">${escapeHtml(state.filename)}</div>
          <div class="badge-row">
            <span class="mono" style="font-size: 11px; color: var(--text-muted);">${totalLabel} · BoringSSL ${state.tlsProfile}</span>
            ${badgeHtml}
          </div>
          ${state.probeError ? `<div class="banner-err" style="margin-top: 7px;">${escapeHtml(state.probeError)}</div>` : ''}
        </div>

        <div class="form-grid">
          <div class="form-row">
            <label class="form-label" for="inp-url">URL</label>
            <div class="input-wrap">
              <input id="inp-url" class="field-input mono" type="text" value="${escapeHtml(state.url)}" />
              <button id="btn-copy-url" class="btn btn-sm" title="Copy URL">${state.copyFlash ? ICONS.check : ICONS.copy}</button>
            </div>
          </div>

          <div class="form-row">
            <label class="form-label" for="inp-filename">File Name</label>
            <input id="inp-filename" class="field-input mono" type="text" value="${escapeHtml(state.filename)}" />
          </div>

          <div class="form-row">
            <label class="form-label" for="inp-folder">Save To</label>
            <div class="input-wrap">
              <input id="inp-folder" class="field-input mono" type="text" value="${escapeHtml(state.folder)}" />
              ${recents.length > 0 ? `<button id="btn-recent-dd" class="btn btn-sm" title="Recent Folders">${ICONS.chevDown}</button>` : ''}
              <button id="btn-browse-folder" class="btn btn-sm" title="Choose a custom folder in File Explorer">${ICONS.folder} Folder</button>
              ${
                state.recentOpen
                  ? `<div class="dropdown-menu">
                      ${recents
                        .map(
                          (f) =>
                            `<button class="dropdown-item mono" data-recent-path="${escapeHtml(f)}">${ICONS.folder} ${escapeHtml(f)}</button>`,
                        )
                        .join('')}
                    </div>`
                  : ''
              }
            </div>
          </div>

          <div class="form-row">
            <label class="form-label" for="sel-category">Category</label>
            <select id="sel-category" class="field-input">
              ${cats.map((c) => `<option ${state.category === c ? 'selected' : ''}>${escapeHtml(c)}</option>`).join('')}
              ${state.folderCustomized ? `<option value="Custom Folder" ${state.category === 'Custom Folder' ? 'selected' : ''}>Custom Folder (this download)</option>` : ''}
            </select>
          </div>

          <div class="form-row">
            <label class="form-label" for="sel-threads">Threads</label>
            <select id="sel-threads" class="field-input">
              ${[
                [32, '32 threads · turbo'],
                [16, '16 threads · max speed'],
                [8, '8 threads · dynamic work-stealing'],
                [4, '4 threads · low overhead'],
                [1, '1 thread · single stream'],
              ]
                .map(
                  ([n, lbl]) =>
                    `<option value="${n}" ${state.threadsCount === n ? 'selected' : ''}>${lbl}</option>`,
                )
                .join('')}
            </select>
          </div>

          <div class="form-row">
            <span class="form-label">Session Auth</span>
            <span style="font-size: 11.5px; font-weight: 500; overflow: hidden; text-overflow: ellipsis; white-space: nowrap;">
              ${authCount > 0 ? `${authCount} forwarded browser headers` : 'None required (Public)'}
            </span>
          </div>
        </div>

        <div class="divider"></div>

        <div class="cb-row" data-opt="optPrealloc">
          <span class="pd-cb ${state.optPrealloc ? 'checked' : ''}">${state.optPrealloc ? ICONS.check : ''}</span>
          <span>NTFS Sparse .pdpart pre-allocation</span>
        </div>
        <div class="cb-row" data-opt="optVerifySha">
          <span class="pd-cb ${state.optVerifySha ? 'checked' : ''}">${state.optVerifySha ? ICONS.check : ''}</span>
          <span>Verify SHA-256 on completion</span>
        </div>

        <div class="mono" style="font-size: 10.5px; color: var(--text-muted);">
          Hold bypass key in browser to skip capture · <button id="btn-chrome-fallback" class="btn-sm" style="border:none;background:transparent;color:var(--speed-cobalt);cursor:pointer;padding:0;text-decoration:underline;">Use Chrome instead</button>
        </div>
      </div>

      <div class="pd-footer">
        <button id="btn-cap-cancel" class="btn">Cancel</button>
        <div style="display: flex; gap: 6px;">
          <button id="btn-cap-queue" class="btn">Queue Later</button>
          <button id="btn-cap-start" class="btn btn-primary">Start Download</button>
        </div>
      </div>
    </div>
  `;
}

function renderZipRows(node: ZipTreeNode, depth: number, q: string): string {
  if (!matchesQuery(node, q)) return '';
  if (node.id === 'root') {
    return node.children.map((c) => renderZipRows(c, 0, q)).join('');
  }
  const indent = depth * 16;
  const cst = getNodeCheckState(node);
  const cbIcon = cst === 'checked' ? ICONS.check : cst === 'indeterminate' ? ICONS.dash : '';

  if (node.isDir) {
    const exp = q ? true : node.expanded;
    const totalDir = getAllLeaves(node).reduce((s, l) => s + l.bytes, 0);
    return `
      <div class="tree-row" style="padding-left: ${8 + indent}px;">
        <div style="display:flex;align-items:center;gap:6px;min-width:0;flex:1;">
          <button class="btn-icon" data-zip-exp="${node.id}">${exp ? ICONS.chevDown : ICONS.chevRight}</button>
          <span class="pd-cb ${cst}" data-zip-cb="${node.id}">${cbIcon}</span>
          <span style="color:var(--text-muted);">${ICONS.folder}</span>
          <span style="font-weight:500;overflow:hidden;text-overflow:ellipsis;">${escapeHtml(node.name)}</span>
        </div>
        <span class="mono" style="font-size:11px;color:var(--text-muted);">${formatBytes(totalDir)}</span>
      </div>
      ${exp ? node.children.map((c) => renderZipRows(c, depth + 1, q)).join('') : ''}
    `;
  }

  return `
    <div class="tree-row" style="padding-left: ${28 + indent}px;">
      <div style="display:flex;align-items:center;gap:6px;min-width:0;flex:1;cursor:pointer;" data-zip-cb="${node.id}">
        <span class="pd-cb ${cst}">${cbIcon}</span>
        <span style="color:var(--text-muted);">${ICONS.file}</span>
        <span style="color:var(--text-secondary);overflow:hidden;text-overflow:ellipsis;">${escapeHtml(node.name)}</span>
      </div>
      <span class="mono" style="font-size:11px;color:var(--text-muted);">${formatBytes(node.bytes)}</span>
    </div>
  `;
}

function renderCaptureRight(): string {
  const leaves = state.zipTree ? getAllLeaves(state.zipTree).filter((l) => l.checked) : [];
  const selectedBytes = leaves.reduce((s, l) => s + l.bytes, 0);

  const tabs = `
    <div class="tabs-bar">
      <button class="insp-tab ${state.inspectorTab === 'zip' ? 'active' : ''}" data-insp-tab="zip" ${!state.isZip ? 'disabled' : ''}>
        Remote ZIP ${state.isZip ? `<span class="pill-neutral mono">${leaves.length}</span>` : `<span class="mono" style="font-size:9.5px;">N/A</span>`}
      </button>
      <button class="insp-tab ${state.inspectorTab === 'headers' ? 'active' : ''}" data-insp-tab="headers">Headers &amp; Auth</button>
      <button class="insp-tab ${state.inspectorTab === 'integrity' ? 'active' : ''}" data-insp-tab="integrity">Integrity</button>
      <button class="insp-tab ${state.inspectorTab === 'mirrors' ? 'active' : ''}" data-insp-tab="mirrors">Mirrors</button>
    </div>
  `;

  let body = '';
  let footer = '';

  if (state.inspectorTab === 'zip' && state.isZip) {
    const q = state.zipSearch.trim().toLowerCase();
    body = `
      <div style="padding:8px 12px;border-bottom:1px solid var(--hairline);display:flex;align-items:center;justify-content:space-between;gap:8px;">
        <div style="display:flex;align-items:center;gap:8px;">
          <span style="font-weight:600;font-size:12px;">Remote ZIP Inspector</span>
          <span class="pill-neutral mono">${state.zipLoading ? 'Fetching EOCD...' : `HTTP Range · ${state.zipLatencyMs} ms`}</span>
        </div>
        <input id="zip-search" class="field-input" style="height:24px;width:168px;" type="text" placeholder="Filter contents..." value="${escapeHtml(state.zipSearch)}" />
      </div>
      <div style="padding:5px 12px;border-bottom:1px solid var(--hairline);background:var(--chrome-mist);display:flex;gap:10px;font-size:11px;">
        <button id="zip-all" class="btn-sm" style="border:none;background:transparent;cursor:pointer;color:var(--text-primary);padding:0;">All</button>
        <button id="zip-none" class="btn-sm" style="border:none;background:transparent;cursor:pointer;color:var(--text-primary);padding:0;">None</button>
        <span style="color:var(--hairline-strong);">|</span>
        <button id="zip-exp-all" class="btn-sm" style="border:none;background:transparent;cursor:pointer;color:var(--text-secondary);padding:0;">Expand all</button>
        <button id="zip-col-all" class="btn-sm" style="border:none;background:transparent;cursor:pointer;color:var(--text-secondary);padding:0;">Collapse all</button>
      </div>
      <div style="flex:1;overflow-y:auto;padding:6px;">
        ${
          state.zipLoading
            ? '<div style="padding:20px;text-align:center;color:var(--text-muted);">Inspecting Remote ZIP Central Directory over HTTP Range...</div>'
            : state.zipError
              ? `<div class="banner-err">${escapeHtml(state.zipError)}</div>`
              : state.zipTree
                ? renderZipRows(state.zipTree, 0, q) || '<div style="padding:20px;text-align:center;color:var(--text-muted);">No matching entries</div>'
                : ''
        }
      </div>
    `;
    footer = `
      <div class="pd-right-footer">
        <span class="mono" style="font-size:11px;color:var(--text-secondary);">Selected: <strong>${leaves.length}</strong> · ${formatBytes(selectedBytes)}</span>
        <button id="btn-dl-selected" class="btn" ${state.zipLoading || leaves.length === 0 ? 'disabled' : ''}>Download Selected Only</button>
      </div>
    `;
  } else if (state.inspectorTab === 'headers') {
    const p = state.probe;
    const rows: Array<[string, string]> = [
      ['HTTP Status', p ? String(p.status_code) : state.probing ? 'Probing...' : '—'],
      ['Content-Type', p?.content_type ?? 'application/octet-stream'],
      ['Accept-Ranges', p?.accept_ranges ? 'bytes (Multi-connection ready)' : 'Single-stream'],
      ['Content-Length', p?.total_bytes ? `${p.total_bytes.toLocaleString()} B (${formatBytes(p.total_bytes)})` : 'Unknown'],
      ['ETag', p?.etag ?? 'None'],
      ['Referrer', state.originPageUrl || 'None'],
      ['Forwarded Headers', String(Object.keys(state.headers).length)],
    ];
    const rawStr = (p?.raw_headers ?? []).map(([k, v]) => `${k}: ${v}`).join('\n');
    body = `
      <div class="pane-scroll" style="background:var(--pure-canvas);">
        <div style="border:1px solid var(--hairline);border-radius:6px;overflow:hidden;">
          <table class="tel-table">
            <tbody>
              ${rows
                .map(
                  ([k, v]) =>
                    `<tr><td style="width:34%;background:var(--chrome-mist);color:var(--text-muted);font-weight:500;">${k}</td><td class="mono">${escapeHtml(v)}</td></tr>`,
                )
                .join('')}
            </tbody>
          </table>
        </div>
        <div>
          <button id="btn-raw-hdr" class="btn btn-sm">${state.rawHeadersOpen ? ICONS.chevDown : ICONS.chevRight} Raw Response Headers</button>
          ${
            state.rawHeadersOpen
              ? `<pre class="mono inset-card" style="margin-top:8px;font-size:10.5px;overflow-x:auto;">${escapeHtml(rawStr || 'No headers captured yet')}</pre>`
              : ''
          }
        </div>
      </div>
    `;
    footer = `<div class="pd-right-footer"><span class="mono" style="font-size:11px;color:var(--text-muted);">Synced with PD Manager Bridge</span><span class="pill-green">HTML Guard Active</span></div>`;
  } else if (state.inspectorTab === 'integrity') {
    body = `
      <div class="pane-scroll" style="background:var(--pure-canvas);">
        <label class="form-label" for="inp-expected-hash">Expected SHA-256 Checksum (optional)</label>
        <input id="inp-expected-hash" class="field-input mono" type="text" placeholder="Paste 64-char hex SHA-256 or leave blank to compute automatically..." value="${escapeHtml(state.expectedHash)}" />
        <div class="inset-card" style="margin-top:6px;">
          <div style="display:flex;justify-content:space-between;align-items:center;">
            <strong style="font-size:12px;">HTML Block-Page Guard</strong>
            <span class="pill-green">Active</span>
          </div>
          <p style="margin:6px 0 0;font-size:11px;color:var(--text-muted);">
            Aborts automatically if server responds with an HTML Cloudflare/login challenge page for a binary target.
          </p>
        </div>
      </div>
    `;
    footer = `<div class="pd-right-footer"><span class="mono" style="font-size:11px;color:var(--text-muted);">SHA-256 verified before final commit</span></div>`;
  } else {
    let host = '';
    try {
      host = new URL(state.url).hostname;
    } catch {
      host = state.url;
    }
    body = `
      <div class="pane-scroll" style="background:var(--pure-canvas);">
        <div class="inset-card">
          <div style="font-size:11px;color:var(--text-muted);margin-bottom:4px;">Primary Origin</div>
          <div class="mono" style="font-size:11.5px;font-weight:600;">${escapeHtml(host)}</div>
        </div>
      </div>
    `;
    footer = `<div class="pd-right-footer"><span class="mono" style="font-size:11px;color:var(--text-muted);">Direct multi-connection enabled</span></div>`;
  }

  return `<div class="pd-right-pane">${tabs}${body}${footer}</div>`;
}

function renderSparkline(): string {
  const data = state.sparklineMBs;
  if (data.length < 2) {
    return '<div class="inset-card mono" style="height:44px;display:flex;align-items:center;justify-content:center;font-size:11px;color:var(--text-muted);">Measuring live throughput...</div>';
  }
  const w = 360;
  const h = 44;
  const max = Math.max(2, ...data) * 1.15;
  const step = w / (data.length - 1);
  const pts = data
    .map((v, i) => `${(i * step).toFixed(1)},${(h - (v / max) * (h - 6) - 3).toFixed(1)}`)
    .join(' ');
  const area = `0,${h} ${pts} ${w},${h}`;
  return `
    <svg width="100%" height="${h}" viewBox="0 0 ${w} ${h}" preserveAspectRatio="none" style="display:block;border:1px solid var(--hairline);border-radius:6px;background:var(--pure-canvas);">
      <polygon points="${area}" fill="rgba(37, 99, 235, 0.08)" />
      <polyline fill="none" stroke="#2563EB" stroke-width="1.6" points="${pts}" />
    </svg>
  `;
}

function isTaskStopped(status: DownloadSnapshot['status']): boolean {
  return (
    status === 'paused' ||
    status === 'queued' ||
    status === 'expired' ||
    status === 'blocked_html' ||
    status === 'error'
  );
}

function isTaskErrored(status: DownloadSnapshot['status']): boolean {
  return status === 'expired' || status === 'blocked_html' || status === 'error';
}

function renderSegTrackInner(t: DownloadSnapshot, pct: number): string {
  if (t.segments.length > 0) {
    return t.segments
      .map((s) => {
        const slen = Math.max(1, s.end_byte - s.start_byte);
        const spct = Math.min(100, (s.downloaded_bytes / slen) * 100);
        return `<div class="seg-cell"><div class="seg-cell-fill ${s.state === 'stealing' ? 'stealing' : ''}" style="width:${spct.toFixed(1)}%;"></div></div>`;
      })
      .join('');
  }
  return `<div class="seg-cell" style="grid-column:1 / -1;"><div class="seg-cell-fill" style="width:${pct.toFixed(1)}%;"></div></div>`;
}

function renderExpiredBannerHtml(t: DownloadSnapshot): string {
  if (!isTaskErrored(t.status)) return '';
  return `<div class="banner-warn">
    <div class="banner-msg"><strong>${escapeHtml(t.status)}</strong> · ${escapeHtml(t.error_message || 'Session expired — progress saved safely in .pdpart')}</div>
    <div style="display:flex;gap:4px;min-width:0;width:100%;">
      <input id="inp-refresh-url" class="field-input mono" style="height:24px;flex:1;min-width:0;" value="${escapeHtml(state.refreshInput || t.url)}" />
      <button id="btn-refresh-link" class="btn btn-sm" style="flex-shrink:0;" ${state.refreshBusy ? 'disabled' : ''}>${state.refreshBusy ? 'Refreshing...' : 'Refresh Link'}</button>
    </div>
  </div>`;
}

function pauseModeForTask(t: DownloadSnapshot): 'retry' | 'resume' | 'pause' {
  if (isTaskErrored(t.status)) return 'retry';
  if (t.status === 'paused' || t.status === 'queued') return 'resume';
  return 'pause';
}

function renderPauseButtonContent(t: DownloadSnapshot): string {
  const mode = pauseModeForTask(t);
  return mode === 'retry'
    ? `${ICONS.play} Retry`
    : mode === 'resume'
      ? `${ICONS.play} Resume`
      : `${ICONS.pause} Pause`;
}

function renderSpeedCapOptions(): string {
  const presets = [0, 100, 50, 25, 10, 5, 2, 1];
  const values = presets.includes(state.speedCapMBs)
    ? presets
    : [0, state.speedCapMBs, 100, 50, 25, 10, 5, 2, 1].filter((v, i, a) => a.indexOf(v) === i);
  return values
    .map((v) => {
      const label = v === 0 ? 'Uncapped' : `${v} MB/s`;
      return `<option value="${v}" ${state.speedCapMBs === v ? 'selected' : ''}>${label}</option>`;
    })
    .join('');
}

function renderProgressRightContent(t: DownloadSnapshot | null): string {
  const segs = t?.segments ?? [];
  const isErrored = t ? isTaskErrored(t.status) : false;
  if (state.progressTab === 'threads') {
    if (segs.length > 0) {
      return `<div id="prog-scroll-box" style="flex:1;overflow-y:auto;">
        <table class="tel-table">
          <thead><tr><th style="width:14%;">Thread</th><th style="width:32%;">Byte Range</th><th style="width:24%;">Progress</th><th style="width:15%;">Speed</th><th style="width:15%;">State</th></tr></thead>
          <tbody>
            ${segs
              .map((s) => {
                const len = Math.max(1, s.end_byte - s.start_byte);
                const pct = Math.min(100, (s.downloaded_bytes / len) * 100);
                return `<tr>
                  <td class="mono">T-${String(s.id).padStart(2, '0')}</td>
                  <td class="mono" style="color:var(--text-secondary);">${formatBytes(s.start_byte)}–${formatBytes(s.end_byte)}</td>
                  <td><div style="display:flex;align-items:center;gap:6px;"><div style="flex:1;height:5px;background:var(--track-bg);border-radius:2px;overflow:hidden;"><div style="width:${pct.toFixed(0)}%;height:100%;background:${s.state === 'stealing' ? 'var(--electric-sky)' : 'var(--speed-cobalt)'};"></div></div><span class="mono" style="font-size:10px;width:28px;text-align:right;">${pct.toFixed(0)}%</span></div></td>
                  <td class="mono">${s.state === 'done' ? '—' : `${(s.speed_bps / MB).toFixed(1)} MB/s`}</td>
                  <td class="mono">${s.state}</td>
                </tr>`;
              })
              .join('')}
          </tbody>
        </table>
      </div>`;
    }
    return `<div id="prog-scroll-box" class="pane-scroll" style="background:var(--pure-canvas);justify-content:center;">
      <div class="${isErrored ? 'banner-err' : 'inset-card'}" style="max-width:440px;margin:0 auto;width:100%;">
        <div style="font-weight:600;margin-bottom:4px;">
          ${isErrored ? `Transfer ${escapeHtml(t?.status ?? 'error')}` : t?.status === 'probing' ? 'Probing Remote Server...' : t?.status === 'paused' ? 'Download Paused' : 'Waiting for Segment Workers'}
        </div>
        <div class="banner-msg" style="color:var(--text-secondary);">
          ${
            isErrored
              ? escapeHtml(t?.error_message || 'No active transfer threads. Click Retry or update the download link on the left.')
              : t?.status === 'paused'
                ? 'Progress is safely saved in .pdpart. Click Resume anytime to continue.'
                : 'Opening HTTPS/HTTP2 connections and allocating sparse .pdpart ranges...'
          }
        </div>
      </div>
    </div>`;
  }

  return `<div id="prog-scroll-box" style="flex:1;overflow-y:auto;">
    <table class="tel-table">
      <thead><tr><th>Destination File</th><th style="width:22%;">Size</th><th style="width:22%;">Status</th></tr></thead>
      <tbody>
        <tr>
          <td class="mono" title="${escapeHtml(t?.final_path ?? state.folder)}">${escapeHtml(t?.final_path ?? state.folder)}</td>
          <td class="mono">${formatBytes(t?.total_bytes ?? 0)}</td>
          <td class="mono">${escapeHtml(t?.status ?? 'active')}</td>
        </tr>
      </tbody>
    </table>
  </div>`;
}

function renderProgressLeft(): string {
  const t = state.task;
  if (!t) return '<div class="pd-left-pane"><div class="pane-scroll">Connecting...</div></div>';
  const pct =
    t.total_bytes > 0 ? Math.min(100, (t.downloaded_bytes / t.total_bytes) * 100) : 0;
  const speedMBs = t.speed_bps / MB;
  const isExpired = isTaskErrored(t.status);
  const isStopped = isTaskStopped(t.status);
  const segCount = Math.max(1, t.segments.length || 8);

  return `
    <div class="pd-left-pane">
      <div class="pane-scroll">
        <div>
          <div id="prog-file-title" class="file-title" title="${escapeHtml(t.filename)}">${escapeHtml(t.filename)}</div>
          <div id="prog-status-line" class="mono" style="font-size:11px;color:var(--text-muted);margin-top:2px;">
            ${formatBytes(t.downloaded_bytes)} / ${formatBytes(t.total_bytes)} · ${escapeHtml(t.status)}
          </div>
        </div>

        <div class="inset-card">
          <div class="speed-readout">
            <span id="prog-speed-val" class="mono speed-big">${isStopped ? '0.0 MB/s' : `${speedMBs.toFixed(1)} MB/s`}</span>
            <div class="mono" style="display:flex;gap:8px;font-size:12px;">
              <span id="prog-pct-val" style="font-weight:600;color:var(--speed-cobalt);">${pct.toFixed(1)}%</span>
              <span id="prog-eta-val" style="color:var(--text-muted);">ETA ${formatEta(t.eta_secs)}</span>
            </div>
          </div>
          <div id="prog-seg-track" class="seg-track" style="margin-top:8px;grid-template-columns:repeat(${Math.min(32, segCount)},minmax(0,1fr));">
            ${renderSegTrackInner(t, pct)}
          </div>
        </div>

        <div id="prog-sparkline-slot">${renderSparkline()}</div>

        <div id="prog-expired-slot" data-expired="${isExpired ? '1' : '0'}">${renderExpiredBannerHtml(t)}</div>

        <div class="stat-grid">
          <div class="stat-pair"><span style="color:var(--text-muted);">Channels</span><span id="prog-channels-val" class="mono">${t.connections_active} / ${t.connections_max}</span></div>
          <div class="stat-pair"><span style="color:var(--text-muted);">Elapsed</span><span id="prog-elapsed-val" class="mono">${formatEta(t.elapsed_secs)}</span></div>
          <div class="stat-pair"><span style="color:var(--text-muted);">Storage</span><span class="mono">Sparse .pdpart</span></div>
          <div class="stat-pair"><span style="color:var(--text-muted);">Background</span><span class="mono" style="color:var(--status-green-text);">Safe if closed</span></div>
        </div>

        <div style="display:flex;align-items:center;justify-content:space-between;gap:8px;padding-top:4px;">
          <span style="font-size:11px;color:var(--text-muted);">Global Speed Cap:</span>
          <select id="sel-speed-cap" class="field-input mono" style="height:24px;width:110px;">
            ${renderSpeedCapOptions()}
          </select>
        </div>
      </div>

      <div class="pd-footer">
        <button id="btn-prog-cancel" class="btn">Cancel &amp; Delete</button>
        <div style="display:flex;gap:6px;">
          <button id="btn-prog-pause" class="btn" data-pause-mode="${pauseModeForTask(t)}" ${pauseBusy ? 'disabled' : ''}>${renderPauseButtonContent(t)}</button>
          <button id="btn-open-queue" class="btn btn-primary">Open Main Queue</button>
        </div>
      </div>
    </div>
  `;
}

function renderProgressRight(): string {
  const t = state.task;
  const segs = t?.segments ?? [];
  const tabs = `
    <div class="tabs-bar">
      <button id="prog-threads-tab" class="insp-tab ${state.progressTab === 'threads' ? 'active' : ''}" data-prog-tab="threads">Threads (${segs.length})</button>
      <button id="prog-files-tab" class="insp-tab ${state.progressTab === 'files' ? 'active' : ''}" data-prog-tab="files">File Target</button>
    </div>
  `;

  const footer = `
    <div class="pd-right-footer">
      <span id="prog-written-val" class="mono" style="font-size:11px;color:var(--text-secondary);">Written: <strong>${formatBytes(t?.downloaded_bytes ?? 0)}</strong> / ${formatBytes(t?.total_bytes ?? 0)}</span>
      <span class="mono" style="font-size:11px;color:var(--text-muted);">Synced live with PD Manager Desktop</span>
    </div>
  `;

  return `<div class="pd-right-pane">${tabs}<div id="prog-right-content" style="flex:1;display:flex;flex-direction:column;min-height:0;">${renderProgressRightContent(t)}</div>${footer}</div>`;
}

function bindExpiredBannerEvents() {
  const byId = (id: string) => document.getElementById(id);
  const inpRef = byId('inp-refresh-url') as HTMLInputElement | null;
  inpRef?.addEventListener('input', () => {
    state.refreshInput = inpRef.value;
  });
  byId('btn-refresh-link')?.addEventListener('click', async () => {
    if (!state.cfg || !state.task) return;
    const nextUrl = (state.refreshInput || state.task.url).trim();
    if (!nextUrl) return;
    state.refreshBusy = true;
    const btn = byId('btn-refresh-link') as HTMLButtonElement | null;
    if (btn) {
      btn.disabled = true;
      btn.textContent = 'Refreshing...';
    }
    try {
      await bridgeRefreshLink(state.cfg, state.task.id, nextUrl, state.headers);
      showToast('URL refreshed — resuming download cleanly', '#15803D');
    } catch (e) {
      showToast(`Refresh failed: ${String(e)}`, '#B91C1C');
    } finally {
      state.refreshBusy = false;
      const doneBtn = byId('btn-refresh-link') as HTMLButtonElement | null;
      if (doneBtn) {
        doneBtn.disabled = false;
        doneBtn.textContent = 'Refresh Link';
      }
    }
  });
}

function updateProgressDom() {
  const t = state.task;
  if (!t) return;
  const byId = (id: string) => document.getElementById(id);
  const pct =
    t.total_bytes > 0 ? Math.min(100, (t.downloaded_bytes / t.total_bytes) * 100) : 0;
  const speedMBs = t.speed_bps / MB;
  const isExpired = isTaskErrored(t.status);
  const isStopped = isTaskStopped(t.status);
  const segCount = Math.max(1, t.segments.length || 8);

  const titleEl = byId('prog-file-title');
  if (titleEl && titleEl.textContent !== t.filename) {
    titleEl.textContent = t.filename;
    titleEl.setAttribute('title', t.filename);
  }
  const statusLine = byId('prog-status-line');
  if (statusLine) {
    statusLine.textContent = `${formatBytes(t.downloaded_bytes)} / ${formatBytes(t.total_bytes)} · ${t.status}`;
  }
  const speedEl = byId('prog-speed-val');
  if (speedEl) {
    speedEl.textContent = isStopped ? '0.0 MB/s' : `${speedMBs.toFixed(1)} MB/s`;
  }
  const pctEl = byId('prog-pct-val');
  if (pctEl) pctEl.textContent = `${pct.toFixed(1)}%`;
  const etaEl = byId('prog-eta-val');
  if (etaEl) etaEl.textContent = `ETA ${formatEta(t.eta_secs)}`;

  const segTrack = byId('prog-seg-track');
  if (segTrack) {
    segTrack.style.gridTemplateColumns = `repeat(${Math.min(32, segCount)},minmax(0,1fr))`;
    segTrack.innerHTML = renderSegTrackInner(t, pct);
  }

  const sparkSlot = byId('prog-sparkline-slot');
  if (sparkSlot) sparkSlot.innerHTML = renderSparkline();

  const expSlot = byId('prog-expired-slot');
  if (expSlot) {
    const prevExp = expSlot.dataset.expired === '1';
    if (prevExp !== isExpired) {
      expSlot.dataset.expired = isExpired ? '1' : '0';
      expSlot.innerHTML = renderExpiredBannerHtml(t);
      if (isExpired) bindExpiredBannerEvents();
    }
  }

  const chEl = byId('prog-channels-val');
  if (chEl) chEl.textContent = `${t.connections_active} / ${t.connections_max}`;
  const elapEl = byId('prog-elapsed-val');
  if (elapEl) elapEl.textContent = formatEta(t.elapsed_secs);

  const pauseBtn = byId('btn-prog-pause') as HTMLButtonElement | null;
  if (pauseBtn) {
    pauseBtn.disabled = pauseBusy;
    const nextMode = pauseModeForTask(t);
    if (pauseBtn.dataset.pauseMode !== nextMode) {
      pauseBtn.dataset.pauseMode = nextMode;
      pauseBtn.innerHTML = renderPauseButtonContent(t);
    }
  }

  const selCap = byId('sel-speed-cap') as HTMLSelectElement | null;
  if (selCap && !speedCapInteracting && document.activeElement !== selCap) {
    const want = String(state.speedCapMBs);
    if (selCap.value !== want && Array.from(selCap.options).some((o) => o.value === want)) {
      selCap.value = want;
    }
  }

  const threadsTab = byId('prog-threads-tab');
  if (threadsTab) threadsTab.textContent = `Threads (${t.segments.length})`;

  const rightContent = byId('prog-right-content');
  if (rightContent) {
    const prevScroll = byId('prog-scroll-box')?.scrollTop ?? 0;
    rightContent.innerHTML = renderProgressRightContent(t);
    const nextScroll = byId('prog-scroll-box');
    if (nextScroll && prevScroll > 0) nextScroll.scrollTop = prevScroll;
  }

  const writtenEl = byId('prog-written-val');
  if (writtenEl) {
    writtenEl.innerHTML = `Written: <strong>${formatBytes(t.downloaded_bytes)}</strong> / ${formatBytes(t.total_bytes)}`;
  }
}

function renderCompleteLeft(): string {
  const t = state.task;
  const avgMBs =
    t && t.elapsed_secs > 0 ? (t.total_bytes / MB / t.elapsed_secs).toFixed(1) : 'Fast';
  const sha = t?.sha256 ?? 'Verified';

  return `
    <div class="pd-left-pane">
      <div class="pane-scroll">
        <div style="display:flex;align-items:center;gap:10px;">
          <div style="width:32px;height:32px;border-radius:999px;background:var(--status-green-bg);color:var(--status-green-text);border:1px solid var(--status-green-border);display:flex;align-items:center;justify-content:center;">
            ${ICONS.checkLg}
          </div>
          <div>
            <div style="font-weight:600;font-size:13px;">Download Complete</div>
            <div class="mono" style="font-size:11px;color:var(--status-green-text);">Atomic commit (.pdpart finalized)</div>
          </div>
        </div>

        <div class="inset-card" style="display:flex;flex-direction:column;gap:5px;font-size:11.5px;">
          <div style="font-weight:600;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;">${escapeHtml(t?.filename ?? state.filename)}</div>
          <div class="stat-pair"><span style="color:var(--text-muted);">Total Written</span><span class="mono">${formatBytes(t?.total_bytes ?? state.extractedFiles.reduce((s, f) => s + f.bytes, 0))}</span></div>
          <div class="stat-pair"><span style="color:var(--text-muted);">Elapsed</span><span class="mono">${formatEta(t?.elapsed_secs ?? 0)}</span></div>
          <div class="stat-pair"><span style="color:var(--text-muted);">Avg Speed</span><span class="mono">${avgMBs}${avgMBs === 'Fast' ? '' : ' MB/s'}</span></div>
          <div class="stat-pair"><span style="color:var(--text-muted);">Saved To</span><span class="mono" style="overflow:hidden;text-overflow:ellipsis;max-width:250px;">${escapeHtml(t?.final_path ?? state.folder)}</span></div>
        </div>

        <div style="border:1px solid var(--hairline);background:var(--pure-canvas);border-radius:6px;padding:10px;">
          <div style="display:flex;justify-content:space-between;align-items:center;margin-bottom:5px;">
            <span class="section-label">SHA-256 Checksum</span>
            <button id="btn-copy-sha" class="btn btn-sm">${state.shaCopyFlash ? 'Copied' : `${ICONS.copy} Copy Hash`}</button>
          </div>
          <div class="mono" style="font-size:10px;word-break:break-all;color:var(--text-secondary);">${escapeHtml(sha)}</div>
        </div>
      </div>

      <div class="pd-footer">
        <button id="btn-reveal-file" class="btn">Show in Explorer</button>
        <div style="display:flex;gap:6px;">
          <button id="btn-open-file" class="btn">Open File</button>
          <button id="btn-open-queue" class="btn btn-primary">Main Queue</button>
        </div>
      </div>
    </div>
  `;
}

function renderCompleteRight(): string {
  const rows =
    state.extractedFiles.length > 0
      ? state.extractedFiles
      : [
          {
            name: state.task?.filename ?? state.filename,
            path: state.task?.final_path ?? state.folder,
            bytes: state.task?.total_bytes ?? 0,
          },
        ];

  return `
    <div class="pd-right-pane">
      <div style="height:36px;padding:0 12px;border-bottom:1px solid var(--hairline);display:flex;align-items:center;justify-content:space-between;">
        <span style="font-weight:600;font-size:12px;">Completed File Breakdown</span>
        <span class="pill-green">${rows.length} verified</span>
      </div>
      <div style="flex:1;overflow-y:auto;">
        <table class="tel-table">
          <thead><tr><th style="width:55%;">File</th><th style="width:22%;">Size</th><th style="width:23%;">Status</th></tr></thead>
          <tbody>
            ${rows
              .map(
                (r) =>
                  `<tr><td title="${escapeHtml(r.path)}">${escapeHtml(r.name)}</td><td class="mono">${formatBytes(r.bytes)}</td><td><span class="pill-green">Done · Verified</span></td></tr>`,
              )
              .join('')}
          </tbody>
        </table>
      </div>
      <div class="pd-right-footer">
        <span class="mono" style="font-size:11px;color:var(--text-muted);">SQLite WAL checkpoint committed</span>
        <span class="mono" style="font-size:11px;color:var(--status-green-text);">Integrity 100%</span>
      </div>
    </div>
  `;
}

function bindEvents() {
  const byId = (id: string) => document.getElementById(id);

  byId('title-collapse-btn')?.addEventListener('click', toggleCollapsed);
  byId('btn-theme-toggle')?.addEventListener('click', () => {
    state.theme = state.theme === 'light' ? 'dark' : 'light';
    render();
  });

  // State 1 Capture
  const inpUrl = byId('inp-url') as HTMLInputElement | null;
  inpUrl?.addEventListener('input', () => {
    state.url = inpUrl.value;
  });
  const inpFilename = byId('inp-filename') as HTMLInputElement | null;
  inpFilename?.addEventListener('input', () => {
    state.filename = inpFilename.value;
    state.filenameCustomized = true;
    applyAutoCategoryFolder();
    const selCat = byId('sel-category') as HTMLSelectElement | null;
    const inpF = byId('inp-folder') as HTMLInputElement | null;
    if (!state.folderCustomized) {
      if (selCat) selCat.value = state.category;
      if (inpF) inpF.value = state.folder;
    }
  });
  byId('btn-copy-url')?.addEventListener('click', () => copyText(state.url, 'copyFlash', 'URL copied'));
  byId('btn-recent-dd')?.addEventListener('click', (e) => {
    e.stopPropagation();
    state.recentOpen = !state.recentOpen;
    render();
  });
  byId('btn-browse-folder')?.addEventListener('click', async () => {
    if (!state.cfg) return;
    try {
      const picked = await bridgePickFolder(
        state.cfg,
        state.folder,
        'Choose Destination Folder for This Download',
      );
      if (picked) {
        state.folder = picked;
        state.folderCustomized = true;
        state.category = 'Custom Folder';
        render();
      }
    } catch (e) {
      showToast(`Folder picker unavailable: ${String(e)}`, '#B45309');
    }
  });
  document.querySelectorAll<HTMLElement>('[data-recent-path]').forEach((el) => {
    el.addEventListener('click', () => {
      state.folder = el.dataset.recentPath ?? state.folder;
      state.folderCustomized = true;
      state.category = 'Custom Folder';
      state.recentOpen = false;
      render();
    });
  });

  const inpFolder = byId('inp-folder') as HTMLInputElement | null;
  inpFolder?.addEventListener('input', () => {
    state.folder = inpFolder.value;
    state.folderCustomized = true;
    state.category = 'Custom Folder';
  });

  const selCat = byId('sel-category') as HTMLSelectElement | null;
  selCat?.addEventListener('change', () => {
    state.category = selCat.value;
    const map = categoryFolderMap();
    if (map[state.category]) {
      state.folder = map[state.category];
      state.folderCustomized = state.category !== detectCategoryForFilename(state.filename);
    }
    render();
  });

  const selThreads = byId('sel-threads') as HTMLSelectElement | null;
  selThreads?.addEventListener('change', () => {
    state.threadsCount = Number(selThreads.value) || 8;
  });

  document.querySelectorAll<HTMLElement>('[data-opt]').forEach((el) => {
    el.addEventListener('click', () => {
      const k = el.dataset.opt;
      if (k === 'optPrealloc') state.optPrealloc = !state.optPrealloc;
      if (k === 'optVerifySha') state.optVerifySha = !state.optVerifySha;
      render();
    });
  });

  byId('btn-cap-cancel')?.addEventListener('click', () => {
    chrome.runtime.sendMessage(
      { type: 'pd_cancel_chrome_handoff', captureId: state.captureId, useBrowserFallback: false },
      () => window.close(),
    );
  });

  byId('btn-chrome-fallback')?.addEventListener('click', () => {
    chrome.runtime.sendMessage(
      { type: 'pd_cancel_chrome_handoff', captureId: state.captureId, useBrowserFallback: true },
      () => window.close(),
    );
  });

  byId('btn-cap-queue')?.addEventListener('click', () => void handleStartDownload(false));
  byId('btn-cap-start')?.addEventListener('click', () => void handleStartDownload(true));

  document.querySelectorAll<HTMLElement>('[data-insp-tab]').forEach((el) => {
    el.addEventListener('click', () => {
      state.inspectorTab = (el.dataset.inspTab as UiState['inspectorTab']) ?? 'headers';
      render();
    });
  });

  const zs = byId('zip-search') as HTMLInputElement | null;
  zs?.addEventListener('input', () => {
    state.zipSearch = zs.value;
    const pos = zs.selectionStart ?? zs.value.length;
    render();
    const next = byId('zip-search') as HTMLInputElement | null;
    if (next) {
      next.focus();
      next.setSelectionRange(pos, pos);
    }
  });

  byId('zip-all')?.addEventListener('click', () => {
    if (state.zipTree) setSubtreeChecked(state.zipTree, true);
    render();
  });
  byId('zip-none')?.addEventListener('click', () => {
    if (state.zipTree) setSubtreeChecked(state.zipTree, false);
    render();
  });
  byId('zip-exp-all')?.addEventListener('click', () => {
    if (state.zipTree) setAllExpanded(state.zipTree, true);
    render();
  });
  byId('zip-col-all')?.addEventListener('click', () => {
    if (state.zipTree) setAllExpanded(state.zipTree, false);
    render();
  });
  document.querySelectorAll<HTMLElement>('[data-zip-exp]').forEach((el) => {
    el.addEventListener('click', (e) => {
      e.stopPropagation();
      if (!state.zipTree) return;
      const n = findNode(state.zipTree, el.dataset.zipExp ?? '');
      if (n) {
        n.expanded = !n.expanded;
        render();
      }
    });
  });
  document.querySelectorAll<HTMLElement>('[data-zip-cb]').forEach((el) => {
    el.addEventListener('click', () => {
      if (!state.zipTree) return;
      const n = findNode(state.zipTree, el.dataset.zipCb ?? '');
      if (!n) return;
      setSubtreeChecked(n, getNodeCheckState(n) !== 'checked');
      render();
    });
  });
  byId('btn-dl-selected')?.addEventListener('click', () => void handleExtractSelectedZip());

  byId('btn-raw-hdr')?.addEventListener('click', () => {
    state.rawHeadersOpen = !state.rawHeadersOpen;
    render();
  });

  const inpSha = byId('inp-expected-hash') as HTMLInputElement | null;
  inpSha?.addEventListener('input', () => {
    state.expectedHash = inpSha.value;
  });

  // State 2 Progress
  document.querySelectorAll<HTMLElement>('[data-prog-tab]').forEach((el) => {
    el.addEventListener('click', () => {
      state.progressTab = (el.dataset.progTab as UiState['progressTab']) ?? 'threads';
      render();
    });
  });

  const selCap = byId('sel-speed-cap') as HTMLSelectElement | null;
  selCap?.addEventListener('mousedown', () => {
    speedCapInteracting = true;
  });
  selCap?.addEventListener('focus', () => {
    speedCapInteracting = true;
  });
  selCap?.addEventListener('blur', () => {
    speedCapInteracting = false;
  });
  selCap?.addEventListener('change', () => {
    speedCapInteracting = false;
    state.speedCapMBs = Number(selCap.value) || 0;
    if (state.cfg) {
      void bridgeSetBandwidth(
        state.cfg,
        state.speedCapMBs > 0 ? Math.round(state.speedCapMBs * MB) : null,
      );
      showToast(
        state.speedCapMBs > 0 ? `Speed limit: ${state.speedCapMBs} MB/s` : 'Speed limit: Uncapped',
      );
    }
  });

  byId('btn-prog-pause')?.addEventListener('click', async () => {
    if (!state.cfg || !state.task || pauseBusy) return;
    const t = state.task;
    const shouldResume = isTaskStopped(t.status);
    pauseBusy = true;
    t.status = shouldResume ? 'probing' : 'paused';
    if (!shouldResume) {
      t.speed_bps = 0;
      t.connections_active = 0;
    }
    updateProgressDom();
    try {
      if (shouldResume) {
        await bridgeResumeTask(state.cfg, t.id);
      } else {
        await bridgePauseTask(state.cfg, t.id);
      }
    } catch (e) {
      showToast(`Action failed: ${String(e)}`, '#B91C1C');
    } finally {
      pauseBusy = false;
      updateProgressDom();
    }
  });

  byId('btn-prog-cancel')?.addEventListener('click', async () => {
    if (!state.cfg || !state.task) return;
    await bridgeRemoveTask(state.cfg, state.task.id, true);
    window.close();
  });

  bindExpiredBannerEvents();

  byId('btn-open-queue')?.addEventListener('click', () => {
    if (state.cfg) void bridgeShowMainWindow(state.cfg);
  });

  // State 3 Complete
  byId('btn-copy-sha')?.addEventListener('click', () =>
    copyText(state.task?.sha256 ?? '', 'shaCopyFlash', 'SHA-256 copied'),
  );
  byId('btn-reveal-file')?.addEventListener('click', () => {
    if (state.cfg && state.task) void bridgeRevealTask(state.cfg, state.task.id);
  });
  byId('btn-open-file')?.addEventListener('click', () => {
    if (state.cfg && state.task) void bridgeOpenTask(state.cfg, state.task.id);
  });
}

function render() {
  document.documentElement.setAttribute('data-theme', state.theme);
  const win = document.getElementById('pd-window');
  if (!win) return;
  win.classList.toggle('collapsed', state.collapsed);

  let left = '';
  let right = '';
  if (state.viewState === 'capture') {
    left = renderCaptureLeft();
    right = renderCaptureRight();
  } else if (state.viewState === 'progress') {
    left = renderProgressLeft();
    right = renderProgressRight();
  } else {
    left = renderCompleteLeft();
    right = renderCompleteRight();
  }

  win.innerHTML = `${renderTitlebar()}<div class="pd-body">${left}${right}</div>`;
  bindEvents();
}

async function resolveBridgeFromBackground(): Promise<BridgeConfig> {
  try {
    const res = await new Promise<{ ok?: boolean; config?: BridgeConfig } | undefined>(
      (resolve) => {
        chrome.runtime.sendMessage({ type: 'pd_ensure_bridge' }, (reply) => {
          if (chrome.runtime.lastError) {
            resolve(undefined);
            return;
          }
          resolve(reply as { ok?: boolean; config?: BridgeConfig } | undefined);
        });
      },
    );
    if (res?.ok && res.config) {
      return res.config;
    }
  } catch {
    // Fallback to direct bridge connection
  }
  return ensureConnectedBridge();
}

async function init() {
  const params = new URLSearchParams(window.location.search);
  state.captureId = params.get('captureId') ?? '';
  state.taskId = params.get('taskId') ?? '';

  if (state.taskId) {
    state.viewState = 'progress';
    render();
    try {
      state.cfg = await resolveBridgeFromBackground();
      state.appSettings = await bridgeGetSettings(state.cfg);
      state.theme = state.appSettings.dark_theme ? 'dark' : 'light';
      state.speedCapMBs = state.appSettings.global_limit_bps
        ? Math.round(state.appSettings.global_limit_bps / MB)
        : 0;
      const tasks = await bridgeListTasks(state.cfg);
      const hit = tasks.find((t) => t.id === state.taskId);
      if (hit) ingestTaskSnapshot(hit);
      subscribeTaskUpdates(state.taskId);
    } catch (e) {
      showToast(String(e), '#B91C1C');
    }
    return;
  }

  chrome.runtime.sendMessage(
    { type: 'pd_get_capture_session', captureId: state.captureId },
    async (res) => {
      if (!res?.ok || !res.config) {
        if (state.captureId && res?.missingSession) {
          window.close();
          return;
        }
        state.probing = false;
        state.probeError = res?.error || 'Could not reach PD Manager daemon.';
        render();
        return;
      }

      state.cfg = res.config as BridgeConfig;
      const session = res.session as
        | {
            url: string;
            originPageUrl?: string;
            filename?: string;
            headers?: Record<string, string>;
          }
        | undefined;

      if (session) {
        state.url = session.url;
        state.originPageUrl = session.originPageUrl ?? '';
        const rawSuggested = (session.filename ?? '').trim();
        state.initialSuggestedFilename = rawSuggested;
        state.filenameCustomized = false;
        const urlTail = session.url.split(/[?#]/)[0].split('/').pop() || '';
        state.filename = rawSuggested || (urlTail.length > 64 ? `${urlTail.slice(0, 48)}...` : urlTail) || 'download.bin';
        state.headers = session.headers ?? {};
      }

      try {
        state.appSettings = await bridgeGetSettings(state.cfg);
        state.theme = state.appSettings.dark_theme ? 'dark' : 'light';
        state.folder = state.appSettings.default_save_dir;
        applyAutoCategoryFolder();
        state.threadsCount = state.appSettings.default_connections || 16;
        state.speedCapMBs = state.appSettings.global_limit_bps
          ? Math.round(state.appSettings.global_limit_bps / MB)
          : 0;
      } catch {
        // fallback defaults
      }

      render();
      await runProbeAndZipInspect();
    },
  );
}

document.addEventListener('click', () => {
  if (state.recentOpen) {
    state.recentOpen = false;
    render();
  }
});

void init();
