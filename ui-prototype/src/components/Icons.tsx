import type { DownloadItem } from '../types/download';

interface SvgProps {
  d: string;
  size?: number;
}

function MonoSvg({ d, size = 14 }: SvgProps) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 16 16"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.5"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      <path d={d} />
    </svg>
  );
}

export const Icons = {
  download: <MonoSvg d="M8 2.5v8m0 0L4.8 7.3M8 10.5l3.2-3.2M2.5 13h11" />,
  active: <MonoSvg d="M9 2L4 9h4l-1 5 5-7H8l1-5z" />,
  check: <MonoSvg d="M3.2 8.4l3 3 6.6-6.8" />,
  pause: <MonoSvg d="M5.5 3.5v9M10.5 3.5v9" />,
  play: (
    <svg width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinejoin="round" aria-hidden="true">
      <path d="M5 3.5l7.5 4.5L5 12.5V3.5z" />
    </svg>
  ),
  refresh: <MonoSvg d="M13 8a5 5 0 1 1-1.3-3.4M13 2.8v2.7h-2.7" />,
  alert: (
    <svg width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
      <path d="M8 2.3L14 13H2L8 2.3z" />
      <path d="M8 6.2v3.2M8 11.2h.01" />
    </svg>
  ),
  clock: (
    <svg width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
      <circle cx="8" cy="8" r="5.5" />
      <path d="M8 5v3.2l2.2 1.3" />
    </svg>
  ),
  zip: (
    <svg width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.4" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
      <path d="M3.5 2.5h6l3 3v8h-9v-11z" />
      <path d="M7.5 2.5v2m0 2v1.5m0 2v1.5" />
    </svg>
  ),
  magnet: <MonoSvg d="M4.5 3v5a3.5 3.5 0 0 0 7 0V3M3.5 5.5h2M10.5 5.5h2" />,
  globe: (
    <svg width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.4" aria-hidden="true">
      <circle cx="8" cy="8" r="5.5" />
      <path d="M2.5 8h11M8 2.5c1.8 1.8 1.8 9.2 0 11M8 2.5c-1.8 1.8-1.8 9.2 0 11" />
    </svg>
  ),
  stream: (
    <svg width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.4" strokeLinecap="round" aria-hidden="true">
      <rect x="2.5" y="3.5" width="11" height="9" rx="1.5" />
      <path d="M6.8 6.2l3 1.8-3 1.8V6.2z" />
    </svg>
  ),
  folder: <MonoSvg d="M2.5 4.2a1 1 0 0 1 1-1h3l1.3 1.5h4.7a1 1 0 0 1 1 1v6.1a1 1 0 0 1-1 1h-9a1 1 0 0 1-1-1V4.2z" />,
  file: (
    <svg width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.4" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
      <path d="M3.5 2.5h5.8l3.2 3.2v7.8h-9v-11z" />
      <path d="M9.3 2.5v3.2h3.2" />
    </svg>
  ),
  disc: (
    <svg width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.4" aria-hidden="true">
      <circle cx="8" cy="8" r="5.5" />
      <circle cx="8" cy="8" r="1.7" />
    </svg>
  ),
  app: (
    <svg width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.4" strokeLinejoin="round" aria-hidden="true">
      <rect x="2.5" y="2.5" width="4.5" height="4.5" rx="1" />
      <rect x="9" y="2.5" width="4.5" height="4.5" rx="1" />
      <rect x="2.5" y="9" width="4.5" height="4.5" rx="1" />
      <rect x="9" y="9" width="4.5" height="4.5" rx="1" />
    </svg>
  ),
  plus: <MonoSvg d="M8 3.2v9.6M3.2 8h9.6" />,
  search: (
    <svg width="13" height="13" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" aria-hidden="true">
      <circle cx="7" cy="7" r="4.5" />
      <path d="M10.5 10.5l3 3" />
    </svg>
  ),
  speed: (
    <svg width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.4" strokeLinecap="round" aria-hidden="true">
      <path d="M3 11.5a5.5 5.5 0 1 1 10 0" />
      <path d="M8 9.5l2.5-3" />
    </svg>
  ),
  calendar: (
    <svg width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.4" strokeLinecap="round" aria-hidden="true">
      <rect x="2.5" y="3.5" width="11" height="10" rx="1.5" />
      <path d="M5.5 2v2.5M10.5 2v2.5M2.5 6.8h11" />
    </svg>
  ),
  gear: (
    <svg width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.4" strokeLinecap="round" aria-hidden="true">
      <circle cx="8" cy="8" r="2.2" />
      <path d="M8 2.2v1.3M8 12.5v1.3M2.2 8h1.3M12.5 8h1.3M3.9 3.9l.9.9M11.2 11.2l.9.9M12.1 3.9l-.9.9M4.8 11.2l-.9.9" />
    </svg>
  ),
  close: <MonoSvg d="M4 4l8 8M12 4l-8 8" size={13} />,
  trash: <MonoSvg d="M3 4.5h10M6 4.5V3h4v1.5M4.5 4.5l.7 8.5h5.6l.7-8.5" size={13} />,
  sidebar: (
    <svg width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.4" aria-hidden="true">
      <rect x="2" y="3" width="12" height="10" rx="1.5" />
      <path d="M5.5 3v10" />
    </svg>
  ),
  inspector: (
    <svg width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.4" aria-hidden="true">
      <rect x="2" y="3" width="12" height="10" rx="1.5" />
      <path d="M10.5 3v10" />
    </svg>
  ),
  shield: <MonoSvg d="M8 2.2l5 2v3.6c0 3.1-2.1 5.3-5 6.2-2.9-.9-5-3.1-5-6.2V4.2l5-2z" size={13} />,
  moon: <MonoSvg d="M12.5 9.8A5 5 0 0 1 6.2 3.5a5 5 0 1 0 6.3 6.3z" size={13} />,
  sun: (
    <svg width="13" height="13" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.4" strokeLinecap="round" aria-hidden="true">
      <circle cx="8" cy="8" r="2.8" />
      <path d="M8 1.8v1.4M8 12.8v1.4M1.8 8h1.4M12.8 8h1.4M3.6 3.6l1 1M11.4 11.4l1 1M12.4 3.6l-1 1M4.6 11.4l-1 1" />
    </svg>
  ),
  chevRight: <MonoSvg d="M6 4l4 4-4 4" size={12} />,
  chevDown: <MonoSvg d="M4 6l4 4 4-4" size={12} />,
  capture: (
    <svg width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.4" strokeLinecap="round" aria-hidden="true">
      <path d="M2.5 5.5V3.5a1 1 0 0 1 1-1h2M10.5 2.5h2a1 1 0 0 1 1 1v2M13.5 10.5v2a1 1 0 0 1-1 1h-2M5.5 13.5h-2a1 1 0 0 1-1-1v-2" />
      <circle cx="8" cy="8" r="2" />
    </svg>
  ),
  expand: <MonoSvg d="M10 3h3v3M6 13H3v-3M13 3L9.5 6.5M3 13l3.5-3.5" size={13} />,
};

