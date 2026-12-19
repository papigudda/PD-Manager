import { DEFAULT_PREFS, type ExtensionPrefs } from './headerCache';

export interface BridgeConfig {
  port: number;
  token: string;
}

export interface SegmentSnapshot {
  id: number;
  start_byte: number;
  end_byte: number;
  downloaded_bytes: number;
  speed_bps: number;
  state: 'active' | 'stealing' | 'done' | 'paused' | 'error';
}

export type DownloadStatus =
  | 'probing'
  | 'downloading'
  | 'paused'
  | 'queued'
  | 'expired'
  | 'blocked_html'
  | 'error'
  | 'completed';

export interface DownloadSnapshot {
  id: string;
  filename: string;
  url: string;
  origin_page_url?: string | null;
  final_path: string;
  staging_path: string;
  status: DownloadStatus;
  total_bytes: number;
  downloaded_bytes: number;
  speed_bps: number;
  eta_secs?: number | null;
  elapsed_secs: number;
  scheduled_start_epoch?: number | null;
  connections_active: number;
  connections_max: number;
  aimd_mode: boolean;
  range_supported: boolean;
  etag?: string | null;
  sha256?: string | null;
  error_message?: string | null;
  segments: SegmentSnapshot[];
}

export interface ProbeResponse {
  final_url: string;
  filename: string;
  total_bytes?: number | null;
  accept_ranges: boolean;
  etag?: string | null;
  last_modified?: string | null;
  content_type?: string | null;
  content_disposition?: string | null;
  status_code: number;
  raw_headers: Array<[string, string]>;
}

export interface RemoteZipEntry {
  name: string;
  compressed_size: number;
  uncompressed_size: number;
  compression_method: number;
  crc32: number;
  local_header_offset: number;
}

export interface ExtensionBridgeSettings {
  default_save_dir: string;
  auto_categorize: boolean;
  categories: {
    compressed: string;
    programs: string;
    video: string;
    audio: string;
    pictures: string;
    documents: string;
  };
  recent_folders: string[];
  dark_theme: boolean;
  default_connections: number;
  captured_extensions: string;
  min_capture_size_mb: number;
  ignored_domains: string;
  bridge_port: number;
  global_limit_bps?: number | null;
}

const NATIVE_HOST_NAME = 'com.pdmanager.host';

export async function loadPrefs(): Promise<ExtensionPrefs> {
  const stored = await chrome.storage.local.get('pdPrefs');
  return { ...DEFAULT_PREFS, ...(stored.pdPrefs as Partial<ExtensionPrefs> | undefined) };
}

export async function savePrefs(next: ExtensionPrefs): Promise<void> {
  await chrome.storage.local.set({ pdPrefs: next });
}

function sendNativeMessage(cmd: Record<string, unknown>): Promise<Record<string, unknown>> {
  return new Promise((resolve, reject) => {
    chrome.runtime.sendNativeMessage(NATIVE_HOST_NAME, cmd, (resp) => {
      const err = chrome.runtime.lastError;
      if (err) {
        reject(new Error(err.message));
        return;
      }
      resolve((resp ?? { type: 'ok' }) as Record<string, unknown>);
    });
  });
}

async function isBridgeAuthValid(port: number, token: string): Promise<boolean> {
  if (!token) return false;
  try {
    const r = await fetch(`http://127.0.0.1:${port}/api/tasks`, {
      headers: { Authorization: `Bearer ${token}` },
    });
    return r.ok;
  } catch {
    return false;
  }
}

let inflightBridgeConnect: Promise<BridgeConfig> | null = null;

async function connectBridgeInternal(prefs?: ExtensionPrefs): Promise<BridgeConfig> {
  const p = prefs ?? (await loadPrefs());
  if (p.bridgeToken && (await isBridgeAuthValid(p.bridgePort, p.bridgeToken))) {
    return { port: p.bridgePort, token: p.bridgeToken };
  }

  const nativeReply = await sendNativeMessage({ type: 'get_bridge_config' });
  if (nativeReply.type !== 'bridge_config' || typeof nativeReply.token !== 'string') {
    throw new Error('Could not obtain PD Manager bridge config from Native Host.');
  }

  const cfg: BridgeConfig = {
    port: typeof nativeReply.port === 'number' ? nativeReply.port : p.bridgePort,
    token: nativeReply.token,
  };
  await savePrefs({ ...p, bridgePort: cfg.port, bridgeToken: cfg.token });

  if (await isBridgeAuthValid(cfg.port, cfg.token)) {
    return cfg;
  }
  throw new Error('PD Manager bridge did not come online on 127.0.0.1:' + cfg.port);
}

/**
 * Ensures PD Manager desktop daemon is running and extension holds a valid localhost Bearer token.
 * Uses Chrome Native Messaging (`com.pdmanager.host`) to auto-start `pd-manager.exe --background`
 * and pair `{ port, token }` automatically with zero manual configuration.
 * Deduplicates concurrent calls so only one native host handshake runs at a time.
 */
export function ensureConnectedBridge(prefs?: ExtensionPrefs): Promise<BridgeConfig> {
  if (inflightBridgeConnect) {
    return inflightBridgeConnect;
  }
  inflightBridgeConnect = connectBridgeInternal(prefs).finally(() => {
    inflightBridgeConnect = null;
  });
  return inflightBridgeConnect;
}

