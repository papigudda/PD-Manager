import { useState } from 'react';
import { RECENT_FOLDERS } from '../state/downloadEngine';
import type {
  DownloadItem,
  NewDownloadPayload,
  PrefTab,
  PreferencesState,
  SchedulerCell,
  SchedulerState,
} from '../types/download';
import { Icons } from './Icons';

interface NewDownloadModalProps {
  open: boolean;
  onClose: () => void;
  onAdd: (payload: NewDownloadPayload) => void;
}

export function NewDownloadModal({ open, onClose, onAdd }: NewDownloadModalProps) {
  const [url, setUrl] = useState('https://releases.llvm.org/20.1.0/llvm-20.1.0-src.tar.xz');
  const [name, setName] = useState('llvm-20.1.0-src.tar.xz');
  const [folder, setFolder] = useState(RECENT_FOLDERS[0]);
  const [queue, setQueue] = useState<DownloadItem['queue']>('Default Queue');
  const [conns, setConns] = useState('auto');
  const [sha, setSha] = useState('');

  if (!open) return null;

  const handleUrlChange = (val: string) => {
    setUrl(val);
    try {
      const parts = val.split('?')[0].split('/');
      const last = parts[parts.length - 1];
      if (last) setName(last);
    } catch {
      // ignore
    }
  };

  const handleStart = () => {
    const trimmedUrl = url.trim() || `https://example.com/${name}`;
    const finalName = name.trim() || 'download.bin';
    const isBt = trimmedUrl.startsWith('magnet:');
    onAdd({
      name: finalName,
      url: trimmedUrl,
      sizeMB: 640 + Math.round(Math.random() * 1400),
      protocol: isBt ? 'BitTorrent' : 'HTTP/3 (QUIC)',
      protocolGroup: isBt ? 'bt' : 'http',
      category: finalName.endsWith('.iso') ? 'Disk Images' : 'Archives',
      queue,
      savePath: folder,
      sha256Expected: sha.trim() || 'auto-verify on finish',
    });
    onClose();
  };

  const handleInspectZip = () => {
    const finalName = name.trim() || 'remote-archive.zip';
    onAdd({
      name: finalName.endsWith('.zip') ? finalName : `${finalName}.zip`,
      url: url.trim() || `https://data.archive.org/${finalName}`,
      sizeMB: 4200,
      protocol: 'Remote ZIP',
      protocolGroup: 'zip',
      category: 'Archives',
      savePath: folder,
      status: 'inspecting',
    });
    onClose();
  };

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div className="modal-window" style={{ width: 500 }} role="dialog" aria-modal="true" aria-label="New Download" onClick={(e) => e.stopPropagation()}>
        <div className="modal-header">
          <span className="text-p" style={{ fontWeight: 600, fontSize: 12 }}>New Download</span>
          <button type="button" className="btn-ghost" style={{ height: 20, width: 20, padding: 0 }} onClick={onClose} aria-label="Close">
            {Icons.close}
          </button>
        </div>
        <div style={{ padding: 16, display: 'flex', flexDirection: 'column', gap: 12, fontSize: 12 }}>
          <div>
            <label htmlFor="nd-url" className="text-s" style={{ display: 'block', fontSize: 11, fontWeight: 500, marginBottom: 4 }}>
              URL or Magnet Link
            </label>
            <input
              id="nd-url"
              type="text"
              className="input-native mono"
              style={{ width: '100%' }}
              placeholder="https://example.com/archive.tar.gz or magnet:?xt=..."
              value={url}
              onChange={(e) => handleUrlChange(e.target.value)}
            />
          </div>

          <div style={{ display: 'grid', gridTemplateColumns: '1fr 1fr', gap: 12 }}>
            <div>
              <label htmlFor="nd-name" className="text-s" style={{ display: 'block', fontSize: 11, fontWeight: 500, marginBottom: 4 }}>
                Filename
              </label>
              <input id="nd-name" type="text" className="input-native" style={{ width: '100%' }} value={name} onChange={(e) => setName(e.target.value)} />
            </div>
            <div>
              <label htmlFor="nd-folder" className="text-s" style={{ display: 'block', fontSize: 11, fontWeight: 500, marginBottom: 4 }}>
                Save Folder (Recent)
              </label>
              <select id="nd-folder" className="input-native" style={{ width: '100%' }} value={folder} onChange={(e) => setFolder(e.target.value)}>
                {RECENT_FOLDERS.map((f) => (
                  <option key={f} value={f}>{f}</option>
                ))}
                <option value="C:\\Users\\User\\Desktop">Browse...</option>
              </select>
            </div>
          </div>

          <div style={{ display: 'grid', gridTemplateColumns: '1fr 1fr', gap: 12 }}>
            <div>
              <label htmlFor="nd-queue" className="text-s" style={{ display: 'block', fontSize: 11, fontWeight: 500, marginBottom: 4 }}>
                Queue
              </label>
              <select id="nd-queue" className="input-native" style={{ width: '100%' }} value={queue} onChange={(e) => setQueue(e.target.value as DownloadItem['queue'])}>
                <option value="Default Queue">Default Queue</option>
                <option value="Night Queue">Night Queue (01:00–06:00)</option>
              </select>
            </div>
            <div>
              <label htmlFor="nd-conns" className="text-s" style={{ display: 'block', fontSize: 11, fontWeight: 500, marginBottom: 4 }}>
                Connections
              </label>
              <select id="nd-conns" className="input-native" style={{ width: '100%' }} value={conns} onChange={(e) => setConns(e.target.value)}>
                <option value="auto">Auto (AIMD Dynamic)</option>
                <option value="8">8 Threads</option>
                <option value="16">16 Threads</option>
                <option value="32">32 Threads</option>
              </select>
            </div>
          </div>

          <div>
            <label htmlFor="nd-sha" className="text-s" style={{ display: 'block', fontSize: 11, fontWeight: 500, marginBottom: 4 }}>
              Expected SHA-256 (Optional)
            </label>
            <input
              id="nd-sha"
              type="text"
              className="input-native mono"
              style={{ width: '100%' }}
              placeholder="Leave blank for automatic verification if server provides checksum"
              value={sha}
              onChange={(e) => setSha(e.target.value)}
            />
          </div>
        </div>

        <div className="modal-footer">
          <button type="button" className="btn-native" onClick={handleInspectZip}>
            {Icons.zip} Inspect Remote ZIP
          </button>
          <div style={{ display: 'flex', gap: 8 }}>
            <button type="button" className="btn-native" onClick={onClose}>Cancel</button>
            <button type="button" className="btn-primary" onClick={handleStart}>Start Download</button>
          </div>
        </div>
      </div>
    </div>
  );
}

