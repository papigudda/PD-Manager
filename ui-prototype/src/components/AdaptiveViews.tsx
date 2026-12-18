import { useState } from 'react';
import { formatETA, formatSize } from '../state/downloadEngine';
import type { DownloadItem, ViewportMode } from '../types/download';
import { Icons, SegmentedBar, SparklineSvg } from './Icons';

interface SnapSidebarProps {
  downloads: DownloadItem[];
  activeCount: number;
  queuedCount: number;
  totalSpeed: number;
  onChangeMode: (mode: ViewportMode) => void;
  onNewDownload: () => void;
  onPauseAll: () => void;
  onResumeAll: () => void;
  onToggleRow: (id: string) => void;
  onRefreshExpired: (id: string) => void;
  onOpenSettings: () => void;
}

export function SnapSidebarView({
  downloads,
  activeCount,
  queuedCount,
  totalSpeed,
  onChangeMode,
  onNewDownload,
  onPauseAll,
  onResumeAll,
  onToggleRow,
  onRefreshExpired,
  onOpenSettings,
}: SnapSidebarProps) {
  return (
    <div className="desktop-stage" data-testid="snap-sidebar-view">
      <div className="snap-window">
        <div className="top-toolbar" style={{ padding: '8px 12px' }}>
          <div className="brand-wrap">
            <span className="brand-dot" />
            <span className="brand-name">PD Manager · Snap</span>
          </div>
          <div className="seg-group">
            <button type="button" className="seg-btn" onClick={() => onChangeMode('desktop')}>Full</button>
            <button type="button" className="seg-btn active" onClick={() => onChangeMode('sidebar')}>Snap</button>
            <button type="button" className="seg-btn" onClick={() => onChangeMode('pill')}>Pill</button>
          </div>
        </div>

        <div className="surface-sidebar border-h" style={{ borderBottomWidth: 1, borderBottomStyle: 'solid', padding: '8px 12px', display: 'flex', alignItems: 'center', justifyContent: 'space-between' }}>
          <div>
            <div className="mono text-p" style={{ fontSize: 13.5, fontWeight: 600 }}>
              {totalSpeed.toFixed(1)} MB/s
            </div>
            <div className="text-m" style={{ fontSize: 11 }}>
              {activeCount} active · {queuedCount} queued
            </div>
          </div>
          <div style={{ display: 'flex', gap: 4 }}>
            <button type="button" className="btn-primary" style={{ height: 24, padding: '0 8px' }} onClick={onNewDownload} aria-label="New Download">
              {Icons.plus}
            </button>
            <button type="button" className="btn-native" style={{ height: 24, padding: '0 8px' }} onClick={onPauseAll} aria-label="Pause All">
              {Icons.pause}
            </button>
            <button type="button" className="btn-native" style={{ height: 24, padding: '0 8px' }} onClick={onResumeAll} aria-label="Resume All">
              {Icons.play}
            </button>
            <button type="button" className="btn-native" style={{ height: 24, padding: '0 6px' }} onClick={onOpenSettings} aria-label="Open Settings">
              {Icons.gear}
            </button>
          </div>
        </div>

        <div style={{ flex: 1, overflowY: 'auto' }}>
          {downloads.map((dl) => (
            <div
              key={dl.id}
              style={{
                padding: '8px 12px',
                borderBottom: '1px solid var(--border-hairline)',
              }}
            >
              <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 8, marginBottom: 4 }}>
                <span className="truncate text-p" style={{ fontWeight: 500, fontSize: 12 }}>
                  {dl.name}
                </span>
                {dl.status === 'expired' ? (
                  <button type="button" className="btn-native btn-warn-inline" onClick={() => onRefreshExpired(dl.id)}>
                    Refresh
                  </button>
                ) : dl.status === 'completed' ? (
                  <span className="badge-verified" style={{ fontSize: 10 }}>Done</span>
                ) : (
                  <button type="button" className="btn-ghost" style={{ height: 20, padding: '0 4px' }} onClick={() => onToggleRow(dl.id)}>
                    {dl.status === 'active' ? Icons.pause : Icons.play}
                  </button>
                )}
              </div>
              <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 8, marginBottom: 4 }}>
                <SegmentedBar progress={dl.progress} status={dl.status} blocks={24} />
                <span className="mono text-s" style={{ fontSize: 11 }}>{dl.progress.toFixed(1)}%</span>
              </div>
              <div className="mono text-m" style={{ display: 'flex', justifyContent: 'space-between', fontSize: 10.5 }}>
                <span>{formatSize(dl.sizeMB)}</span>
                <span>{dl.status === 'active' ? `${dl.speed.toFixed(1)} MB/s · ETA ${formatETA(dl)}` : dl.status}</span>
              </div>
            </div>
          ))}
        </div>

        <div className="surface-toolbar mono text-m" style={{ borderTop: '1px solid var(--border-hairline)', padding: '6px 12px', display: 'flex', justifyContent: 'space-between', fontSize: 10.5 }}>
          <span>RAM: 11.4 MB · IOCP</span>
          <button type="button" className="btn-ghost" style={{ color: 'var(--accent)', height: 18, padding: 0, fontWeight: 500 }} onClick={() => onChangeMode('desktop')}>
            Expand →
          </button>
        </div>
      </div>
    </div>
  );
}

interface FloatingPillProps {
  activeCount: number;
  queuedCount: number;
  totalSpeed: number;
  sparklineHistory: number[];
  onChangeMode: (mode: ViewportMode) => void;
  onQuickAddUrl: (url: string) => void;
}

export function FloatingPillView({
  activeCount,
  queuedCount,
  totalSpeed,
  sparklineHistory,
  onChangeMode,
  onQuickAddUrl,
}: FloatingPillProps) {
  const [urlInput, setUrlInput] = useState('');

  const handleSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    const val = urlInput.trim();
    if (!val) return;
    onQuickAddUrl(val);
    setUrlInput('');
  };

  return (
    <div className="desktop-stage" data-testid="floating-pill-view">
      <div className="pill-window">
        <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 12 }}>
          <div style={{ display: 'flex', alignItems: 'center', gap: 10 }}>
            <div className="pill-icon-box">{Icons.download}</div>
            <div>
              <div className="mono text-p" style={{ fontSize: 13.5, fontWeight: 600 }}>
                {totalSpeed.toFixed(1)} MB/s
              </div>
              <div className="text-m" style={{ fontSize: 11 }}>
                {activeCount} active · {queuedCount} queued · 11.4 MB RAM
              </div>
            </div>
          </div>

          <div style={{ width: 96 }}>
            <SparklineSvg data={sparklineHistory} width={96} height={26} />
          </div>

          <button type="button" className="btn-native" style={{ height: 28 }} onClick={() => onChangeMode('desktop')}>
            {Icons.expand} Expand
          </button>
        </div>

        <form onSubmit={handleSubmit} style={{ display: 'flex', alignItems: 'center', gap: 6 }}>
          <input
            type="text"
            className="input-native"
            style={{ flex: 1 }}
            placeholder="Drop or paste URL / Magnet link and press Enter..."
            value={urlInput}
            onChange={(e) => setUrlInput(e.target.value)}
          />
          <button type="submit" className="btn-primary">Add</button>
        </form>
      </div>

      <div className="seg-group">
        <button type="button" className="seg-btn" onClick={() => onChangeMode('desktop')}>Full Desktop</button>
        <button type="button" className="seg-btn" onClick={() => onChangeMode('sidebar')}>Snap Sidebar</button>
        <button type="button" className="seg-btn active" onClick={() => onChangeMode('pill')}>Floating Pill</button>
      </div>
    </div>
  );
}
