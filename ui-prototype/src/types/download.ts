export type ViewportMode = 'desktop' | 'sidebar' | 'pill';
export type InspectorTab = 'segments' | 'zip' | 'mirrors' | 'details';
export type PrefTab =
  | 'general'
  | 'engine'
  | 'network'
  | 'disk'
  | 'browser'
  | 'media'
  | 'privacy';

export type DownloadStatus =
  | 'active'
  | 'inspecting'
  | 'expired'
  | 'blocked_html'
  | 'queued'
  | 'paused'
  | 'completed';

export type ProtocolGroup = 'http' | 'zip' | 'bt' | 'hls';
export type SortKey = 'order' | 'name' | 'size' | 'progress' | 'speed' | 'status';
export type SortDir = 'asc' | 'desc';

export interface SegmentThread {
  id: number;
  range: string;
  pct: number;
  speed: number;
  state: 'Active' | 'Stealing' | 'Done' | 'Paused';
}

export interface MirrorNode {
  host: string;
  rtt: number;
  speed: number;
  status: string;
}

export interface DownloadItem {
  id: string;
  order: number;
  name: string;
  sizeMB: number;
  downloadedMB: number;
  progress: number;
  speed: number;
  status: DownloadStatus;
  protocol: string;
  protocolGroup: ProtocolGroup;
  category: 'Applications' | 'Archives' | 'Video & Media' | 'Documents' | 'Disk Images';
  queue: 'Default Queue' | 'Night Queue';
  url: string;
  referrer: string;
  savePath: string;
  stagingFile: string;
  verified: boolean;
  sha256Expected: string;
  sha256Actual: string;
  segments: SegmentThread[];
  mirrors: MirrorNode[];
}

export interface ZipFileNode {
  id: string;
  name: string;
  isDir: false;
  sizeMB: number;
  checked: boolean;
}

export interface ZipDirNode {
  id: string;
  name: string;
  isDir: true;
  expanded: boolean;
  children: ZipFileNode[];
}

export type ZipNode = ZipDirNode | ZipFileNode;

export type SchedulerCell = 'full' | 'limited' | 'night';

export interface SchedulerState {
  nightStart: string;
  nightEnd: string;
  maxConcurrent: number;
  postAction: string;
  grid: SchedulerCell[][];
}

export interface PreferencesState {
  theme: 'light' | 'dark';
  density: 'compact' | 'standard';
  startupMode: ViewportMode;
  minimizeToPill: boolean;
  startOnLogin: boolean;
  workStealing: 'ewma' | 'classic';
  aimdAutoScale: boolean;
  minThreads: number;
  maxThreads: number;
  minSplitMB: number;
  multiMirror: boolean;
  htmlBlockGuard: boolean;
  http3Quic: boolean;
  tlsProfile: string;
  perDownloadCap: number;
  proxyMode: string;
  retryAttempts: number;
  directOffsetPrealloc: boolean;
  ringBufferMB: number;
  asyncBackend: string;
  autoSha256: boolean;
  wsFallback: boolean;
  holdKeyBypass: 'Alt' | 'Ctrl' | 'Shift';
  minInterceptMB: number;
  silentLinkRefresh: boolean;
  bypassDomains: string[];
  hlsGrabber: boolean;
  ffmpegPath: string;
  btPort: number;
  btDht: boolean;
  btPex: boolean;
  btUpnp: boolean;
  btSeedRatio: string;
  btSequential: boolean;
  mcpEnabled: boolean;
  mcpBind: string;
  mcpToken: string;
}

export interface ToastItem {
  id: string;
  message: string;
  tone: 'neutral' | 'verified' | 'warn';
}

export interface NewDownloadPayload {
  name: string;
  url: string;
  sizeMB?: number;
  protocol?: string;
  protocolGroup?: ProtocolGroup;
  category?: DownloadItem['category'];
  queue?: DownloadItem['queue'];
  savePath?: string;
  status?: DownloadStatus;
  sha256Expected?: string;
}
