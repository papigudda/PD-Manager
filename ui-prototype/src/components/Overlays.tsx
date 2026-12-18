import type { DownloadItem, ToastItem } from '../types/download';

interface BandwidthPopoverProps {
  open: boolean;
  anchorRect: DOMRect | null;
  bandwidthLimit: number;
  onSelectPreset: (val: number) => void;
  onSlide: (val: number) => void;
}

export function BandwidthPopover({
  open,
  anchorRect,
  bandwidthLimit,
  onSelectPreset,
  onSlide,
}: BandwidthPopoverProps) {
  if (!open || !anchorRect) return null;

  const top = anchorRect.bottom + 4;
  const left = Math.min(
    typeof window !== 'undefined' ? window.innerWidth - 270 : anchorRect.left,
    anchorRect.left,
  );

  return (
    <div
      id="bw-popover"
      className="bw-popover"
      style={{ top, left }}
      role="dialog"
      aria-label="Global bandwidth limit"
    >
      <div style={{ display: 'flex', justifyContent: 'space-between', fontSize: 11, fontWeight: 600, marginBottom: 8 }} className="text-p">
        <span>Global Speed Limit</span>
        <span className="mono" style={{ color: 'var(--accent)' }}>
          {bandwidthLimit === 0 ? 'Unlimited' : `${bandwidthLimit} MB/s`}
        </span>
      </div>
      <div style={{ display: 'grid', gridTemplateColumns: 'repeat(5, 1fr)', gap: 4, marginBottom: 10 }}>
        {[0, 5, 25, 50, 100].map((v) => (
          <button
            key={v}
            type="button"
            className="btn-native mono"
            style={{
              height: 24,
              padding: '0 4px',
              justifyContent: 'center',
              fontSize: 11,
              borderColor: bandwidthLimit === v ? 'var(--accent)' : undefined,
              color: bandwidthLimit === v ? 'var(--accent)' : undefined,
            }}
            onClick={() => onSelectPreset(v)}
          >
            {v === 0 ? '∞' : v}
          </button>
        ))}
      </div>
      <input
        type="range"
        min={0}
        max={200}
        step={5}
        value={bandwidthLimit}
        onChange={(e) => onSlide(Number(e.target.value))}
        style={{ width: '100%', accentColor: 'var(--accent)' }}
        aria-label="Bandwidth limit slider"
      />
    </div>
  );
}

interface ContextMenuProps {
  task: DownloadItem | null;
  x: number;
  y: number;
  onClose: () => void;
  onTogglePause: (id: string) => void;
  onInspectSegments: () => void;
  onRefreshExpired: (id: string) => void;
  onCopyUrl: (url: string) => void;
  onVerifyHash: (id: string) => void;
  onToggleQueue: (id: string) => void;
  onRemove: (id: string) => void;
}

export function ContextMenu({
  task,
  x,
  y,
  onClose,
  onTogglePause,
  onInspectSegments,
  onRefreshExpired,
  onCopyUrl,
  onVerifyHash,
  onToggleQueue,
  onRemove,
}: ContextMenuProps) {
  if (!task) return null;

  const top = Math.min((typeof window !== 'undefined' ? window.innerHeight : 800) - 240, y);
  const left = Math.min((typeof window !== 'undefined' ? window.innerWidth : 1200) - 220, x);

  const act = (fn: () => void) => {
    onClose();
    fn();
  };

  return (
    <div id="context-menu" className="context-menu" style={{ top, left }} role="menu">
      <button
        type="button"
        className="ctx-item"
        disabled={task.status === 'completed'}
        onClick={() => act(() => onTogglePause(task.id))}
      >
        {task.status === 'active' ? 'Pause Download' : 'Resume Download'}
      </button>
      <button type="button" className="ctx-item" onClick={() => act(onInspectSegments)}>
        Inspect Segments
      </button>
      <button type="button" className="ctx-item" onClick={() => act(() => onRefreshExpired(task.id))}>
        Refresh Expired Link
      </button>
      <div style={{ margin: '4px 0', borderTop: '1px solid var(--border-hairline)' }} />
      <button type="button" className="ctx-item" onClick={() => act(() => onCopyUrl(task.url))}>
        Copy Download URL
      </button>
      <button type="button" className="ctx-item" onClick={() => act(() => onVerifyHash(task.id))}>
        Verify SHA-256
      </button>
      <button type="button" className="ctx-item" onClick={() => act(() => onToggleQueue(task.id))}>
        {task.queue === 'Night Queue' ? 'Move to Default Queue' : 'Move to Night Queue'}
      </button>
      <div style={{ margin: '4px 0', borderTop: '1px solid var(--border-hairline)' }} />
      <button type="button" className="ctx-item" onClick={() => act(() => onRemove(task.id))}>
        Remove from List
      </button>
    </div>
  );
}

export function ToastStack({ toasts }: { toasts: ToastItem[] }) {
  return (
    <div className="toast-root" aria-live="polite">
      {toasts.map((t) => (
        <div key={t.id} className={`toast-card ${t.tone}`}>
          {t.message}
        </div>
      ))}
    </div>
  );
}