interface SchedulerModalProps {
  open: boolean;
  scheduler: SchedulerState;
  onClose: () => void;
  onSave: (next: SchedulerState) => void;
}

export function SchedulerModal({ open, scheduler, onClose, onSave }: SchedulerModalProps) {
  const [draft, setDraft] = useState<SchedulerState>(scheduler);
  const days = ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun'];

  if (!open) return null;

  const cycleCell = (di: number, hi: number) => {
    const order: SchedulerCell[] = ['full', 'limited', 'night'];
    const cur = draft.grid[di][hi];
    const nextCell = order[(order.indexOf(cur) + 1) % 3];
    const nextGrid = draft.grid.map((row, rIdx) =>
      rIdx === di ? row.map((c, cIdx) => (cIdx === hi ? nextCell : c)) : row,
    );
    setDraft({ ...draft, grid: nextGrid });
  };

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div className="modal-window" style={{ width: 620 }} role="dialog" aria-modal="true" aria-label="Queue Scheduler" onClick={(e) => e.stopPropagation()}>
        <div className="modal-header">
          <span className="text-p" style={{ fontWeight: 600, fontSize: 12 }}>Queue Scheduler</span>
          <button type="button" className="btn-ghost" style={{ height: 20, width: 20, padding: 0 }} onClick={onClose} aria-label="Close">
            {Icons.close}
          </button>
        </div>

        <div style={{ padding: 16, display: 'flex', flexDirection: 'column', gap: 16, fontSize: 12 }}>
          <div style={{ display: 'grid', gridTemplateColumns: 'repeat(3, 1fr)', gap: 12 }}>
            <div>
              <label className="text-s" style={{ display: 'block', fontSize: 11, marginBottom: 4 }}>Night Queue Window</label>
              <div style={{ display: 'flex', alignItems: 'center', gap: 6 }}>
                <input type="time" className="input-native mono" style={{ flex: 1 }} value={draft.nightStart} onChange={(e) => setDraft({ ...draft, nightStart: e.target.value })} />
                <span className="text-m">–</span>
                <input type="time" className="input-native mono" style={{ flex: 1 }} value={draft.nightEnd} onChange={(e) => setDraft({ ...draft, nightEnd: e.target.value })} />
              </div>
            </div>
            <div>
              <label className="text-s" style={{ display: 'block', fontSize: 11, marginBottom: 4 }}>Max Concurrent</label>
              <input type="number" min={1} max={16} className="input-native mono" style={{ width: '100%' }} value={draft.maxConcurrent} onChange={(e) => setDraft({ ...draft, maxConcurrent: Number(e.target.value) || 4 })} />
            </div>
            <div>
              <label className="text-s" style={{ display: 'block', fontSize: 11, marginBottom: 4 }}>Post-Queue Action</label>
              <select className="input-native" style={{ width: '100%' }} value={draft.postAction} onChange={(e) => setDraft({ ...draft, postAction: e.target.value })}>
                {['None', 'Sleep System', 'Verify Checksums', 'Desktop Notification'].map((o) => (
                  <option key={o} value={o}>{o}</option>
                ))}
              </select>
            </div>
          </div>

          <div>
            <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', marginBottom: 6 }}>
              <span className="text-s" style={{ fontSize: 11, fontWeight: 500 }}>Weekly Bandwidth &amp; Queue Grid (Click cells to cycle)</span>
              <div style={{ display: 'flex', gap: 12, fontSize: 10.5 }} className="text-m">
                <span style={{ display: 'inline-flex', alignItems: 'center', gap: 4 }}>
                  <span style={{ width: 10, height: 10, borderRadius: 2, background: 'var(--accent)', display: 'inline-block' }} /> Night Queue
                </span>
                <span style={{ display: 'inline-flex', alignItems: 'center', gap: 4 }}>
                  <span style={{ width: 10, height: 10, borderRadius: 2, background: 'var(--sem-warn)', display: 'inline-block' }} /> Limited
                </span>
                <span style={{ display: 'inline-flex', alignItems: 'center', gap: 4 }}>
                  <span style={{ width: 10, height: 10, borderRadius: 2, background: 'var(--bg-track)', display: 'inline-block' }} /> Full Speed
                </span>
              </div>
            </div>

            <div className="surface-sidebar" style={{ border: '1px solid var(--border-hairline)', borderRadius: 5, padding: 10, display: 'flex', flexDirection: 'column', gap: 4 }}>
              {days.map((d, di) => (
                <div key={d} style={{ display: 'flex', alignItems: 'center', gap: 4 }}>
                  <span className="mono text-m" style={{ width: 32, fontSize: 10.5 }}>{d}</span>
                  <div className="sch-grid-row">
                    {draft.grid[di].map((cell, hi) => {
                      const bg = cell === 'night' ? 'var(--accent)' : cell === 'limited' ? 'var(--sem-warn)' : 'var(--bg-track)';
                      return (
                        <button
                          key={hi}
                          type="button"
                          className="sch-cell"
                          style={{ background: bg, opacity: cell === 'full' ? 0.6 : 0.9 }}
                          title={`${d} ${String(hi).padStart(2, '0')}:00 (${cell})`}
                          onClick={() => cycleCell(di, hi)}
                        />
                      );
                    })}
                  </div>
                </div>
              ))}
            </div>
          </div>
        </div>

        <div className="modal-footer" style={{ justifyContent: 'flex-end', gap: 8 }}>
          <button type="button" className="btn-native" onClick={onClose}>Cancel</button>
          <button type="button" className="btn-primary" onClick={() => { onSave(draft); onClose(); }}>Save Schedule</button>
        </div>
      </div>
    </div>
  );
}

