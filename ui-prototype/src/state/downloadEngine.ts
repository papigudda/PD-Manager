import type {
  DownloadItem,
  NewDownloadPayload,
  PreferencesState,
  SchedulerState,
  SegmentThread,
  SortDir,
  SortKey,
  ZipNode,
} from '../types/download';

export const RECENT_FOLDERS = [
  'C:\\Users\\User\\Downloads',
  'D:\\ISO Library',
  'D:\\Software & Installers',
  'E:\\Datasets',
];

export function makeSegments(
  count: number,
  totalGB: number,
  baseProgress: number,
  isActive: boolean,
): SegmentThread[] {
  const safeCount = Math.max(1, count);
  const slice = totalGB / safeCount;
  return Array.from({ length: safeCount }, (_, i) => {
    const start = (i * slice).toFixed(2);
    const end = ((i + 1) * slice).toFixed(2);
    let pct = Math.min(100, Math.max(0, baseProgress + (safeCount / 2 - i) * 7));
    if (baseProgress >= 100) pct = 100;
    if (baseProgress === 0) pct = 0;

    let state: SegmentThread['state'] = 'Paused';
    if (pct >= 100) state = 'Done';
    else if (isActive) state = i === safeCount - 1 && pct < 50 ? 'Stealing' : 'Active';

    const speed = isActive && pct < 100 ? Number((11 + ((i * 2.3) % 7)).toFixed(1)) : 0;
    return {
      id: i + 1,
      range: `[${start}–${end} GB]`,
      pct,
      speed,
      state,
    };
  });
}

export function createInitialPrefs(): PreferencesState {
  return {
    theme: 'light',
    density: 'compact',
    startupMode: 'desktop',
    minimizeToPill: true,
    startOnLogin: false,
    workStealing: 'ewma',
    aimdAutoScale: true,
    minThreads: 4,
    maxThreads: 16,
    minSplitMB: 4,
    multiMirror: true,
    htmlBlockGuard: true,
    http3Quic: true,
    tlsProfile: 'Auto-Match Browser',
    perDownloadCap: 0,
    proxyMode: 'System',
    retryAttempts: 8,
    directOffsetPrealloc: true,
    ringBufferMB: 64,
    asyncBackend: 'Windows IOCP (Sparse)',
    autoSha256: true,
    wsFallback: true,
    holdKeyBypass: 'Alt',
    minInterceptMB: 2,
    silentLinkRefresh: true,
    bypassDomains: ['localhost', '127.0.0.1', 'internal.corp.local', 'mail.google.com'],
    hlsGrabber: true,
    ffmpegPath: '%LOCALAPPDATA%\\PDManager\\bin\\ffmpeg.exe',
    btPort: 6881,
    btDht: true,
    btPex: true,
    btUpnp: true,
    btSeedRatio: '1.0',
    btSequential: false,
    mcpEnabled: true,
    mcpBind: '127.0.0.1:6800',
    mcpToken: 'pd_demo_placeholder_token',
  };
}

export function createInitialScheduler(): SchedulerState {
  return {
    nightStart: '01:00',
    nightEnd: '06:00',
    maxConcurrent: 4,
    postAction: 'Verify Checksums',
    grid: Array.from({ length: 7 }, (_, d) =>
      Array.from({ length: 24 }, (__, h) =>
        h >= 1 && h < 6 ? 'night' : d < 5 && h >= 9 && h < 18 ? 'limited' : 'full',
      ),
    ),
  };
}

