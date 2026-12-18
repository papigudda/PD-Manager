import { formatSize, getZipStats } from '../state/downloadEngine';
import type { DownloadItem, InspectorTab, PreferencesState, ZipNode } from '../types/download';
import { Icons, SegmentedBar, SparklineSvg } from './Icons';

interface InspectorPanelProps {
  selected: DownloadItem;
  tab: InspectorTab;
  prefs: PreferencesState;
  sparklineHistory: number[];
  zipTree: ZipNode[];
  zipFilter: string;
  onTabChange: (tab: InspectorTab) => void;
  onClose: () => void;
  onZipFilterChange: (q: string) => void;
  onToggleZipNode: (id: string) => void;
  onToggleZipExpand: (id: string) => void;
  onDownloadSelectedZip: () => void;
  onReverifyHash: (id: string) => void;
  onRefreshExpired: (id: string) => void;
  onCopyUrl: (url: string) => void;
}

export function InspectorPanel({
  selected,
  tab,
  prefs,
  sparklineHistory,
  zipTree,
  zipFilter,
  onTabChange,
  onClose,
  onZipFilterChange,
  onToggleZipNode,
  onToggleZipExpand,
  onDownloadSelectedZip,
  onReverifyHash,
  onRefreshExpired,
  onCopyUrl,
}: InspectorPanelProps) {
  const totalSpeed = selected.status === 'active' ? selected.speed : 0;
  const ringUsed = Math.min(prefs.ringBufferMB, Math.round(totalSpeed * 0.35 + 4));
  const zipStats = getZipStats(zipTree);
  const q = zipFilter.toLowerCase();

  const renderZipNode = (node: ZipNode) => {
    if (node.isDir) {
      const visibleChildren = node.children.filter((c) => !q || c.name.toLowerCase().includes(q));
      if (q && visibleChildren.length === 0) return null;
      const allChecked = node.children.every((c) => c.checked);
      return (
        <div key={node.id} style={{ marginBottom: 4 }}>
          <div style={{ display: 'flex', alignItems: 'center', gap: 6, padding: '2px 4px', borderRadius: 4 }}>
            <button type="button" className="btn-ghost" style={{ height: 18, padding: '0 2px' }} onClick={() => onToggleZipExpand(node.id)}>
              {node.expanded ? Icons.chevDown : Icons.chevRight}
            </button>
            <input type="checkbox" checked={allChecked} onChange={() => onToggleZipNode(node.id)} />
            <span className="text-s">{Icons.folder}</span>
            <span style={{ fontWeight: 500 }} className="text-p">{node.name}</span>
          </div>
          {node.expanded && (
            <div style={{ paddingLeft: 20, display: 'flex', flexDirection: 'column', gap: 2 }}>
              {visibleChildren.map((child) => renderZipNode(child))}
            </div>
          )}
        </div>
      );
    }

    if (q && !node.name.toLowerCase().includes(q)) return null;
    return (
      <label
        key={node.id}
        style={{
          display: 'flex',
          alignItems: 'center',
          justifyContent: 'space-between',
          gap: 8,
          padding: '2px 4px',
          borderRadius: 4,
          cursor: 'pointer',
        }}
      >
        <span style={{ display: 'flex', alignItems: 'center', gap: 6, minWidth: 0 }}>
          <input type="checkbox" checked={node.checked} onChange={() => onToggleZipNode(node.id)} />
          <span className="text-m">{Icons.file}</span>
          <span className="truncate text-p">{node.name}</span>
        </span>
        <span className="mono text-m" style={{ fontSize: 11, flexShrink: 0 }}>
          {formatSize(node.sizeMB)}
        </span>
      </label>
    );
  };

  return (
    <aside className="right-inspector" aria-label="Task inspector" data-testid="inspector-panel">
      <div className="inspector-head">
        <div style={{ minWidth: 0 }}>
          <div className="truncate text-p" style={{ fontWeight: 600, fontSize: 12 }} title={selected.name}>
            {selected.name}
          </div>
          <div style={{ display: 'flex', alignItems: 'center', gap: 6, marginTop: 3, fontSize: 11 }} className="text-s mono">
            <span>{formatSize(selected.sizeMB)}</span>
            <span className="text-m">·</span>
            <span className="badge-neutral">{selected.protocol}</span>
          </div>
        </div>
        <button type="button" className="btn-ghost" style={{ height: 20, width: 20, padding: 0 }} onClick={onClose} title="Close Inspector">
          {Icons.close}
        </button>
      </div>

      <div className="inspector-tabs" role="tablist">
        {([
          ['segments', 'Segments'],
          ['zip', 'Remote ZIP'],
          ['mirrors', 'Mirrors & Hash'],
          ['details', 'Details'],
        ] as Array<[InspectorTab, string]>).map(([id, label]) => (
          <button
            key={id}
            type="button"
            role="tab"
            aria-selected={tab === id}
            className={`inspector-tab-btn ${tab === id ? 'active' : ''}`}
            onClick={() => onTabChange(id)}
          >
            {label}
          </button>
        ))}
      </div>

      <div className="inspector-body">
        {tab === 'segments' && (
          <div style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
            <div className="card-box">
              <div style={{ display: 'flex', alignItems: 'baseline', justifyContent: 'space-between', marginBottom: 4 }}>
                <span className="section-label">Live Throughput</span>
                <span className="mono text-p" style={{ fontSize: 13.5, fontWeight: 600 }}>
                  {totalSpeed.toFixed(1)} MB/s
                </span>
              </div>
              <SparklineSvg data={sparklineHistory} />
            </div>

            <div>
              <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', marginBottom: 6 }}>
                <span className="section-label">Work-Stealing Threads ({selected.segments.length})</span>
                <span className="mono text-m" style={{ fontSize: 10.5 }}>
                  {prefs.workStealing === 'ewma' ? 'EWMA Proportional' : 'Classic 50/50'}
                </span>
              </div>
              <div style={{ display: 'flex', flexDirection: 'column', gap: 6 }}>
                {selected.segments.map((s) => (
                  <div key={s.id} className="thread-card">
                    <div className="kv-line mono" style={{ fontSize: 11, marginBottom: 4 }}>
                      <span className="text-p" style={{ fontWeight: 500 }}>
                        T-{s.id} <span className="text-m" style={{ fontWeight: 400 }}>{s.range}</span>
                      </span>
                      <span
                        style={{
                          color:
                            s.state === 'Stealing'
                              ? 'var(--accent)'
                              : s.state === 'Done'
                                ? 'var(--sem-verified)'
                                : 'var(--text-secondary)',
                          fontWeight: s.state === 'Stealing' ? 600 : 400,
                        }}
                      >
                        {s.state}
                      </span>
                    </div>
                    <div className="kv-line">
                      <SegmentedBar
                        progress={s.pct}
                        status={s.state === 'Paused' ? 'paused' : s.state === 'Stealing' ? 'Stealing' : 'active'}
                        blocks={18}
                      />
                      <span className="mono text-s" style={{ fontSize: 10.5 }}>
                        {s.pct.toFixed(0)}% · {s.speed.toFixed(1)} MB/s
                      </span>
                    </div>
                  </div>
                ))}
              </div>
            </div>

            <div style={{ borderTop: '1px solid var(--border-hairline)', paddingTop: 10, display: 'flex', flexDirection: 'column', gap: 6 }}>
              <div className="kv-line"><span className="text-m">Protocol</span><span className="mono text-p">{selected.protocol}</span></div>
              <div className="kv-line"><span className="text-m">TLS Profile</span><span className="mono text-p">wreq · {prefs.tlsProfile}</span></div>
              <div className="kv-line"><span className="text-m">Disk I/O</span><span className="mono text-p">{prefs.directOffsetPrealloc ? 'Sparse · .pdpart' : 'Buffered'}</span></div>
              <div className="kv-line"><span className="text-m">Ring Buffer</span><span className="mono text-p">{ringUsed} / {prefs.ringBufferMB} MB</span></div>
            </div>
          </div>
        )}

        {tab === 'zip' && (
          <div style={{ display: 'flex', flexDirection: 'column', height: '100%' }}>
            <div style={{ marginBottom: 8 }}>
              <div style={{ fontSize: 11, fontWeight: 600 }} className="text-p">dataset-v4.2-full.zip</div>
              <div className="mono text-m" style={{ fontSize: 10.5, marginTop: 2 }}>
                18.41 GB · 12,408 files · HTTP Range (142 ms)
              </div>
            </div>

            <input
              type="text"
              className="input-native"
              style={{ width: '100%', marginBottom: 8 }}
              placeholder="Filter files in archive..."
              value={zipFilter}
              onChange={(e) => onZipFilterChange(e.target.value)}
            />

            <div className="card-box" style={{ flex: 1, overflowY: 'auto', padding: 6, marginBottom: 10 }}>
              {zipTree.map((node) => renderZipNode(node))}
            </div>

            <div style={{ borderTop: '1px solid var(--border-hairline)', paddingTop: 8, display: 'flex', flexDirection: 'column', gap: 8 }}>
              <div className="kv-line mono text-s">
                <span>Selected: {zipStats.count} files</span>
                <span className="text-p" style={{ fontWeight: 500 }}>{formatSize(zipStats.totalMB)} / 18.41 GB</span>
              </div>
              <button type="button" className="btn-primary" style={{ width: '100%', height: 28 }} onClick={onDownloadSelectedZip}>
                Download Selected ({formatSize(zipStats.totalMB)})
              </button>
            </div>
          </div>
        )}

        {tab === 'mirrors' && (
          <div style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
            <div>
              <div className="section-label" style={{ marginBottom: 6 }}>Multi-Mirror Hedging</div>
              <div style={{ display: 'flex', flexDirection: 'column', gap: 6 }}>
                {selected.mirrors.map((m) => (
                  <div key={m.host} className="thread-card kv-line">
                    <div style={{ minWidth: 0 }}>
                      <div className="mono text-p truncate" style={{ fontSize: 11 }}>{m.host}</div>
                      <div className="mono text-m" style={{ fontSize: 10.5 }}>RTT {m.rtt} ms · {m.status}</div>
                    </div>
                    <span className="mono text-p" style={{ fontWeight: 500, fontSize: 11 }}>{m.speed.toFixed(1)} MB/s</span>
                  </div>
                ))}
              </div>
            </div>

            <div className="card-box kv-line">
              <div>
                <div style={{ fontSize: 11, fontWeight: 600 }} className="text-p">HTML Block-Page Guard</div>
                <div style={{ fontSize: 10.5 }} className="text-m">Magic-byte &amp; Content-Type verified</div>
              </div>
              <span className="badge-verified">{Icons.check} Active</span>
            </div>

            <div className="card-box" style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
              <div className="kv-line">
                <span className="section-label">SHA-256 Integrity</span>
                {selected.verified ? (
                  <span className="badge-verified">{Icons.check} Verified</span>
                ) : (
                  <span className="badge-neutral">Pending</span>
                )}
              </div>
              <div>
                <div style={{ fontSize: 10 }} className="text-m">Expected</div>
                <div className="mono text-p selectable" style={{ fontSize: 10.5, wordBreak: 'break-all' }}>{selected.sha256Expected}</div>
              </div>
              <div>
                <div style={{ fontSize: 10 }} className="text-m">Computed</div>
                <div className="mono text-s selectable" style={{ fontSize: 10.5, wordBreak: 'break-all' }}>{selected.sha256Actual}</div>
              </div>
              <button type="button" className="btn-native" style={{ width: '100%', justifyContent: 'center' }} onClick={() => onReverifyHash(selected.id)}>
                Re-verify SHA-256
              </button>
            </div>
          </div>
        )}

        {tab === 'details' && (
          <div style={{ display: 'flex', flexDirection: 'column', gap: 10, fontSize: 11.5 }}>
            <div>
              <div className="section-label" style={{ marginBottom: 3 }}>Download URL</div>
              <div className="card-box mono text-p selectable" style={{ fontSize: 11, wordBreak: 'break-all' }}>{selected.url}</div>
            </div>
            <div>
              <div className="section-label" style={{ marginBottom: 3 }}>Source Referrer</div>
              <div className="mono text-s selectable" style={{ fontSize: 11, wordBreak: 'break-all' }}>{selected.referrer}</div>
            </div>
            <div>
              <div className="section-label" style={{ marginBottom: 3 }}>Save Path</div>
              <div className="mono text-p selectable" style={{ fontSize: 11, wordBreak: 'break-all' }}>{selected.savePath}</div>
            </div>
            <div>
              <div className="section-label" style={{ marginBottom: 3 }}>Staging File</div>
              <div className="mono text-s selectable" style={{ fontSize: 11, wordBreak: 'break-all' }}>{selected.stagingFile}</div>
            </div>
            <div style={{ borderTop: '1px solid var(--border-hairline)', paddingTop: 8, display: 'flex', flexDirection: 'column', gap: 6 }}>
              <div className="kv-line"><span className="text-m">Session Cookies</span><span className="mono text-p">Synced (MV3)</span></div>
              <div className="kv-line"><span className="text-m">SQLite WAL Offset</span><span className="mono text-p">{Math.round(selected.downloadedMB * 1048576).toLocaleString()} B</span></div>
              <div className="kv-line"><span className="text-m">Queue</span><span className="mono text-p">{selected.queue}</span></div>
            </div>
            <div style={{ display: 'flex', gap: 8, paddingTop: 4 }}>
              <button type="button" className="btn-native" style={{ flex: 1, justifyContent: 'center' }} onClick={() => onRefreshExpired(selected.id)}>
                {Icons.refresh} Refresh Expired Link
              </button>
              <button type="button" className="btn-native" onClick={() => onCopyUrl(selected.url)}>
                Copy URL
              </button>
            </div>
          </div>
        )}
      </div>
    </aside>
  );
}