interface TestCaptureModalProps {
  open: boolean;
  holdKeyBypass: string;
  onClose: () => void;
  onMuteAndLetBrowser: (domain: string, mute: boolean) => void;
  onAddCapture: (savePath: string, status: 'queued' | 'active') => void;
}

export function TestCaptureModal({
  open,
  holdKeyBypass,
  onClose,
  onMuteAndLetBrowser,
  onAddCapture,
}: TestCaptureModalProps) {
  const [folder, setFolder] = useState(RECENT_FOLDERS[0]);
  const [mute, setMute] = useState(false);

  if (!open) return null;

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div className="modal-window" style={{ width: 440 }} role="dialog" aria-modal="true" aria-label="Browser Download Intercepted" onClick={(e) => e.stopPropagation()}>
        <div className="modal-header" style={{ padding: '8px 14px' }}>
          <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
            <span className="status-dot-green" />
            <span className="text-p" style={{ fontWeight: 600, fontSize: 12 }}>Browser Download Intercepted (MV3)</span>
          </div>
          <button type="button" className="btn-ghost" style={{ height: 20, width: 20, padding: 0 }} onClick={onClose} aria-label="Close">
            {Icons.close}
          </button>
        </div>

        <div style={{ padding: 14, display: 'flex', flexDirection: 'column', gap: 12, fontSize: 12 }}>
          <div className="surface-sidebar" style={{ border: '1px solid var(--border-hairline)', borderRadius: 5, padding: 10, display: 'flex', gap: 10 }}>
            <span className="text-s">{Icons.disc}</span>
            <div style={{ minWidth: 0, flex: 1 }}>
              <div className="text-p truncate" style={{ fontWeight: 600 }}>fedora-workstation-43-x86_64.iso</div>
              <div className="mono text-s" style={{ fontSize: 11, marginTop: 2 }}>2.42 GB · application/octet-stream · HTTP/3 Ready</div>
              <div className="mono text-m truncate" style={{ fontSize: 10.5, marginTop: 2 }}>download.fedoraproject.org</div>
            </div>
          </div>

          <div>
            <label htmlFor="cap-folder" className="text-s" style={{ display: 'block', fontSize: 11, fontWeight: 500, marginBottom: 4 }}>
              Save Folder (Recent)
            </label>
            <select id="cap-folder" className="input-native" style={{ width: '100%' }} value={folder} onChange={(e) => setFolder(e.target.value)}>
              {RECENT_FOLDERS.map((f) => (
                <option key={f} value={f}>{f}</option>
              ))}
            </select>
          </div>

          <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', fontSize: 11 }} className="text-s">
            <label style={{ display: 'flex', alignItems: 'center', gap: 6, cursor: 'pointer' }}>
              <input type="checkbox" checked={mute} onChange={(e) => setMute(e.target.checked)} />
              <span>Mute domain (download.fedoraproject.org)</span>
            </label>
            <span className="mono text-m" style={{ fontSize: 10.5 }}>Hold {holdKeyBypass} to bypass</span>
          </div>
        </div>

        <div className="modal-footer" style={{ padding: '8px 14px' }}>
          <button type="button" className="btn-ghost" onClick={() => { onMuteAndLetBrowser('download.fedoraproject.org', mute); onClose(); }}>
            Let Browser Handle
          </button>
          <div style={{ display: 'flex', gap: 6 }}>
            <button type="button" className="btn-native" onClick={() => { onAddCapture(folder, 'queued'); onClose(); }}>Add to Queue</button>
            <button type="button" className="btn-primary" onClick={() => { onAddCapture(folder, 'active'); onClose(); }}>Download Now</button>
          </div>
        </div>
      </div>
    </div>
  );
}