export function createInitialZipTree(): ZipNode[] {
  return [
    {
      id: 'dir-data',
      name: 'data/',
      isDir: true,
      expanded: true,
      children: [
        { id: 'zf-1', name: 'annotations_v4.json', isDir: false, sizeMB: 42.1, checked: true },
        { id: 'zf-2', name: 'test_metadata.csv', isDir: false, sizeMB: 12.8, checked: true },
      ],
    },
    {
      id: 'dir-models',
      name: 'models/',
      isDir: true,
      expanded: true,
      children: [
        { id: 'zf-3', name: 'weights_efficientnet_b4.pt', isDir: false, sizeMB: 780.4, checked: true },
        { id: 'zf-4', name: 'weights_heavy_resnext.pt', isDir: false, sizeMB: 4321.2, checked: false },
        { id: 'zf-5', name: 'config.yaml', isDir: false, sizeMB: 0.014, checked: true },
      ],
    },
    {
      id: 'dir-samples',
      name: 'samples/',
      isDir: true,
      expanded: true,
      children: [
        { id: 'zf-6', name: 'sample_audio_01.wav', isDir: false, sizeMB: 182.5, checked: true },
        { id: 'zf-7', name: 'sample_audio_02.wav', isDir: false, sizeMB: 195.2, checked: true },
        { id: 'zf-8', name: 'sample_video_hd.mp4', isDir: false, sizeMB: 1167.4, checked: false },
      ],
    },
    { id: 'zf-9', name: 'README.md', isDir: false, sizeMB: 0.024, checked: true },
    { id: 'zf-10', name: 'LICENSE', isDir: false, sizeMB: 0.004, checked: false },
  ];
}

