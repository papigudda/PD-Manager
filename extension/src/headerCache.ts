export interface CachedHeaders {
  headers: Record<string, string>;
  capturedAtMs: number;
}

export interface ExtensionPrefs {
  enabled: boolean;
  holdKeyBypass: 'Alt' | 'Ctrl' | 'Shift';
  minInterceptBytes: number;
  bypassDomains: string[];
  bridgePort: number;
  bridgeToken: string;
  extraExtensions?: string[];
}

export interface ModifierState {
  alt: boolean;
  ctrl: boolean;
  shift: boolean;
}

export const DEFAULT_PREFS: ExtensionPrefs = {
  enabled: true,
  holdKeyBypass: 'Alt',
  minInterceptBytes: 2 * 1024 * 1024,
  bypassDomains: ['mail.google.com'],
  bridgePort: 17420,
  bridgeToken: '',
};

const BINARY_EXTS = [
  '.iso',
  '.img',
  '.zip',
  '.rar',
  '.7z',
  '.tar',
  '.gz',
  '.xz',
  '.zst',
  '.bz2',
  '.exe',
  '.msi',
  '.msix',
  '.dmg',
  '.pkg',
  '.apk',
  '.mp4',
  '.mkv',
  '.webm',
  '.mov',
  '.avi',
  '.mp3',
  '.flac',
  '.pdf',
  '.whl',
  '.deb',
  '.rpm',
  '.bin',
  '.torrent',
];

const TORRENT_MIME_TYPES = new Set([
  'application/x-bittorrent',
  'application/bittorrent',
]);

export function parseExtensionTokens(raw: string): string[] {
  const tokens = raw
    .split(/[\s,;]+/)
    .map((s) => s.trim().toLowerCase().replace(/^\*+/, ''))
    .filter(Boolean)
    .map((s) => (s.startsWith('.') ? s : `.${s}`));
  return Array.from(new Set(tokens));
}

const IMAGE_EXTS = [
  '.jpg',
  '.jpeg',
  '.png',
  '.webp',
  '.gif',
  '.bmp',
  '.svg',
  '.ico',
  '.avif',
  '.heic',
  '.tif',
  '.tiff',
];

const FORWARDED_HEADER_NAMES = new Set([
  'cookie',
  'referer',
  'origin',
  'user-agent',
  'authorization',
]);

export class RequestHeaderCache {
  private readonly store = new Map<string, CachedHeaders>();
  private readonly ttlMs: number;
  private readonly maxEntries: number;

  constructor(ttlMs = 60_000, maxEntries = 250) {
    this.ttlMs = ttlMs;
    this.maxEntries = maxEntries;
  }

  record(
    url: string,
    rawHeaders: Array<{ name: string; value?: string }>,
    nowMs = Date.now(),
  ): void {
    const filtered: Record<string, string> = {};
    for (const h of rawHeaders) {
      if (!h.value) continue;
      const lower = h.name.toLowerCase();
      if (FORWARDED_HEADER_NAMES.has(lower)) {
        filtered[h.name] = h.value;
      }
    }
    if (Object.keys(filtered).length === 0) return;

    if (this.store.size >= this.maxEntries) {
      const oldestKey = this.store.keys().next().value;
      if (oldestKey) this.store.delete(oldestKey);
    }
    this.store.set(url, { headers: filtered, capturedAtMs: nowMs });
  }

  get(url: string, nowMs = Date.now()): Record<string, string> {
    const hit = this.store.get(url);
    if (!hit) return {};
    if (nowMs - hit.capturedAtMs > this.ttlMs) {
      this.store.delete(url);
      return {};
    }
    return { ...hit.headers };
  }
}

export const MAX_NEW_DOWNLOAD_AGE_MS = 30_000;
export const STARTUP_CLOCK_SKEW_MS = 2_000;

export interface CreatedDownloadCandidate {
  id?: number;
  state?: string;
  paused?: boolean;
  startTime?: string;
  endTime?: string;
  byExtensionId?: string;
}

