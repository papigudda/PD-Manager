import { describe, expect, it, vi } from 'vitest';
import { ensureConnectedBridge } from '../bridgeClient';
import {
  DEFAULT_PREFS,
  MAX_NEW_DOWNLOAD_AGE_MS,
  RequestHeaderCache,
  isFreshCreatedDownload,
  isHoldKeyPressed,
  parseExtensionTokens,
  shouldInterceptDownload,
} from '../headerCache';

describe('RequestHeaderCache', () => {
  it('stores allowed auth headers and expires after TTL', () => {
    const cache = new RequestHeaderCache(60_000);
    cache.record(
      'https://cdn.example.org/file.iso',
      [
        { name: 'Cookie', value: 'session=secret123' },
        { name: 'Referer', value: 'https://example.org/download' },
        { name: 'X-Ignored', value: 'nope' },
      ],
      1000,
    );

    const hit = cache.get('https://cdn.example.org/file.iso', 5000);
    expect(hit).toEqual({
      Cookie: 'session=secret123',
      Referer: 'https://example.org/download',
    });

    expect(cache.get('https://cdn.example.org/file.iso', 70_000)).toEqual({});
  });
});

describe('shouldInterceptDownload', () => {
  it('respects hold-key bypass, domain bypass, blob exclusion, and size/extension checks', () => {
    expect(
      shouldInterceptDownload(
        'https://releases.ubuntu.com/26.04/ubuntu.iso',
        'ubuntu.iso',
        5_000_000_000,
        DEFAULT_PREFS,
        false,
      ),
    ).toBe(true);

    // Hold Alt bypasses capture
    expect(
      shouldInterceptDownload(
        'https://releases.ubuntu.com/26.04/ubuntu.iso',
        'ubuntu.iso',
        5_000_000_000,
        DEFAULT_PREFS,
        true,
      ),
    ).toBe(false);

    // Domain bypass
    expect(
      shouldInterceptDownload(
        'https://mail.google.com/attachment/file.zip',
        'file.zip',
        10_000_000,
        DEFAULT_PREFS,
        false,
      ),
    ).toBe(false);

    // Ignores blob URLs and tiny UI icon images, while capturing real picture downloads
    expect(
      shouldInterceptDownload('blob:https://app.example/123', 'a.bin', 5_000_000, DEFAULT_PREFS, false),
    ).toBe(false);
    expect(
      shouldInterceptDownload('https://cdn.example.org/icon.png', 'icon.png', 1024, DEFAULT_PREFS, false),
    ).toBe(false);
    expect(
      shouldInterceptDownload('https://cdn.example.org/wallpaper.jpg', 'wallpaper.jpg', 250_000, DEFAULT_PREFS, false),
    ).toBe(true);

    // Unknown size (-1) and sub-2MB binary/archive files trigger on known binary extension
    expect(
      shouldInterceptDownload('https://cdn.example.org/app.exe?dl=1', 'app.exe', -1, DEFAULT_PREFS, false),
    ).toBe(true);
    expect(
      shouldInterceptDownload('https://cdn.example.org/tool.zip', 'tool.zip', 500_000, DEFAULT_PREFS, false),
    ).toBe(true);

    // Captures .torrent files by extension, URL, small size, MIME type, or desktop extraExtensions
    expect(
      shouldInterceptDownload(
        'https://releases.ubuntu.com/24.04/ubuntu.iso.torrent',
        'ubuntu.iso.torrent',
        45_000,
        DEFAULT_PREFS,
        false,
      ),
    ).toBe(true);
    expect(
      shouldInterceptDownload(
        'https://tracker.example.org/download.php?id=99',
        '',
        320,
        DEFAULT_PREFS,
        false,
        'application/x-bittorrent; charset=binary',
      ),
    ).toBe(true);
    expect(
      shouldInterceptDownload(
        'https://releases.example.org/ubuntu.iso.torrent?token=1',
        'ubuntu.iso',
        24_000,
        DEFAULT_PREFS,
        false,
      ),
    ).toBe(true);
    expect(
      shouldInterceptDownload(
        'https://cdn.example.org/bundle.vsix',
        'bundle.vsix',
        120_000,
        { ...DEFAULT_PREFS, extraExtensions: parseExtensionTokens('ZIP TORRENT VSIX') },
        false,
      ),
    ).toBe(true);
  });

  it('evaluates hold-key bypass modifier combinations', () => {
    expect(isHoldKeyPressed('Alt', { alt: false, ctrl: true, shift: false })).toBe(false);
    expect(isHoldKeyPressed('Alt', { alt: true, ctrl: false, shift: false })).toBe(true);
    expect(isHoldKeyPressed('Ctrl', { alt: false, ctrl: true, shift: false })).toBe(true);
    expect(isHoldKeyPressed('Shift', { alt: false, ctrl: false, shift: true })).toBe(true);
    expect(isHoldKeyPressed('Shift', { alt: true, ctrl: true, shift: false })).toBe(false);
    expect(isHoldKeyPressed('Alt', true)).toBe(true);
    expect(isHoldKeyPressed('Alt', false)).toBe(false);
  });

  it('rejects historical/completed/paused startup download replays and accepts fresh downloads', () => {
    const now = Date.UTC(2026, 11, 19, 12, 0, 0);
    const freshStart = new Date(now - 500).toISOString();
    const staleStart = new Date(now - MAX_NEW_DOWNLOAD_AGE_MS - 1000).toISOString();

    expect(
      isFreshCreatedDownload(
        { id: 1, state: 'in_progress', paused: false, startTime: freshStart },
        now,
        'ext-self',
      ),
    ).toBe(true);

    // Completed or interrupted items replayed from Chrome history on startup
    expect(
      isFreshCreatedDownload(
        { id: 2, state: 'complete', paused: false, startTime: freshStart },
        now,
      ),
    ).toBe(false);
    expect(
      isFreshCreatedDownload(
        { id: 3, state: 'interrupted', paused: false, startTime: freshStart },
        now,
      ),
    ).toBe(false);
    expect(
      isFreshCreatedDownload(
        { id: 4, state: 'in_progress', paused: false, startTime: freshStart, endTime: freshStart },
        now,
      ),
    ).toBe(false);

    // Restored paused downloads and stale historical startTimes
    expect(
      isFreshCreatedDownload(
        { id: 5, state: 'in_progress', paused: true, startTime: freshStart },
        now,
      ),
    ).toBe(false);
    expect(
      isFreshCreatedDownload(
        { id: 6, state: 'in_progress', paused: false, startTime: staleStart },
        now,
      ),
    ).toBe(false);

    // Extension-self-initiated download ignored
    expect(
      isFreshCreatedDownload(
        { id: 7, state: 'in_progress', paused: false, startTime: freshStart, byExtensionId: 'ext-self' },
        now,
        'ext-self',
      ),
    ).toBe(false);

    // Missing startTime or missing state must fail closed
    expect(isFreshCreatedDownload({ id: 8, state: 'in_progress', paused: false }, now)).toBe(false);
    expect(
      isFreshCreatedDownload({ id: 9, paused: false, startTime: freshStart }, now),
    ).toBe(false);

    // Download created prior to browser startup timestamp is rejected
    const startupAtMs = now + 5000;
    expect(
      isFreshCreatedDownload(
        { id: 10, state: 'in_progress', paused: false, startTime: freshStart },
        startupAtMs + 500,
        'ext-self',
        startupAtMs,
      ),
    ).toBe(false);
    expect(
      isFreshCreatedDownload(
        {
          id: 11,
          state: 'in_progress',
          paused: false,
          startTime: new Date(startupAtMs + 100).toISOString(),
        },
        startupAtMs + 500,
        'ext-self',
        startupAtMs,
      ),
    ).toBe(true);
  });
});