export function createInitialDownloads(): DownloadItem[] {
  return [
    {
      id: 'dl-1',
      order: 1,
      name: 'ubuntu-26.04-desktop-amd64.iso',
      sizeMB: 4935.68,
      downloadedMB: 3079.8,
      progress: 62.4,
      speed: 118.4,
      status: 'active',
      protocol: 'HTTP/3 (QUIC)',
      protocolGroup: 'http',
      category: 'Disk Images',
      queue: 'Default Queue',
      url: 'https://releases.ubuntu.com/26.04/ubuntu-26.04-desktop-amd64.iso',
      referrer: 'https://ubuntu.com/download/desktop',
      savePath: 'D:\\ISO Library\\ubuntu-26.04-desktop-amd64.iso',
      stagingFile: 'ubuntu-26.04-desktop-amd64.iso.pdpart',
      verified: false,
      sha256Expected: 'e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855',
      sha256Actual: 'pending...',
      segments: makeSegments(8, 4.82, 62.4, true),
      mirrors: [
        { host: 'releases.ubuntu.com', rtt: 14, speed: 68.2, status: 'Primary' },
        { host: 'mirror.math.princeton.edu', rtt: 26, speed: 34.1, status: 'Hedging' },
        { host: 'mirrors.ocf.berkeley.edu', rtt: 41, speed: 16.1, status: 'Hedging' },
      ],
    },
    {
      id: 'dl-2',
      order: 2,
      name: 'dataset-v4.2-full.zip',
      sizeMB: 18851.84,
      downloadedMB: 0,
      progress: 0,
      speed: 0,
      status: 'inspecting',
      protocol: 'Remote ZIP',
      protocolGroup: 'zip',
      category: 'Archives',
      queue: 'Default Queue',
      url: 'https://data.archive.org/ml/dataset-v4.2-full.zip',
      referrer: 'https://archive.org/details/dataset-v4.2',
      savePath: 'E:\\Datasets\\dataset-v4.2-full.zip',
      stagingFile: 'dataset-v4.2-full.zip.pdpart',
      verified: false,
      sha256Expected: '9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08',
      sha256Actual: 'central directory fetched (142 ms)',
      segments: makeSegments(8, 18.41, 0, false),
      mirrors: [{ host: 'data.archive.org', rtt: 32, speed: 0, status: 'Range Ready' }],
    },
    {
      id: 'dl-3',
      order: 3,
      name: 'client-footage-4k-master.mp4',
      sizeMB: 3276.8,
      downloadedMB: 1350.0,
      progress: 41.2,
      speed: 0,
      status: 'expired',
      protocol: 'HTTP/2',
      protocolGroup: 'http',
      category: 'Video & Media',
      queue: 'Default Queue',
      url: 'https://s3.us-west-2.amazonaws.com/studio-bucket/client-footage-4k-master.mp4?X-Amz-Expires=300',
      referrer: 'https://studio.portal.io/deliverables/4k-master',
      savePath: 'C:\\Users\\User\\Downloads\\client-footage-4k-master.mp4',
      stagingFile: 'client-footage-4k-master.mp4.pdpart',
      verified: false,
      sha256Expected: '4b227777d4dd1fc61c6f884f48641d02b4d121d3fd328cb08b5531fcacdabf8a',
      sha256Actual: 'paused at offset 1,415,577,600',
      segments: makeSegments(8, 3.2, 41.2, false),
      mirrors: [{ host: 's3.us-west-2.amazonaws.com', rtt: 28, speed: 0, status: '403 Expired' }],
    },
    {
      id: 'dl-blocked',
      order: 4,
      name: 'imagenet-subset-v4.tar.zst',
      sizeMB: 1850.0,
      downloadedMB: 0,
      progress: 0,
      speed: 0,
      status: 'blocked_html',
      protocol: 'HTTP/2',
      protocolGroup: 'http',
      category: 'Archives',
      queue: 'Default Queue',
      url: 'https://archive.org/download/imagenet-subset-v4/imagenet-subset-v4.tar.zst',
      referrer: 'https://archive.org/details/imagenet-subset-v4',
      savePath: 'E:\\Datasets\\imagenet-subset-v4.tar.zst',
      stagingFile: 'imagenet-subset-v4.tar.zst.pdpart',
      verified: false,
      sha256Expected: '7f83b1657ff1fc53b92dc18148a1d65dfc2d4b1fa3d677284addd200126d9069',
      sha256Actual: 'aborted by HTML Block-Page Guard (0 corrupt bytes written)',
      segments: makeSegments(1, 1.8, 0, false),
      mirrors: [{ host: 'archive.org', rtt: 44, speed: 0, status: 'HTML WAF Caught' }],
    },
    {
      id: 'dl-4',
      order: 5,
      name: 'live-keynote-stream-4k.m3u8',
      sizeMB: 1894.4,
      downloadedMB: 720.0,
      progress: 38.0,
      speed: 28.6,
      status: 'active',
      protocol: 'HLS / DASH',
      protocolGroup: 'hls',
      category: 'Video & Media',
      queue: 'Default Queue',
      url: 'https://cdn-edge.keynote.tv/2026/master_4k.m3u8',
      referrer: 'https://keynote.tv/live/2026',
      savePath: 'C:\\Users\\User\\Downloads\\live-keynote-stream-4k.mp4',
      stagingFile: 'live-keynote-stream-4k.mp4.pdpart',
      verified: false,
      sha256Expected: 'muxing via ffmpeg on completion',
      sha256Actual: 'streaming 6 parallel segments',
      segments: makeSegments(6, 1.85, 38.0, true),
      mirrors: [{ host: 'cdn-edge.keynote.tv', rtt: 11, speed: 28.6, status: 'Primary' }],
    },
    {
      id: 'dl-5',
      order: 6,
      name: 'archlinux-2026.11.01-x86_64.iso',
      sizeMB: 924.1,
      downloadedMB: 0,
      progress: 0,
      speed: 0,
      status: 'queued',
      protocol: 'BitTorrent',
      protocolGroup: 'bt',
      category: 'Disk Images',
      queue: 'Night Queue',
      url: 'magnet:?xt=urn:btih:7e3b9c4a120d8f22a8c12e4b90c33d12a77f8091&dn=archlinux-2026.11.01-x86_64.iso',
      referrer: 'https://archlinux.org/download/',
      savePath: 'D:\\ISO Library\\archlinux-2026.11.01-x86_64.iso',
      stagingFile: 'archlinux-2026.11.01-x86_64.iso.pdpart',
      verified: false,
      sha256Expected: '6b86b273ff34fce19d6b804eff5a3f5747ada4eaa22f1d49c01e52ddb7875b4b',
      sha256Actual: 'queued (#1)',
      segments: makeSegments(8, 0.9, 0, false),
      mirrors: [{ host: 'librqbit DHT (48 peers)', rtt: 19, speed: 0, status: 'Standby' }],
    },
    {
      id: 'dl-6',
      order: 7,
      name: 'cyberpunk_2077_update_2.2.zip',
      sizeMB: 14540.8,
      downloadedMB: 8593.6,
      progress: 59.1,
      speed: 0,
      status: 'paused',
      protocol: 'HTTP/3 (QUIC)',
      protocolGroup: 'http',
      category: 'Archives',
      queue: 'Night Queue',
      url: 'https://cdn-l-gog.cdn.gog.com/patches/cyberpunk_2077_update_2.2.zip',
      referrer: 'https://www.gog.com/account',
      savePath: 'D:\\Software & Installers\\cyberpunk_2077_update_2.2.zip',
      stagingFile: 'cyberpunk_2077_update_2.2.zip.pdpart',
      verified: false,
      sha256Expected: 'd4735e3a265e16eee03f59718b9b5d03019c07d8b6c51f90da3a666eec13ab35',
      sha256Actual: 'paused (WAL checkpoint saved)',
      segments: makeSegments(8, 14.2, 59.1, false),
      mirrors: [{ host: 'cdn-l-gog.cdn.gog.com', rtt: 18, speed: 0, status: 'Paused' }],
    },
    {
      id: 'dl-7',
      order: 8,
      name: 'blender-4.5.0-windows-x64.msi',
      sizeMB: 512.4,
      downloadedMB: 512.4,
      progress: 100,
      speed: 0,
      status: 'completed',
      protocol: 'HTTP/3 (QUIC)',
      protocolGroup: 'http',
      category: 'Applications',
      queue: 'Default Queue',
      url: 'https://download.blender.org/release/Blender4.5/blender-4.5.0-windows-x64.msi',
      referrer: 'https://www.blender.org/download/',
      savePath: 'D:\\Software & Installers\\blender-4.5.0-windows-x64.msi',
      stagingFile: 'blender-4.5.0-windows-x64.msi',
      verified: true,
      sha256Expected: '4e07408562bedb8b60ce05c1decfe3ad16b72230967de01f640b7e4729b49fce',
      sha256Actual: '4e07408562bedb8b60ce05c1decfe3ad16b72230967de01f640b7e4729b49fce',
      segments: makeSegments(8, 0.5, 100, false),
      mirrors: [{ host: 'download.blender.org', rtt: 16, speed: 0, status: 'Done' }],
    },
    {
      id: 'dl-8',
      order: 9,
      name: 'ffmpeg-8.0-win64.7z',
      sizeMB: 94.8,
      downloadedMB: 94.8,
      progress: 100,
      speed: 0,
      status: 'completed',
      protocol: 'HTTP/2',
      protocolGroup: 'http',
      category: 'Archives',
      queue: 'Default Queue',
      url: 'https://www.gyan.dev/ffmpeg/builds/ffmpeg-8.0-win64.7z',
      referrer: 'https://ffmpeg.org/download.html',
      savePath: 'C:\\Users\\User\\Downloads\\ffmpeg-8.0-win64.7z',
      stagingFile: 'ffmpeg-8.0-win64.7z',
      verified: true,
      sha256Expected: 'ef2d127de37b942baad06145e54b0c619a1f22327b2ebbcfbec78f5564afe39d',
      sha256Actual: 'ef2d127de37b942baad06145e54b0c619a1f22327b2ebbcfbec78f5564afe39d',
      segments: makeSegments(4, 0.09, 100, false),
      mirrors: [{ host: 'gyan.dev', rtt: 22, speed: 0, status: 'Done' }],
    },
    {
      id: 'dl-9',
      order: 10,
      name: 'rustup-init-1.85.0-x86_64.exe',
      sizeMB: 162.1,
      downloadedMB: 162.1,
      progress: 100,
      speed: 0,
      status: 'completed',
      protocol: 'HTTP/3 (QUIC)',
      protocolGroup: 'http',
      category: 'Applications',
      queue: 'Default Queue',
      url: 'https://static.rust-lang.org/rustup/dist/x86_64-pc-windows-msvc/rustup-init.exe',
      referrer: 'https://www.rust-lang.org/tools/install',
      savePath: 'C:\\Users\\User\\Downloads\\rustup-init-1.85.0-x86_64.exe',
      stagingFile: 'rustup-init-1.85.0-x86_64.exe',
      verified: true,
      sha256Expected: '7902699be42c8a8e46fbbb4501726517e86b22c56a189f7625a6da49081b2451',
      sha256Actual: '7902699be42c8a8e46fbbb4501726517e86b22c56a189f7625a6da49081b2451',
      segments: makeSegments(6, 0.16, 100, false),
      mirrors: [{ host: 'static.rust-lang.org', rtt: 9, speed: 0, status: 'Done' }],
    },
    {
      id: 'dl-10',
      order: 11,
      name: 'docker-desktop-4.32.0-installer.exe',
      sizeMB: 612.8,
      downloadedMB: 612.8,
      progress: 100,
      speed: 0,
      status: 'completed',
      protocol: 'HTTP/2',
      protocolGroup: 'http',
      category: 'Applications',
      queue: 'Default Queue',
      url: 'https://desktop.docker.com/win/main/amd64/Docker%20Desktop%20Installer.exe',
      referrer: 'https://docs.docker.com/desktop/',
      savePath: 'D:\\Software & Installers\\docker-desktop-4.32.0-installer.exe',
      stagingFile: 'docker-desktop-4.32.0-installer.exe',
      verified: false,
      sha256Expected: '2c624232cdd221771294dfbb310aca000a0df6ac8b66b696d90ef06fdefb64a3',
      sha256Actual: '2c624232cdd221771294dfbb310aca000a0df6ac8b66b696d90ef06fdefb64a3',
      segments: makeSegments(8, 0.61, 100, false),
      mirrors: [{ host: 'desktop.docker.com', rtt: 15, speed: 0, status: 'Done' }],
    },
  ];
}