async function apiFetch<T>(
  cfg: BridgeConfig,
  path: string,
  init: RequestInit = {},
): Promise<T> {
  const res = await fetch(`http://127.0.0.1:${cfg.port}${path}`, {
    ...init,
    headers: {
      'Content-Type': 'application/json',
      Authorization: `Bearer ${cfg.token}`,
      ...(init.headers as Record<string, string> | undefined),
    },
  });
  if (!res.ok) {
    let msg = `Bridge HTTP ${res.status}`;
    try {
      const errBody = (await res.json()) as { message?: string };
      if (errBody.message) msg = errBody.message;
    } catch {
      // ignore non-json
    }
    throw new Error(msg);
  }
  return (await res.json()) as T;
}

export async function bridgeListTasks(cfg: BridgeConfig): Promise<DownloadSnapshot[]> {
  const data = await apiFetch<{ tasks: DownloadSnapshot[] }>(cfg, '/api/tasks');
  return data.tasks ?? [];
}

export async function bridgeGetSettings(cfg: BridgeConfig): Promise<ExtensionBridgeSettings> {
  return apiFetch<ExtensionBridgeSettings>(cfg, '/api/settings');
}

export async function bridgeProbe(
  cfg: BridgeConfig,
  payload: {
    url: string;
    filename?: string;
    headers?: Record<string, string>;
    tls_profile?: string;
  },
): Promise<ProbeResponse> {
  return apiFetch<ProbeResponse>(cfg, '/api/probe', {
    method: 'POST',
    body: JSON.stringify(payload),
  });
}

export async function bridgeInspectZip(
  cfg: BridgeConfig,
  payload: {
    url: string;
    headers?: Record<string, string>;
    tls_profile?: string;
  },
): Promise<{ elapsed_ms: number; entries: RemoteZipEntry[] }> {
  return apiFetch<{ elapsed_ms: number; entries: RemoteZipEntry[] }>(cfg, '/api/inspect-zip', {
    method: 'POST',
    body: JSON.stringify(payload),
  });
}

export async function bridgeExtractZipEntries(
  cfg: BridgeConfig,
  payload: {
    url: string;
    save_dir?: string;
    entries: string[];
    headers?: Record<string, string>;
    tls_profile?: string;
  },
): Promise<{ extracted: Array<{ name: string; path: string; bytes: number }> }> {
  return apiFetch(cfg, '/api/extract-zip-entries', {
    method: 'POST',
    body: JSON.stringify(payload),
  });
}

export async function bridgeEnqueueDownload(
  cfg: BridgeConfig,
  payload: {
    url: string;
    origin_page_url?: string;
    filename?: string;
    save_dir?: string;
    custom_folder?: boolean;
    connections?: number;
    headers?: Record<string, string>;
    start_immediately?: boolean;
    expected_sha256?: string;
    tls_profile?: string;
  },
): Promise<DownloadSnapshot> {
  const res = await apiFetch<{ task: DownloadSnapshot }>(cfg, '/api/downloads', {
    method: 'POST',
    body: JSON.stringify(payload),
  });
  return res.task;
}

export async function bridgePauseTask(cfg: BridgeConfig, id: string): Promise<void> {
  await apiFetch(cfg, `/api/tasks/${encodeURIComponent(id)}/pause`, { method: 'POST' });
}

export async function bridgeResumeTask(cfg: BridgeConfig, id: string): Promise<void> {
  await apiFetch(cfg, `/api/tasks/${encodeURIComponent(id)}/resume`, { method: 'POST' });
}

export async function bridgeRefreshLink(
  cfg: BridgeConfig,
  id: string,
  new_url: string,
  headers?: Record<string, string>,
): Promise<void> {
  await apiFetch(cfg, `/api/tasks/${encodeURIComponent(id)}/refresh`, {
    method: 'POST',
    body: JSON.stringify({ new_url, headers }),
  });
}

export async function bridgeRemoveTask(
  cfg: BridgeConfig,
  id: string,
  deleteFile: boolean,
): Promise<void> {
  await apiFetch(
    cfg,
    `/api/tasks/${encodeURIComponent(id)}?delete_file=${deleteFile ? 'true' : 'false'}`,
    { method: 'DELETE' },
  );
}

export async function bridgeSetBandwidth(cfg: BridgeConfig, limitBps: number | null): Promise<void> {
  await apiFetch(cfg, '/api/bandwidth', {
    method: 'POST',
    body: JSON.stringify({ limit_bps: limitBps }),
  });
}

export async function bridgeRevealTask(cfg: BridgeConfig, id: string): Promise<void> {
  await apiFetch(cfg, `/api/tasks/${encodeURIComponent(id)}/reveal`, { method: 'POST' });
}

export async function bridgeOpenTask(cfg: BridgeConfig, id: string): Promise<void> {
  await apiFetch(cfg, `/api/tasks/${encodeURIComponent(id)}/open`, { method: 'POST' });
}

export async function bridgeShowMainWindow(cfg: BridgeConfig): Promise<void> {
  await apiFetch(cfg, '/api/ui/show-main', { method: 'POST' });
}

export async function bridgePickFolder(
  cfg: BridgeConfig,
  initialDir?: string,
  title?: string,
): Promise<string | null> {
  const res = await apiFetch<{ path?: string | null }>(cfg, '/api/ui/pick-folder', {
    method: 'POST',
    body: JSON.stringify({ initial_dir: initialDir, title }),
  });
  return res.path ?? null;
}