describe('ensureConnectedBridge', () => {
  it('deduplicates concurrent native-host handshakes into a single request', async () => {
    const sendNativeMessage = vi.fn((_host, _msg, cb: (resp: unknown) => void) => {
      setTimeout(() => {
        cb({ type: 'bridge_config', port: 17420, token: 'tok_dedup' });
      }, 15);
    });
    const fetchMock = vi.fn(async () => ({ ok: true }));

    vi.stubGlobal('chrome', {
      storage: {
        local: {
          get: vi.fn(async () => ({ pdPrefs: { ...DEFAULT_PREFS, bridgeToken: '' } })),
          set: vi.fn(async () => undefined),
        },
      },
      runtime: {
        lastError: undefined,
        sendNativeMessage,
      },
    });
    vi.stubGlobal('fetch', fetchMock);

    try {
      const results = await Promise.all([
        ensureConnectedBridge(),
        ensureConnectedBridge(),
        ensureConnectedBridge(),
        ensureConnectedBridge(),
        ensureConnectedBridge(),
      ]);
      expect(sendNativeMessage).toHaveBeenCalledTimes(1);
      expect(results).toHaveLength(5);
      for (const r of results) {
        expect(r).toEqual({ port: 17420, token: 'tok_dedup' });
      }
    } finally {
      vi.unstubAllGlobals();
    }
  });
});