export function formatSize(mb: number): string {
  if (mb >= 1024) return `${(mb / 1024).toFixed(2)} GB`;
  if (mb < 1) return `${Math.round(mb * 1024)} KB`;
  return `${mb.toFixed(1)} MB`;
}

export function formatETA(dl: DownloadItem): string {
  if (dl.status === 'completed') return 'Done';
  if (
    dl.status === 'paused' ||
    dl.status === 'expired' ||
    dl.status === 'blocked_html' ||
    dl.status === 'queued' ||
    dl.status === 'inspecting'
  ) {
    return '—';
  }
  if (dl.speed <= 0.1) return '∞';
  const remMB = Math.max(0, dl.sizeMB - dl.downloadedMB);
  const secs = Math.ceil(remMB / dl.speed);
  if (secs < 60) return `0:${String(secs).padStart(2, '0')}`;
  const mins = Math.floor(secs / 60);
  const rSecs = secs % 60;
  return `${mins}:${String(rSecs).padStart(2, '0')}`;
}

export function getCounts(d: DownloadItem[]) {
  return {
    all: d.length,
    active: d.filter((x) => x.status === 'active').length,
    completed: d.filter((x) => x.status === 'completed').length,
    queued: d.filter((x) => x.status === 'queued').length,
    paused: d.filter((x) => x.status === 'paused').length,
    expired: d.filter((x) => x.status === 'expired' || x.status === 'blocked_html').length,
    zip: d.filter((x) => x.protocolGroup === 'zip').length,
    bt: d.filter((x) => x.protocolGroup === 'bt').length,
    http: d.filter((x) => x.protocolGroup === 'http').length,
    hls: d.filter((x) => x.protocolGroup === 'hls').length,
    catApps: d.filter((x) => x.category === 'Applications').length,
    catArchives: d.filter((x) => x.category === 'Archives').length,
    catVideo: d.filter((x) => x.category === 'Video & Media').length,
    catDocs: d.filter((x) => x.category === 'Documents').length,
    catDisk: d.filter((x) => x.category === 'Disk Images').length,
    qDefault: d.filter((x) => x.queue === 'Default Queue').length,
    qNight: d.filter((x) => x.queue === 'Night Queue').length,
  };
}