export function FileTypeIcon({ dl }: { dl: DownloadItem }) {
  if (dl.protocolGroup === 'zip' || dl.category === 'Archives') return Icons.zip;
  if (dl.protocolGroup === 'bt') return Icons.magnet;
  if (dl.protocolGroup === 'hls' || dl.category === 'Video & Media') return Icons.stream;
  if (dl.category === 'Disk Images') return Icons.disc;
  if (dl.category === 'Applications') return Icons.app;
  return Icons.file;
}

export function SegmentedBar({
  progress,
  status,
  blocks = 24,
}: {
  progress: number;
  status: string;
  blocks?: number;
}) {
  const filled = Math.round((progress / 100) * blocks);
  let cls = 'filled';
  if (status === 'paused') cls = 'paused';
  else if (status === 'expired') cls = 'warn';
  else if (status === 'blocked_html') cls = 'error';
  else if (status === 'Stealing') cls = 'stealing';

  return (
    <div className="seg-bar" aria-label={`${progress.toFixed(1)}% segmented progress`}>
      {Array.from({ length: blocks }, (_, idx) => (
        <span key={idx} className={`seg-block ${idx < filled ? cls : ''}`} />
      ))}
    </div>
  );
}

export function SparklineSvg({
  data,
  width = 288,
  height = 42,
}: {
  data: number[];
  width?: number;
  height?: number;
}) {
  const safe = data.length > 1 ? data : [0, ...data, 0];
  const max = Math.max(150, ...safe);
  const step = width / (safe.length - 1);
  const pts = safe
    .map((v, i) => `${(i * step).toFixed(1)},${(height - (v / max) * (height - 6) - 3).toFixed(1)}`)
    .join(' ');

  return (
    <svg width="100%" height={height} viewBox={`0 0 ${width} ${height}`} style={{ display: 'block' }} aria-label="Live throughput sparkline">
      <line x1="0" y1={height - 1} x2={width} y2={height - 1} stroke="var(--border-hairline)" strokeWidth="1" />
      <polyline fill="none" stroke="var(--accent)" strokeWidth="1.5" points={pts} />
    </svg>
  );
}