/**
 * Filters out historical/completed/interrupted DownloadItems that Chrome replays
 * via `downloads.onCreated` when restoring download history on browser startup.
 */
export function isFreshCreatedDownload(
  item: CreatedDownloadCandidate,
  nowMs = Date.now(),
  selfExtensionId?: string,
  startupAtMs?: number,
): boolean {
  if (item.state !== 'in_progress') {
    return false;
  }
  if (item.endTime) {
    return false;
  }
  if (item.paused) {
    return false;
  }
  if (selfExtensionId && item.byExtensionId === selfExtensionId) {
    return false;
  }
  if (!item.startTime) {
    return false;
  }
  const startedMs = Date.parse(item.startTime);
  if (!Number.isFinite(startedMs)) {
    return false;
  }
  if (nowMs - startedMs > MAX_NEW_DOWNLOAD_AGE_MS) {
    return false;
  }
  if (
    typeof startupAtMs === 'number' &&
    Number.isFinite(startupAtMs) &&
    startedMs < startupAtMs - STARTUP_CLOCK_SKEW_MS
  ) {
    return false;
  }
  return true;
}

export function isHoldKeyPressed(
  holdKeyBypass: ExtensionPrefs['holdKeyBypass'],
  mods: boolean | ModifierState,
): boolean {
  if (typeof mods === 'boolean') return mods;
  if (holdKeyBypass === 'Alt') return mods.alt;
  if (holdKeyBypass === 'Ctrl') return mods.ctrl;
  return mods.shift;
}

export function shouldInterceptDownload(
  url: string,
  filename: string,
  fileSizeBytes: number,
  prefs: ExtensionPrefs,
  holdKeyActive: boolean,
  mimeType = '',
): boolean {
  if (!prefs.enabled || holdKeyActive) return false;
  if (!/^https?:\/\//i.test(url)) return false;

  let host = '';
  try {
    host = new URL(url).hostname.toLowerCase();
  } catch {
    return false;
  }

  if (
    prefs.bypassDomains.some((d) => {
      const clean = d.trim().toLowerCase();
      return clean.length > 0 && (host === clean || host.endsWith(`.${clean}`));
    })
  ) {
    return false;
  }

  const fileLower = filename.trim().toLowerCase();
  const urlPath = url.split(/[?#]/)[0].toLowerCase();
  const lowerTarget = fileLower || urlPath;
  const lowerMime = mimeType.split(';')[0].trim().toLowerCase();
  const isTorrentMime = TORRENT_MIME_TYPES.has(lowerMime);
  const knownExts =
    prefs.extraExtensions && prefs.extraExtensions.length > 0
      ? [...BINARY_EXTS, ...prefs.extraExtensions]
      : BINARY_EXTS;

  const matchesExt = (ext: string) =>
    lowerTarget.endsWith(ext) || urlPath.endsWith(ext);

  const matchesKnownDownloadExt = isTorrentMime || knownExts.some(matchesExt);
  const matchesImageExt = IMAGE_EXTS.some((ext) => lowerTarget.endsWith(ext));

  if (matchesImageExt) {
    // Capture saved/downloaded images (pictures/wallpapers >= 8 KB or unknown size),
    // skipping tiny UI icons like 1 KB favicon/thumbnails.
    if (fileSizeBytes >= 0 && fileSizeBytes < 8192) {
      return false;
    }
    return true;
  }

  if (matchesKnownDownloadExt) {
    const isTorrent =
      isTorrentMime || fileLower.endsWith('.torrent') || urlPath.endsWith('.torrent');
    // Capture known download extensions even under 2 MB (e.g. .torrent, tools, archives)
    // unless Chrome explicitly reports a tiny stub (allow valid small .torrent files >= 1 B).
    const minBytes = isTorrent ? 1 : 512;
    if (fileSizeBytes >= 0 && fileSizeBytes < minBytes) {
      return false;
    }
    return true;
  }

  if (fileSizeBytes >= 0 && fileSizeBytes < prefs.minInterceptBytes) {
    return false;
  }

  return fileSizeBytes >= prefs.minInterceptBytes;
}