export function filterAndSortDownloads(
  downloads: DownloadItem[],
  activeFilter: string,
  searchQuery: string,
  sortKey: SortKey,
  sortDir: SortDir,
): DownloadItem[] {
  let list = [...downloads];
  if (activeFilter === 'active') list = list.filter((x) => x.status === 'active');
  else if (activeFilter === 'completed') list = list.filter((x) => x.status === 'completed');
  else if (activeFilter === 'queued') list = list.filter((x) => x.status === 'queued');
  else if (activeFilter === 'paused') list = list.filter((x) => x.status === 'paused');
  else if (activeFilter === 'expired') {
    list = list.filter((x) => x.status === 'expired' || x.status === 'blocked_html');
  } else if (activeFilter.startsWith('proto:')) {
    list = list.filter((x) => x.protocolGroup === activeFilter.slice(6));
  } else if (activeFilter.startsWith('cat:')) {
    list = list.filter((x) => x.category === activeFilter.slice(4));
  } else if (activeFilter.startsWith('queue:')) {
    list = list.filter((x) => x.queue === activeFilter.slice(6));
  }

  if (searchQuery.trim()) {
    const q = searchQuery.toLowerCase();
    list = list.filter(
      (x) =>
        x.name.toLowerCase().includes(q) ||
        x.url.toLowerCase().includes(q) ||
        x.protocol.toLowerCase().includes(q),
    );
  }

  const dir = sortDir === 'asc' ? 1 : -1;
  list.sort((a, b) => {
    if (sortKey === 'name') return a.name.localeCompare(b.name) * dir;
    if (sortKey === 'size') return (a.sizeMB - b.sizeMB) * dir;
    if (sortKey === 'progress') return (a.progress - b.progress) * dir;
    if (sortKey === 'speed') return (a.speed - b.speed) * dir;
    if (sortKey === 'status') return a.status.localeCompare(b.status) * dir;
    return (a.order - b.order) * dir;
  });

  return list;
}

