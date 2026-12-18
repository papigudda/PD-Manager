import { describe, expect, it } from 'vitest';
import {
  addDownloadItem,
  createInitialDownloads,
  createInitialPrefs,
  createInitialZipTree,
  filterAndSortDownloads,
  formatETA,
  formatSize,
  getCounts,
  getTotalSpeed,
  getZipStats,
  pauseAllDownloads,
  refreshExpiredDownload,
  removeDownloadItem,
  resumeAllDownloads,
  retryBlockedDownload,
  tickSimulation,
  toggleDownloadPause,
  toggleZipNodeCheck,
  verifyDownloadHash,
} from '../downloadEngine';

describe('formatters', () => {
  it('formats MB, GB, KB and ETA cleanly', () => {
    expect(formatSize(0.5)).toBe('512 KB');
    expect(formatSize(42.3)).toBe('42.3 MB');
    expect(formatSize(2048)).toBe('2.00 GB');

    const active = createInitialDownloads().find((d) => d.status === 'active')!;
    expect(formatETA(active)).not.toBe('—');
    const done = createInitialDownloads().find((d) => d.status === 'completed')!;
    expect(formatETA(done)).toBe('Done');
  });
});

describe('downloadEngine operations', () => {
  it('computes accurate counts across statuses, protocols, categories, and queues', () => {
    const list = createInitialDownloads();
    const counts = getCounts(list);

    expect(counts.all).toBe(list.length);
    expect(counts.active).toBeGreaterThanOrEqual(2);
    expect(counts.completed).toBeGreaterThanOrEqual(3);
    expect(counts.expired).toBe(2);
    expect(counts.zip).toBe(1);
    expect(counts.bt).toBe(1);
  });

  it('filters by status, protocol, category, queue, search and sorts columns', () => {
    const list = createInitialDownloads();
    expect(filterAndSortDownloads(list, 'proto:zip', '', 'order', 'asc')).toHaveLength(1);
    expect(filterAndSortDownloads(list, 'queue:Night Queue', '', 'order', 'asc')).toHaveLength(2);
    expect(filterAndSortDownloads(list, 'all', 'ubuntu', 'order', 'asc')).toHaveLength(1);

    const bySizeDesc = filterAndSortDownloads(list, 'all', '', 'size', 'desc');
    expect(bySizeDesc[0].sizeMB).toBeGreaterThanOrEqual(bySizeDesc[1].sizeMB);
  });

  it('toggles pause/resume and refreshes expired links without losing downloaded MB', () => {
    const list = createInitialDownloads();
    const active = list.find((d) => d.status === 'active')!;
    const pausedList = toggleDownloadPause(list, active.id);
    const paused = pausedList.find((d) => d.id === active.id)!;
    expect(paused.status).toBe('paused');
    expect(paused.speed).toBe(0);

    const resumedList = toggleDownloadPause(pausedList, active.id);
    expect(resumedList.find((d) => d.id === active.id)?.status).toBe('active');

    const expired = list.find((d) => d.status === 'expired')!;
    const refreshedList = refreshExpiredDownload(list, expired.id);
    const refreshed = refreshedList.find((d) => d.id === expired.id)!;
    expect(refreshed.status).toBe('active');
    expect(refreshed.downloadedMB).toBe(expired.downloadedMB);
    expect(refreshed.url).toContain('refreshed=1');
  });

  it('retries HTML-blocked task, pauses/resumes all, verifies SHA-256, adds and removes items', () => {
    const list = createInitialDownloads();
    const blocked = list.find((d) => d.status === 'blocked_html')!;
    const retried = retryBlockedDownload(list, blocked.id);
    expect(retried.find((d) => d.id === blocked.id)?.status).toBe('active');

    const pausedAll = pauseAllDownloads(list);
    expect(getTotalSpeed(pausedAll)).toBe(0);

    const resumedAll = resumeAllDownloads(pausedAll);
    expect(getTotalSpeed(resumedAll)).toBeGreaterThan(0);

    const unverified = list.find((d) => d.status === 'completed' && !d.verified)!;
    const verifiedList = verifyDownloadHash(list, unverified.id);
    expect(verifiedList.find((d) => d.id === unverified.id)?.verified).toBe(true);

    const added = addDownloadItem(list, {
      name: 'llvm-20.1.0-src.tar.xz',
      url: 'https://releases.llvm.org/20.1.0/llvm-20.1.0-src.tar.xz',
      savePath: 'C:\\Users\\User\\Downloads',
    });
    expect(added[0].name).toBe('llvm-20.1.0-src.tar.xz');
    expect(added[0].stagingFile).toBe('llvm-20.1.0-src.tar.xz.pdpart');

    const removed = removeDownloadItem(added, added[0].id);
    expect(removed).toHaveLength(list.length);
  });

  it('advances simulation respecting bandwidth cap and computes Remote ZIP stats', () => {
    const list = createInitialDownloads();
    const prefs = createInitialPrefs();
    const ticked = tickSimulation(list, [100, 110], prefs, 20);
    expect(getTotalSpeed(ticked.downloads)).toBeLessThanOrEqual(41);

    const tree = createInitialZipTree();
    const initialStats = getZipStats(tree);
    expect(initialStats.count).toBeGreaterThan(0);

    const toggled = toggleZipNodeCheck(tree, 'zf-4');
    const updatedStats = getZipStats(toggled);
    expect(updatedStats.count).toBe(initialStats.count + 1);
  });
});
