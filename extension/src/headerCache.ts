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
];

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

  const lowerTarget = (filename || url.split('?')[0]).toLowerCase();
  const matchesKnownDownloadExt = BINARY_EXTS.some((ext) => lowerTarget.endsWith(ext));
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
    // Capture known download extensions even under 2 MB (e.g. tools, archives, test files)
    // unless Chrome explicitly reports a tiny < 512 B stub or user configured higher minimum.
    if (fileSizeBytes >= 0 && fileSizeBytes < 512) {
      return false;
    }
    return true;
  }

  if (fileSizeBytes >= 0 && fileSizeBytes < prefs.minInterceptBytes) {
    return false;
  }

  return fileSizeBytes >= prefs.minInterceptBytes;
}
