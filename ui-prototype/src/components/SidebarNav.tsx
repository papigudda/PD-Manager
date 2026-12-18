import { Icons } from './Icons';

interface SidebarCounts {
  all: number;
  active: number;
  completed: number;
  queued: number;
  paused: number;
  expired: number;
  zip: number;
  bt: number;
  http: number;
  hls: number;
  catApps: number;
  catArchives: number;
  catVideo: number;
  catDocs: number;
  catDisk: number;
  qDefault: number;
  qNight: number;
}

interface SidebarNavProps {
  counts: SidebarCounts;
  activeFilter: string;
  extensionConnected: boolean;
  onSelectFilter: (filter: string) => void;
  onOpenSettings: () => void;
}

export function SidebarNav({
  counts,
  activeFilter,
  extensionConnected,
  onSelectFilter,
  onOpenSettings,
}: SidebarNavProps) {
  const nav = (id: string, icon: React.ReactNode, label: string, count: number) => (
    <button
      key={id}
      type="button"
      className={`nav-item ${activeFilter === id ? 'active' : ''}`}
      onClick={() => onSelectFilter(id)}
    >
      <span className="nav-item-left">
        {icon}
        <span className="truncate">{label}</span>
      </span>
      <span className="mono text-m" style={{ fontSize: 11 }}>
        {count}
      </span>
    </button>
  );

  return (
    <aside className="left-sidebar" aria-label="Navigation sidebar">
      <div className="sidebar-scroll">
        <div>
          <div className="sidebar-heading">Downloads</div>
          {nav('all', Icons.download, 'All Downloads', counts.all)}
          {nav('active', Icons.active, 'Active', counts.active)}
          {nav('completed', Icons.check, 'Completed', counts.completed)}
          {nav('queued', Icons.clock, 'Queued', counts.queued)}
          {nav('paused', Icons.pause, 'Paused', counts.paused)}
          {nav('expired', Icons.alert, 'Needs Action', counts.expired)}
        </div>

        <div>
          <div className="sidebar-heading">Protocols &amp; Sources</div>
          {nav('proto:zip', Icons.zip, 'Remote ZIP Previews', counts.zip)}
          {nav('proto:bt', Icons.magnet, 'BitTorrent / Magnet', counts.bt)}
          {nav('proto:http', Icons.globe, 'HTTP / HTTPS', counts.http)}
          {nav('proto:hls', Icons.stream, 'Media Streams (HLS)', counts.hls)}
        </div>

        <div>
          <div className="sidebar-heading">Categories</div>
          {nav('cat:Applications', Icons.app, 'Applications', counts.catApps)}
          {nav('cat:Archives', Icons.zip, 'Archives', counts.catArchives)}
          {nav('cat:Video & Media', Icons.stream, 'Video & Media', counts.catVideo)}
          {nav('cat:Documents', Icons.file, 'Documents', counts.catDocs)}
          {nav('cat:Disk Images', Icons.disc, 'Disk Images', counts.catDisk)}
        </div>

        <div>
          <div className="sidebar-heading">Queues</div>
          {nav('queue:Default Queue', Icons.download, 'Default Queue', counts.qDefault)}
          {nav('queue:Night Queue', Icons.moon, 'Night Queue (01–06)', counts.qNight)}
        </div>
      </div>

      <div className="sidebar-footer">
        <div className="kv-line mono">
          <span>342.1 GB free</span>
          <span className="text-m">Sparse .pdpart</span>
        </div>
        <div className="disk-bar">
          <div className="disk-bar-fill" />
        </div>
        <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 6, paddingTop: 2 }}>
          <div style={{ display: 'flex', alignItems: 'center', gap: 6, minWidth: 0 }}>
            <span
              className="status-dot-green"
              style={{ background: extensionConnected ? 'var(--sem-verified)' : 'var(--text-muted)' }}
            />
            <span className="truncate">
              Chrome MV3: {extensionConnected ? 'Connected' : 'Standby'}
            </span>
          </div>
          <button
            type="button"
            className="btn-ghost"
            style={{ height: 22, padding: '0 5px', flexShrink: 0 }}
            title="Open Settings"
            aria-label="Open Settings from sidebar"
            onClick={onOpenSettings}
          >
            {Icons.gear}
          </button>
        </div>
      </div>
    </aside>
  );
}
