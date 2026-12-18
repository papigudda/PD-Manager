import { describe, expect, it } from 'vitest';
import {
  DEFAULT_PREFS,
  RequestHeaderCache,
  isHoldKeyPressed,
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
});