interface PreferencesModalProps {
  open: boolean;
  prefs: PreferencesState;
  bandwidthLimit: number;
  onClose: () => void;
  onChangePrefs: (next: PreferencesState) => void;
  onChangeBandwidth: (limit: number) => void;
  onCopyToken: (token: string) => void;
}

export function PreferencesModal({
  open,
  prefs,
  bandwidthLimit,
  onClose,
  onChangePrefs,
  onChangeBandwidth,
  onCopyToken,
}: PreferencesModalProps) {
  const [tab, setTab] = useState<PrefTab>('general');
  const [domainInput, setDomainInput] = useState('');

  if (!open) return null;

  const tabs: Array<[PrefTab, string]> = [
    ['general', 'General & UI'],
    ['engine', 'Engine & Segments'],
    ['network', 'Network & Protocol'],
    ['disk', 'Disk I/O & Storage'],
    ['browser', 'Browser & Capture'],
    ['media', 'Media & Torrents'],
    ['privacy', 'Privacy, CLI & MCP'],
  ];

  const row = (title: string, desc: string, control: React.ReactNode) => (
    <div className="pref-row">
      <div style={{ minWidth: 0 }}>
        <div className="text-p" style={{ fontWeight: 500, fontSize: 12 }}>{title}</div>
        {desc && <div className="text-m" style={{ fontSize: 11, marginTop: 2 }}>{desc}</div>}
      </div>
      <div style={{ flexShrink: 0 }}>{control}</div>
    </div>
  );

  const toggle = (id: string, checked: boolean, onChange: (val: boolean) => void) => (
    <label className="toggle" htmlFor={id}>
      <input id={id} type="checkbox" checked={checked} onChange={(e) => onChange(e.target.checked)} />
      <span className="toggle-slider" />
    </label>
  );

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div className="modal-window" style={{ width: 740, height: 520 }} role="dialog" aria-modal="true" aria-label="Settings" onClick={(e) => e.stopPropagation()}>
        <div className="modal-header">
          <span className="text-p" style={{ fontWeight: 600, fontSize: 12 }}>Settings</span>
          <button type="button" className="btn-ghost" style={{ height: 20, width: 20, padding: 0 }} onClick={onClose} aria-label="Close">
            {Icons.close}
          </button>
        </div>

        <div style={{ flex: 1, display: 'flex', minHeight: 0, overflow: 'hidden' }}>
          <div className="surface-sidebar" style={{ width: 185, flexShrink: 0, borderRight: '1px solid var(--border-hairline)', padding: 8, overflowY: 'auto' }}>
            {tabs.map(([id, label]) => (
              <button
                key={id}
                type="button"
                className={`nav-item ${tab === id ? 'active' : ''}`}
                onClick={() => setTab(id)}
              >
                {label}
              </button>
            ))}
          </div>

          <div className="surface-workspace" style={{ flex: 1, overflowY: 'auto', padding: '8px 20px' }}>
            {tab === 'general' && (
              <>
                {row('Appearance Theme', 'Switch immediately between Native Light and Obsidian Dark', (
                  <div className="seg-group">
                    <button type="button" className={`seg-btn ${prefs.theme === 'light' ? 'active' : ''}`} onClick={() => onChangePrefs({ ...prefs, theme: 'light' })}>Native Light</button>
                    <button type="button" className={`seg-btn ${prefs.theme === 'dark' ? 'active' : ''}`} onClick={() => onChangePrefs({ ...prefs, theme: 'dark' })}>Obsidian Dark</button>
                  </div>
                ))}
                {row('Table Row Density', 'Compact (36px) or Standard (44px) table row height', (
                  <div className="seg-group">
                    <button type="button" className={`seg-btn ${prefs.density === 'compact' ? 'active' : ''}`} onClick={() => onChangePrefs({ ...prefs, density: 'compact' })}>Compact</button>
                    <button type="button" className={`seg-btn ${prefs.density === 'standard' ? 'active' : ''}`} onClick={() => onChangePrefs({ ...prefs, density: 'standard' })}>Standard</button>
                  </div>
                ))}
                {row('Default Startup Mode', 'Initial window geometry on launch', (
                  <select className="input-native" value={prefs.startupMode} onChange={(e) => onChangePrefs({ ...prefs, startupMode: e.target.value as PreferencesState['startupMode'] })}>
                    <option value="desktop">Full Desktop</option>
                    <option value="sidebar">Snap Sidebar</option>
                    <option value="pill">Floating Pill</option>
                  </select>
                ))}
                {row('Minimize to Floating Pill', 'Collapse window into drop-zone pill instead of taskbar', toggle('pref-minpill', prefs.minimizeToPill, (v) => onChangePrefs({ ...prefs, minimizeToPill: v })))}
                {row('Start on OS Login', 'Launch headless Rust tray engine (~11 MB RAM)', toggle('pref-login', prefs.startOnLogin, (v) => onChangePrefs({ ...prefs, startOnLogin: v })))}
              </>
            )}

            {tab === 'engine' && (
              <>
                {row('Work-Stealing Strategy', 'Algorithm for reassigning finished threads to slow chunks', (
                  <select className="input-native" value={prefs.workStealing} onChange={(e) => onChangePrefs({ ...prefs, workStealing: e.target.value as 'ewma' | 'classic' })}>
                    <option value="ewma">Proportional EWMA</option>
                    <option value="classic">Classic 50/50 Split</option>
                  </select>
                ))}
                {row('AIMD Auto-Scale Connections', 'Ramp threads up while throughput rises; back off on 429/503', toggle('pref-aimd', prefs.aimdAutoScale, (v) => onChangePrefs({ ...prefs, aimdAutoScale: v })))}
                {row('Thread Bounds (Min / Max)', `Current range: ${prefs.minThreads}–${prefs.maxThreads} parallel channels`, (
                  <div className="mono" style={{ display: 'flex', alignItems: 'center', gap: 6 }}>
                    <input type="number" min={1} max={16} className="input-native" style={{ width: 54 }} value={prefs.minThreads} onChange={(e) => onChangePrefs({ ...prefs, minThreads: Number(e.target.value) || 1 })} />
                    <span className="text-m">to</span>
                    <input type="number" min={2} max={64} className="input-native" style={{ width: 54 }} value={prefs.maxThreads} onChange={(e) => onChangePrefs({ ...prefs, maxThreads: Number(e.target.value) || 16 })} />
                  </div>
                ))}
                {row('Minimum Split Size', 'Prevent spawning new segments below threshold', (
                  <select className="input-native mono" value={prefs.minSplitMB} onChange={(e) => onChangePrefs({ ...prefs, minSplitMB: Number(e.target.value) })}>
                    {[1, 2, 4, 8, 16].map((v) => <option key={v} value={v}>{v} MB</option>)}
                  </select>
                ))}
                {row('Multi-Mirror Hedging', 'Pull byte ranges simultaneously across healthy mirrors', toggle('pref-mirror', prefs.multiMirror, (v) => onChangePrefs({ ...prefs, multiMirror: v })))}
                {row('HTML Block-Page Guard', 'Reject fake 200 OK CAPTCHA/HTML pages via magic bytes', toggle('pref-guard', prefs.htmlBlockGuard, (v) => onChangePrefs({ ...prefs, htmlBlockGuard: v })))}
              </>
            )}

            {tab === 'network' && (
              <>
                {row('HTTP/3 (QUIC) + 0-RTT Migration', 'Survive Wi-Fi to 5G/VPN handoffs in <15 ms', toggle('pref-h3', prefs.http3Quic, (v) => onChangePrefs({ ...prefs, http3Quic: v })))}
                {row('Browser TLS/H2 Impersonation', 'wreq BoringSSL JA3/JA4 fingerprint profile', (
                  <select className="input-native" value={prefs.tlsProfile} onChange={(e) => onChangePrefs({ ...prefs, tlsProfile: e.target.value })}>
                    {['Auto-Match Browser', 'Chrome 132', 'Firefox 134', 'Safari 18'].map((v) => <option key={v}>{v}</option>)}
                  </select>
                ))}
                {row('Global Speed Cap (MB/s)', '0 = Unlimited', <input type="number" min={0} className="input-native mono" style={{ width: 96 }} value={bandwidthLimit} onChange={(e) => onChangeBandwidth(Math.max(0, Number(e.target.value) || 0))} />)}
                {row('Per-Download Cap (MB/s)', '0 = Unlimited', <input type="number" min={0} className="input-native mono" style={{ width: 96 }} value={prefs.perDownloadCap} onChange={(e) => onChangePrefs({ ...prefs, perDownloadCap: Math.max(0, Number(e.target.value) || 0) })} />)}
                {row('Proxy Configuration', 'Route HTTP/QUIC traffic through proxy', (
                  <select className="input-native" value={prefs.proxyMode} onChange={(e) => onChangePrefs({ ...prefs, proxyMode: e.target.value })}>
                    {['System', 'Direct (No Proxy)', 'HTTP Proxy', 'SOCKS5'].map((v) => <option key={v}>{v}</option>)}
                  </select>
                ))}
                {row('Max Retry & Exponential Backoff', 'Retries before pausing task', <input type="number" min={1} max={50} className="input-native mono" style={{ width: 80 }} value={prefs.retryAttempts} onChange={(e) => onChangePrefs({ ...prefs, retryAttempts: Number(e.target.value) || 1 })} />)}
              </>
            )}

            {tab === 'disk' && (
              <>
                {row('Sparse Direct-Offset Staging (.pdpart)', 'FSCTL_SET_SPARSE + aligned flushes — eliminates 99% freeze', toggle('pref-prealloc', prefs.directOffsetPrealloc, (v) => onChangePrefs({ ...prefs, directOffsetPrealloc: v })))}
                {row('RAM Ring-Buffer Cache', `Coalesce writes in memory (${prefs.ringBufferMB} MB) to protect SSD`, (
                  <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
                    <input type="range" min={16} max={512} step={16} value={prefs.ringBufferMB} onChange={(e) => onChangePrefs({ ...prefs, ringBufferMB: Number(e.target.value) })} style={{ width: 120, accentColor: 'var(--accent)' }} />
                    <span className="mono" style={{ width: 52, textAlign: 'right' }}>{prefs.ringBufferMB} MB</span>
                  </div>
                ))}
                {row('Async I/O Backend', 'Kernel-level zero-copy disk writer', (
                  <select className="input-native" value={prefs.asyncBackend} onChange={(e) => onChangePrefs({ ...prefs, asyncBackend: e.target.value })}>
                    {['Windows IOCP (Sparse)', 'Windows Elevated (SetFileValidData)', 'Linux io_uring (Stage 5)', 'macOS F_PREALLOCATE (Stage 5)'].map((v) => <option key={v}>{v}</option>)}
                  </select>
                ))}
                {row('Automatic SHA-256 Verification', 'Validate checksums immediately on completion', toggle('pref-sha', prefs.autoSha256, (v) => onChangePrefs({ ...prefs, autoSha256: v })))}
                <div style={{ paddingTop: 12 }}>
                  <div className="text-s" style={{ fontSize: 11, fontWeight: 500, marginBottom: 6 }}>Category Auto-Routing</div>
                  <div className="mono" style={{ border: '1px solid var(--border-hairline)', borderRadius: 5, fontSize: 11 }}>
                    <div className="kv-line" style={{ padding: '6px 10px', borderBottom: '1px solid var(--border-hairline)' }}><span>Disk Images (.iso, .img)</span><span className="text-m">D:\ISO Library</span></div>
                    <div className="kv-line" style={{ padding: '6px 10px', borderBottom: '1px solid var(--border-hairline)' }}><span>Archives (.zip, .tar.xz)</span><span className="text-m">E:\Datasets</span></div>
                    <div className="kv-line" style={{ padding: '6px 10px' }}><span>Applications (.exe, .msi)</span><span className="text-m">D:\Software &amp; Installers</span></div>
                  </div>
                </div>
              </>
            )}

            {tab === 'browser' && (
              <>
                {row('MV3 Extension Status', 'Chrome, Edge (Stage 4) · Firefox (Stage 5)', <span className="badge-verified">{Icons.check} Connected (v1.0)</span>)}
                {row('Authenticated Local WS Fallback', 'Origin-checked + HMAC token bridge for sandboxed browsers', toggle('pref-ws', prefs.wsFallback, (v) => onChangePrefs({ ...prefs, wsFallback: v })))}
                {row('Hold-Key Bypass', 'Hold key while clicking link to let browser handle', (
                  <select className="input-native" value={prefs.holdKeyBypass} onChange={(e) => onChangePrefs({ ...prefs, holdKeyBypass: e.target.value as PreferencesState['holdKeyBypass'] })}>
                    {['Alt', 'Ctrl', 'Shift'].map((v) => <option key={v}>{v}</option>)}
                  </select>
                ))}
                {row('Minimum Intercept Size (MB)', 'Ignore tiny assets below threshold', <input type="number" min={0} className="input-native mono" style={{ width: 80 }} value={prefs.minInterceptMB} onChange={(e) => onChangePrefs({ ...prefs, minInterceptMB: Number(e.target.value) || 0 })} />)}
                {row('1-Click Silent Expired-Link Refresh', 'Auto-reacquire fresh signed URLs on 403/410', toggle('pref-silent', prefs.silentLinkRefresh, (v) => onChangePrefs({ ...prefs, silentLinkRefresh: v })))}
                <div style={{ paddingTop: 12 }}>
                  <div className="text-s" style={{ fontSize: 11, fontWeight: 500, marginBottom: 6 }}>Per-Domain Bypass List</div>
                  <div style={{ display: 'flex', gap: 6, marginBottom: 8 }}>
                    <input type="text" className="input-native mono" style={{ flex: 1 }} placeholder="e.g. docs.google.com" value={domainInput} onChange={(e) => setDomainInput(e.target.value)} />
                    <button
                      type="button"
                      className="btn-native"
                      onClick={() => {
                        const val = domainInput.trim().toLowerCase();
                        if (val && !prefs.bypassDomains.includes(val)) {
                          onChangePrefs({ ...prefs, bypassDomains: [...prefs.bypassDomains, val] });
                          setDomainInput('');
                        }
                      }}
                    >
                      Add Domain
                    </button>
                  </div>
                  <div style={{ display: 'flex', flexWrap: 'wrap', gap: 6 }}>
                    {prefs.bypassDomains.map((d) => (
                      <span key={d} className="badge-neutral mono">
                        {d}
                        <button
                          type="button"
                          className="btn-ghost"
                          style={{ height: 14, padding: '0 2px', marginLeft: 3 }}
                          onClick={() => onChangePrefs({ ...prefs, bypassDomains: prefs.bypassDomains.filter((x) => x !== d) })}
                        >
                          ×
                        </button>
                      </span>
                    ))}
                  </div>
                </div>
              </>
            )}

            {tab === 'media' && (
              <>
                {row('Native HLS (.m3u8) / DASH (.mpd) Grabber', 'Multi-threaded encrypted & adaptive stream capture', toggle('pref-hls', prefs.hlsGrabber, (v) => onChangePrefs({ ...prefs, hlsGrabber: v })))}
                {row('FFmpeg Auto-Muxer Path', 'On-demand lossless remuxing to MP4/MKV', <input type="text" className="input-native mono" style={{ width: 210 }} value={prefs.ffmpegPath} onChange={(e) => onChangePrefs({ ...prefs, ffmpegPath: e.target.value })} />)}
                {row('Pure-Rust BitTorrent (librqbit) Port', 'Stage 5 in-process TCP/uTP listen port', <input type="number" className="input-native mono" style={{ width: 96 }} value={prefs.btPort} onChange={(e) => onChangePrefs({ ...prefs, btPort: Number(e.target.value) || 6881 })} />)}
                {row('DHT / PEX / UPnP', 'Peer discovery and automatic port forwarding', (
                  <div style={{ display: 'flex', gap: 12, fontSize: 11 }}>
                    <label style={{ display: 'flex', alignItems: 'center', gap: 4 }}><input type="checkbox" checked={prefs.btDht} onChange={(e) => onChangePrefs({ ...prefs, btDht: e.target.checked })} /> DHT</label>
                    <label style={{ display: 'flex', alignItems: 'center', gap: 4 }}><input type="checkbox" checked={prefs.btPex} onChange={(e) => onChangePrefs({ ...prefs, btPex: e.target.checked })} /> PEX</label>
                    <label style={{ display: 'flex', alignItems: 'center', gap: 4 }}><input type="checkbox" checked={prefs.btUpnp} onChange={(e) => onChangePrefs({ ...prefs, btUpnp: e.target.checked })} /> UPnP</label>
                  </div>
                ))}
                {row('Seed Ratio Cap', 'Stop seeding automatically at ratio', <input type="text" className="input-native mono" style={{ width: 80 }} value={prefs.btSeedRatio} onChange={(e) => onChangePrefs({ ...prefs, btSeedRatio: e.target.value })} />)}
                {row('Sequential Piece Download', 'Enable previewing video torrents while downloading', toggle('pref-seq', prefs.btSequential, (v) => onChangePrefs({ ...prefs, btSequential: v })))}
              </>
            )}

            {tab === 'privacy' && (
              <>
                <div className="surface-sidebar kv-line" style={{ border: '1px solid var(--border-hairline)', borderRadius: 5, padding: 12, marginTop: 6, marginBottom: 4 }}>
                  <div>
                    <div className="text-p" style={{ fontWeight: 600, fontSize: 12, display: 'flex', alignItems: 'center', gap: 6 }}>
                      {Icons.shield} Strictly Zero Telemetry (Locked)
                    </div>
                    <div className="mono text-m" style={{ fontSize: 11, marginTop: 2 }}>0 bytes sent externally · Local-only SQLite WAL state</div>
                  </div>
                  <span className="badge-verified">Verified</span>
                </div>
                {row('Local REST API & MCP Server', 'Allow AI agents & scripts to queue and verify downloads', toggle('pref-mcp', prefs.mcpEnabled, (v) => onChangePrefs({ ...prefs, mcpEnabled: v })))}
                {row('Bind Address', 'Loopback only for local security', <input type="text" className="input-native mono" style={{ width: 160 }} value={prefs.mcpBind} onChange={(e) => onChangePrefs({ ...prefs, mcpBind: e.target.value })} />)}
                {row('Local Auth Token', 'Bearer token for MCP / REST requests', (
                  <div style={{ display: 'flex', alignItems: 'center', gap: 6 }}>
                    <code className="mono surface-sidebar" style={{ fontSize: 11, padding: '4px 8px', borderRadius: 4, border: '1px solid var(--border-hairline)' }}>{prefs.mcpToken}</code>
                    <button type="button" className="btn-native" onClick={() => onCopyToken(prefs.mcpToken)}>Copy</button>
                  </div>
                ))}
                <div style={{ paddingTop: 12, display: 'flex', flexDirection: 'column', gap: 8 }}>
                  <div className="text-s" style={{ fontSize: 11, fontWeight: 500 }}>CLI Compatibility (pdl binary · &lt;15 MB RAM)</div>
                  <div className="mono surface-sidebar text-p selectable" style={{ fontSize: 11, padding: 8, borderRadius: 4, border: '1px solid var(--border-hairline)' }}>
                    pdl -x 16 --http3 --verify-sha256 https://releases.ubuntu.com/26.04/ubuntu.iso
                  </div>
                  <div className="text-m" style={{ fontSize: 11 }}>
                    Build Integrity: Reproducible GitHub Actions · SignPath Authenticode Signed · SHA-256 Attested
                  </div>
                </div>
              </>
            )}
          </div>
        </div>

        <div className="modal-footer">
          <span className="mono text-m" style={{ fontSize: 11 }}>Changes apply live to the PD Manager Rust engine</span>
          <button type="button" className="btn-primary" onClick={onClose}>Done</button>
        </div>
      </div>
    </div>
  );
}