export function getTotalSpeed(downloads: DownloadItem[]): number {
  return downloads.reduce((sum, d) => sum + (d.status === 'active' ? d.speed : 0), 0);
}

export function toggleDownloadPause(downloads: DownloadItem[], id: string): DownloadItem[] {
  return downloads.map((dl) => {
    if (dl.id !== id) return dl;
    if (dl.status === 'active') {
      return {
        ...dl,
        status: 'paused',
        speed: 0,
        segments: dl.segments.map((s) =>
          s.state === 'Done' ? s : { ...s, state: 'Paused', speed: 0 },
        ),
      };
    }
    if (dl.status === 'paused' || dl.status === 'queued' || dl.status === 'inspecting') {
      return {
        ...dl,
        status: 'active',
        speed: 42.5,
        segments: dl.segments.map((s) =>
          s.pct >= 100 ? s : { ...s, state: 'Active', speed: 8.2 },
        ),
      };
    }
    return dl;
  });
}

export function refreshExpiredDownload(downloads: DownloadItem[], id: string): DownloadItem[] {
  return downloads.map((dl) => {
    if (dl.id !== id) return dl;
    const nextMirrors = dl.mirrors.map((m, idx) =>
      idx === 0 ? { ...m, status: 'Primary (Refreshed)', speed: 64.2 } : m,
    );
    return {
      ...dl,
      status: 'active',
      speed: 64.2,
      url: dl.url.includes('X-Amz-Expires=')
        ? dl.url.replace(/X-Amz-Expires=\d+/, 'X-Amz-Expires=3600&refreshed=1')
        : `${dl.url}${dl.url.includes('?') ? '&' : '?'}refreshed=1`,
      mirrors: nextMirrors,
      segments: dl.segments.map((s) =>
        s.pct >= 100 ? s : { ...s, state: 'Active', speed: 11.4 },
      ),
    };
  });
}

export function retryBlockedDownload(downloads: DownloadItem[], id: string): DownloadItem[] {
  return downloads.map((dl) => {
    if (dl.id !== id) return dl;
    return {
      ...dl,
      status: 'active',
      speed: 46.8,
      sha256Actual: 'streaming verified binary bytes...',
      mirrors: dl.mirrors.map((m, idx) =>
        idx === 0 ? { ...m, status: 'Primary (Guard Passed)', speed: 46.8 } : m,
      ),
      segments: dl.segments.map((s) =>
        s.pct >= 100 ? s : { ...s, state: 'Active', speed: 11.7 },
      ),
    };
  });
}

export function pauseAllDownloads(downloads: DownloadItem[]): DownloadItem[] {
  return downloads.map((dl) =>
    dl.status === 'active'
      ? {
          ...dl,
          status: 'paused',
          speed: 0,
          segments: dl.segments.map((s) =>
            s.state === 'Done' ? s : { ...s, state: 'Paused', speed: 0 },
          ),
        }
      : dl,
  );
}

export function resumeAllDownloads(downloads: DownloadItem[]): DownloadItem[] {
  return downloads.map((dl) =>
    dl.status === 'paused'
      ? {
          ...dl,
          status: 'active',
          speed: 54.0,
          segments: dl.segments.map((s) =>
            s.pct >= 100 ? s : { ...s, state: 'Active', speed: 9.5 },
          ),
        }
      : dl,
  );
}

export function removeDownloadItem(downloads: DownloadItem[], id: string): DownloadItem[] {
  return downloads.filter((d) => d.id !== id);
}

export function verifyDownloadHash(downloads: DownloadItem[], id: string): DownloadItem[] {
  return downloads.map((dl) =>
    dl.id === id ? { ...dl, verified: true, sha256Actual: dl.sha256Expected } : dl,
  );
}

export function toggleDownloadQueue(downloads: DownloadItem[], id: string): DownloadItem[] {
  return downloads.map((dl) =>
    dl.id === id
      ? { ...dl, queue: dl.queue === 'Night Queue' ? 'Default Queue' : 'Night Queue' }
      : dl,
  );
}

export function addDownloadItem(
  downloads: DownloadItem[],
  payload: NewDownloadPayload,
): DownloadItem[] {
  const {
    name,
    url,
    sizeMB = 1280,
    protocol = 'HTTP/3 (QUIC)',
    protocolGroup = 'http',
    category = 'Archives',
    queue = 'Default Queue',
    savePath = 'C:\\Users\\User\\Downloads',
    status = 'active',
    sha256Expected = 'auto-verify on finish',
  } = payload;

  const id = `dl-${Date.now()}-${Math.random().toString(36).slice(2, 6)}`;
  let host = 'origin.mirror';
  try {
    host = new URL(url).hostname;
  } catch {
    // ignore invalid preview URL
  }

  const sep = savePath.includes('\\') ? '\\' : '/';
  const cleanFolder = savePath.replace(/[\\/]+$/, '');
  const item: DownloadItem = {
    id,
    order: 0,
    name,
    sizeMB,
    downloadedMB: 0,
    progress: 0,
    speed: status === 'active' ? 72.4 : 0,
    status,
    protocol,
    protocolGroup,
    category,
    queue,
    url,
    referrer: 'Direct / User Added',
    savePath: `${cleanFolder}${sep}${name}`,
    stagingFile: `${name}.pdpart`,
    verified: false,
    sha256Expected,
    sha256Actual: 'pending...',
    segments: makeSegments(8, sizeMB / 1024, 0, status === 'active'),
    mirrors: [
      {
        host,
        rtt: 15,
        speed: status === 'active' ? 72.4 : 0,
        status: status === 'active' ? 'Primary' : 'Standby',
      },
    ],
  };

  return [item, ...downloads.map((d) => ({ ...d, order: d.order + 1 }))];
}

export function getZipStats(tree: ZipNode[]): { count: number; totalMB: number } {
  let count = 0;
  let totalMB = 0;
  const walk = (nodes: ZipNode[]) => {
    for (const n of nodes) {
      if (n.isDir) walk(n.children);
      else if (n.checked) {
        count += 1;
        totalMB += n.sizeMB;
      }
    }
  };
  walk(tree);
  return { count, totalMB };
}

export function toggleZipNodeCheck(tree: ZipNode[], nodeId: string): ZipNode[] {
  return tree.map((node) => {
    if (node.id === nodeId) {
      if (node.isDir) {
        const allChecked = node.children.every((c) => c.checked);
        return {
          ...node,
          children: node.children.map((c) => ({ ...c, checked: !allChecked })),
        };
      }
      return { ...node, checked: !node.checked };
    }
    if (node.isDir) {
      return {
        ...node,
        children: node.children.map((c) => (c.id === nodeId ? { ...c, checked: !c.checked } : c)),
      };
    }
    return node;
  });
}

export function toggleZipDirExpand(tree: ZipNode[], dirId: string): ZipNode[] {
  return tree.map((node) =>
    node.isDir && node.id === dirId ? { ...node, expanded: !node.expanded } : node,
  );
}

export function tickSimulation(
  downloads: DownloadItem[],
  sparklineHistory: number[],
  prefs: PreferencesState,
  bandwidthLimit: number,
): { downloads: DownloadItem[]; sparklineHistory: number[]; completedNames: string[] } {
  const activeCount = downloads.filter((d) => d.status === 'active').length;
  if (activeCount === 0) {
    return { downloads, sparklineHistory, completedNames: [] };
  }

  const cap = bandwidthLimit > 0 ? bandwidthLimit : Infinity;
  const share = cap === Infinity ? Infinity : cap / activeCount;
  const completedNames: string[] = [];

  const nextDownloads = downloads.map((dl) => {
    if (dl.status !== 'active') return dl;

    const target = dl.id === 'dl-1' ? 118.4 : dl.id === 'dl-4' ? 28.6 : 64.0;
    const jitter = ((dl.downloadedMB * 13) % 6) - 3;
    const speed = Number(Math.max(1.2, Math.min(share, target + jitter)).toFixed(1));
    const deltaMB = speed * 0.25;
    const downloadedMB = Math.min(dl.sizeMB, dl.downloadedMB + deltaMB);
    const progress = (downloadedMB / dl.sizeMB) * 100;

    const segments: SegmentThread[] = dl.segments.map((s, idx) => {
      if (s.pct >= 100) return { ...s, speed: 0, state: 'Done' };
      const nextPct = Math.min(
        100,
        s.pct + (deltaMB / dl.sizeMB) * 100 * (0.85 + (idx % 3) * 0.15),
      );
      const segSpeed = Number(Math.max(0.5, speed / dl.segments.length).toFixed(1));
      const state: SegmentThread['state'] =
        nextPct >= 100
          ? 'Done'
          : idx === dl.segments.length - 1 && nextPct < 75
            ? 'Stealing'
            : 'Active';
      return { ...s, pct: nextPct, speed: segSpeed, state };
    });

    if (downloadedMB >= dl.sizeMB) {
      completedNames.push(dl.name);
      return {
        ...dl,
        status: 'completed' as const,
        downloadedMB: dl.sizeMB,
        progress: 100,
        speed: 0,
        stagingFile: dl.name,
        verified: prefs.autoSha256,
        sha256Actual: dl.sha256Expected,
        segments: segments.map((s) => ({ ...s, pct: 100, speed: 0, state: 'Done' as const })),
      };
    }

    return { ...dl, downloadedMB, progress, speed, segments };
  });

  const nextSpark = [...sparklineHistory, Number(getTotalSpeed(nextDownloads).toFixed(1))];
  if (nextSpark.length > 18) nextSpark.shift();

  return { downloads: nextDownloads, sparklineHistory: nextSpark, completedNames };
}
