import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { FloatingPillView, SnapSidebarView } from './components/AdaptiveViews';
import { FileTypeIcon, Icons, SegmentedBar } from './components/Icons';
import { InspectorPanel } from './components/InspectorPanel';
import {
  NewDownloadModal,
  PreferencesModal,
  SchedulerModal,
  TestCaptureModal,
} from './components/Modals';
import { BandwidthPopover, ContextMenu, ToastStack } from './components/Overlays';
import { SidebarNav } from './components/SidebarNav';
import {
  addDownloadItem,
  createInitialDownloads,
  createInitialPrefs,
  createInitialScheduler,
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
  toggleDownloadQueue,
  toggleZipDirExpand,
  toggleZipNodeCheck,
  verifyDownloadHash,
} from './state/downloadEngine';
import type {
  DownloadItem,
  InspectorTab,
  NewDownloadPayload,
  SortDir,
  SortKey,
  ToastItem,
  ViewportMode,
} from './types/download';

export function App() {
  const [downloads, setDownloads] = useState(createInitialDownloads);
  const [prefs, setPrefs] = useState(createInitialPrefs);
  const [scheduler, setScheduler] = useState(createInitialScheduler);
  const [zipTree, setZipTree] = useState(createInitialZipTree);
  const [zipFilter, setZipFilter] = useState('');

  const [viewportMode, setViewportMode] = useState<ViewportMode>('desktop');
  const [sidebarOpen, setSidebarOpen] = useState(true);
  const [inspectorOpen, setInspectorOpen] = useState(true);
  const [inspectorTab, setInspectorTab] = useState<InspectorTab>('segments');
  const [selectedId, setSelectedId] = useState<string | null>('dl-1');
  const [activeFilter, setActiveFilter] = useState<string>('all');
  const [searchQuery, setSearchQuery] = useState('');
  const [sortKey, setSortKey] = useState<SortKey>('order');
  const [sortDir, setSortDir] = useState<SortDir>('asc');
  const [bandwidthLimit, setBandwidthLimit] = useState(0);
  const [sparklineHistory, setSparklineHistory] = useState<number[]>([
    98, 104, 112, 109, 118, 124, 121, 132, 128, 141, 138, 145, 147, 144, 147,
  ]);

  const [modal, setModal] = useState<'none' | 'new' | 'scheduler' | 'capture' | 'prefs'>('none');
  const [bwOpen, setBwOpen] = useState(false);
  const [bwRect, setBwRect] = useState<DOMRect | null>(null);
  const [ctxMenu, setCtxMenu] = useState<{ taskId: string; x: number; y: number } | null>(null);
  const [toasts, setToasts] = useState<ToastItem[]>([]);

  const searchInputRef = useRef<HTMLInputElement | null>(null);
  const bwButtonRef = useRef<HTMLButtonElement | null>(null);

  const pushToast = useCallback((message: string, tone: ToastItem['tone'] = 'neutral') => {
    const id = `toast-${Date.now()}-${Math.random().toString(36).slice(2, 6)}`;
    setToasts((prev) => [...prev.slice(-3), { id, message, tone }]);
    window.setTimeout(() => {
      setToasts((prev) => prev.filter((t) => t.id !== id));
    }, 2600);
  }, []);

  const copyText = useCallback(
    (text: string, label = 'Copied to clipboard') => {
      try {
        void navigator.clipboard?.writeText(text);
      } catch {
        // ignore if clipboard blocked
      }
      pushToast(label);
    },
    [pushToast],
  );

  useEffect(() => {
    document.documentElement.setAttribute('data-theme', prefs.theme);
    document.documentElement.setAttribute('data-density', prefs.density);
  }, [prefs.theme, prefs.density]);

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === 'k') {
        e.preventDefault();
        searchInputRef.current?.focus();
      } else if ((e.metaKey || e.ctrlKey) && e.key === ',') {
        e.preventDefault();
        setModal('prefs');
      } else if (e.key === 'Escape') {
        setModal('none');
        setBwOpen(false);
        setCtxMenu(null);
      }
    };
    const onDocClick = (e: MouseEvent) => {
      const target = e.target as HTMLElement | null;
      if (!target?.closest('#context-menu')) setCtxMenu(null);
      if (!target?.closest('#bw-popover') && !target?.closest('#btn-bw-limit')) setBwOpen(false);
    };
    document.addEventListener('keydown', onKeyDown);
    document.addEventListener('click', onDocClick);
    return () => {
      document.removeEventListener('keydown', onKeyDown);
      document.removeEventListener('click', onDocClick);
    };
  }, []);

  useEffect(() => {
    const timer = window.setInterval(() => {
      const activeTag = document.activeElement?.tagName;
      if (modal !== 'none' || activeTag === 'INPUT' || activeTag === 'TEXTAREA') {
        return;
      }
      setDownloads((prevDownloads) => {
        const result = tickSimulation(prevDownloads, sparklineHistory, prefs, bandwidthLimit);
        if (result.sparklineHistory !== sparklineHistory) {
          setSparklineHistory(result.sparklineHistory);
        }
        for (const name of result.completedNames) {
          pushToast(`Completed & Verified: ${name}`, 'verified');
        }
        return result.downloads;
      });
    }, 250);
    return () => window.clearInterval(timer);
  }, [modal, prefs, bandwidthLimit, sparklineHistory, pushToast]);

  const counts = useMemo(() => getCounts(downloads), [downloads]);
  const filtered = useMemo(
    () => filterAndSortDownloads(downloads, activeFilter, searchQuery, sortKey, sortDir),
    [downloads, activeFilter, searchQuery, sortKey, sortDir],
  );
  const selected = useMemo(
    () => downloads.find((x) => x.id === selectedId) ?? downloads[0] ?? null,
    [downloads, selectedId],
  );
  const totalSpeed = useMemo(() => getTotalSpeed(downloads), [downloads]);

  const handleSort = (key: SortKey) => {
    if (sortKey === key) setSortDir((d) => (d === 'asc' ? 'desc' : 'asc'));
    else {
      setSortKey(key);
      setSortDir('asc');
    }
  };

  const sortArrow = (key: SortKey) => {
    if (sortKey !== key) return '';
    return sortDir === 'asc' ? '▲' : '▼';
  };

  const handleSelectRow = (dl: DownloadItem) => {
    setSelectedId(dl.id);
    if (dl.protocolGroup === 'zip') {
      setInspectorTab('zip');
      setInspectorOpen(true);
    }
  };

  const handleAddDownload = (payload: NewDownloadPayload) => {
    setDownloads((prev) => {
      const next = addDownloadItem(prev, payload);
      setSelectedId(next[0].id);
      return next;
    });
    if (payload.protocolGroup === 'zip') {
      setInspectorTab('zip');
      setInspectorOpen(true);
    }
    pushToast(
      `Added ${payload.name} (${payload.status === 'inspecting' ? 'inspecting' : payload.status ?? 'Downloading'})`,
      'verified',
    );
  };

  const handleTogglePause = (id: string) => {
    const dl = downloads.find((x) => x.id === id);
    setDownloads((prev) => toggleDownloadPause(prev, id));
    if (dl) pushToast(`${dl.status === 'active' ? 'Paused' : 'Resumed'} ${dl.name}`);
  };

  const handleRefreshExpired = (id: string) => {
    const dl = downloads.find((x) => x.id === id);
    if (!dl) return;
    setDownloads((prev) => refreshExpiredDownload(prev, id));
    pushToast(`Link refreshed cleanly — resumed from ${dl.progress.toFixed(1)}%`, 'verified');
  };

  const handleRetryBlocked = (id: string) => {
    const dl = downloads.find((x) => x.id === id);
    setDownloads((prev) => retryBlockedDownload(prev, id));
    if (dl) pushToast(`Re-probing ${dl.name} via wreq TLS impersonation...`);
  };

  const handleRemove = (id: string) => {
    const dl = downloads.find((x) => x.id === id);
    setDownloads((prev) => {
      const next = removeDownloadItem(prev, id);
      if (selectedId === id) setSelectedId(next[0]?.id ?? null);
      return next;
    });
    if (dl) pushToast(`Removed ${dl.name}`);
  };

  const handleDownloadSelectedZip = () => {
    const stats = getZipStats(zipTree);
    if (stats.count === 0) {
      pushToast('Select at least one file inside the archive', 'warn');
      return;
    }
    handleAddDownload({
      name: `dataset-v4.2-partial (${stats.count} files).zip`,
      url: 'https://data.archive.org/ml/dataset-v4.2-full.zip#partial-range',
      sizeMB: stats.totalMB,
      protocol: 'HTTP/3 (Range)',
      protocolGroup: 'http',
      category: 'Archives',
      savePath: 'E:\\Datasets',
    });
  };

  const ramUsage = (11.2 + counts.active * 0.4).toFixed(1);
  const cpuUsage = (0.3 + counts.active * 0.25).toFixed(1);
  const ringUsed = Math.min(prefs.ringBufferMB, Math.round(counts.active * 18 + 6));
  const ctxTask = ctxMenu ? downloads.find((d) => d.id === ctxMenu.taskId) ?? null : null;

  return (
    <div className="app-shell">
      {viewportMode === 'sidebar' ? (
        <SnapSidebarView
          downloads={downloads}
          activeCount={counts.active}
          queuedCount={counts.queued}
          totalSpeed={totalSpeed}
          onChangeMode={setViewportMode}
          onNewDownload={() => setModal('new')}
          onPauseAll={() => {
            setDownloads(pauseAllDownloads);
            pushToast('Paused all active downloads');
          }}
          onResumeAll={() => {
            setDownloads(resumeAllDownloads);
            pushToast('Resumed paused downloads');
          }}
          onToggleRow={handleTogglePause}
          onRefreshExpired={handleRefreshExpired}
          onOpenSettings={() => setModal('prefs')}
        />
      ) : viewportMode === 'pill' ? (
        <FloatingPillView
          activeCount={counts.active}
          queuedCount={counts.queued}
          totalSpeed={totalSpeed}
          sparklineHistory={sparklineHistory}
          onChangeMode={setViewportMode}
          onQuickAddUrl={(url) => {
            const parts = url.split('?')[0].split('/');
            const name = parts[parts.length - 1] || 'dropped-file.bin';
            handleAddDownload({ name, url, sizeMB: 820 });
          }}
        />
      ) : (
        <>
          <header className="top-toolbar">
            <div className="toolbar-group">
              <button
                type="button"
                className="btn-ghost"
                title="Toggle Sidebar"
                aria-label="Toggle Sidebar"
                onClick={() => setSidebarOpen((v) => !v)}
              >
                {Icons.sidebar}
              </button>
              <div className="brand-wrap">
                <span className="brand-dot" />
                <span className="brand-name">PD Manager</span>
              </div>

              <div className="seg-group" role="group" aria-label="Quick status filter">
                {([
                  ['all', 'All', counts.all],
                  ['active', 'Active', counts.active],
                  ['queued', 'Queued', counts.queued],
                  ['completed', 'Completed', counts.completed],
                ] as Array<[string, string, number]>).map(([id, label, cnt]) => (
                  <button
                    key={id}
                    type="button"
                    className={`seg-btn ${activeFilter === id ? 'active' : ''}`}
                    onClick={() => setActiveFilter(id)}
                  >
                    {label} <span className="mono text-m">{cnt}</span>
                  </button>
                ))}
              </div>

              <div className="v-sep" />

              <button type="button" className="btn-primary" onClick={() => setModal('new')}>
                {Icons.plus}
                <span>New Download</span>
              </button>
              <button
                type="button"
                className="btn-native"
                onClick={() => {
                  setDownloads(pauseAllDownloads);
                  pushToast('Paused all active downloads');
                }}
              >
                {Icons.pause}
                <span>Pause All</span>
              </button>
              <button
                type="button"
                className="btn-native"
                onClick={() => {
                  setDownloads(resumeAllDownloads);
                  pushToast('Resumed paused downloads');
                }}
              >
                {Icons.play}
                <span>Resume All</span>
              </button>
              <button
                id="btn-bw-limit"
                ref={bwButtonRef}
                type="button"
                className="btn-native"
                onClick={(e) => {
                  e.stopPropagation();
                  setBwRect(bwButtonRef.current?.getBoundingClientRect() ?? null);
                  setBwOpen((v) => !v);
                }}
              >
                {Icons.speed}
                <span>
                  {bandwidthLimit > 0 ? <span className="mono">{bandwidthLimit} MB/s</span> : 'Limit Bandwidth'}
                </span>
              </button>
            </div>

            <div className="toolbar-group">
              <div className="search-wrap">
                <span className="search-icon">{Icons.search}</span>
                <input
                  ref={searchInputRef}
                  id="search-input"
                  type="text"
                  className="input-native search-field"
                  aria-label="Search downloads"
                  placeholder="Search or filter URLs..."
                  value={searchQuery}
                  onChange={(e) => setSearchQuery(e.target.value)}
                />
                <span className="kbd-hint mono">Ctrl+K</span>
              </div>

              <button type="button" className="btn-native" onClick={() => setModal('scheduler')}>
                {Icons.calendar}
                <span>Scheduler</span>
              </button>
              <button type="button" className="btn-native" onClick={() => setModal('capture')}>
                {Icons.capture}
                <span>Test Capture</span>
              </button>
              <button type="button" className="btn-native" title="Settings (Ctrl+,)" onClick={() => setModal('prefs')}>
                {Icons.gear}
                <span>Settings</span>
              </button>
              <button
                type="button"
                className="btn-ghost"
                title="Toggle Light/Dark theme"
                aria-label="Toggle Light/Dark theme"
                onClick={() =>
                  setPrefs((p) => ({ ...p, theme: p.theme === 'light' ? 'dark' : 'light' }))
                }
              >
                {prefs.theme === 'light' ? Icons.moon : Icons.sun}
              </button>

              <div className="v-sep" />

              <div className="seg-group" title="Switch Adaptive Aspect Ratio Mode">
                <button type="button" className="seg-btn active" onClick={() => setViewportMode('desktop')}>
                  Full Desktop
                </button>
                <button type="button" className="seg-btn" onClick={() => setViewportMode('sidebar')}>
                  Snap Sidebar
                </button>
                <button type="button" className="seg-btn" onClick={() => setViewportMode('pill')}>
                  Floating Pill
                </button>
              </div>

              <button
                type="button"
                className="btn-ghost"
                title="Toggle Inspector"
                aria-label="Toggle Inspector"
                onClick={() => setInspectorOpen((v) => !v)}
              >
                {Icons.inspector}
              </button>
            </div>
          </header>

          <div className="workspace-main">
            {sidebarOpen && (
              <SidebarNav
                counts={counts}
                activeFilter={activeFilter}
                extensionConnected={prefs.wsFallback}
                onSelectFilter={setActiveFilter}
                onOpenSettings={() => setModal('prefs')}
              />
            )}

            <main className="center-pane">
              <div className="table-scroll">
                <table className="native-table">
                  <thead>
                    <tr>
                      <th onClick={() => handleSort('name')}>Name {sortArrow('name')}</th>
                      <th style={{ width: 76 }} onClick={() => handleSort('size')}>Size {sortArrow('size')}</th>
                      <th style={{ width: 166 }} onClick={() => handleSort('progress')}>Progress {sortArrow('progress')}</th>
                      <th style={{ width: 98 }} onClick={() => handleSort('speed')}>Speed {sortArrow('speed')}</th>
                      <th style={{ width: 56 }}>ETA</th>
                      <th style={{ width: 118 }} onClick={() => handleSort('status')}>Status {sortArrow('status')}</th>
                      <th style={{ width: 118, textAlign: 'right' }}>Actions</th>
                    </tr>
                  </thead>
                  <tbody>
                    {filtered.length === 0 ? (
                      <tr>
                        <td colSpan={7} style={{ textAlign: 'center', padding: '48px 12px' }} className="text-m">
                          <div data-testid="empty-state" style={{ display: 'inline-flex', flexDirection: 'column', alignItems: 'center', gap: 8 }}>
                            <span>No downloads match the current filter.</span>
                            <button
                              type="button"
                              className="btn-native"
                              onClick={() => {
                                setActiveFilter('all');
                                setSearchQuery('');
                              }}
                            >
                              Reset Filters
                            </button>
                          </div>
                        </td>
                      </tr>
                    ) : (
                      filtered.map((dl) => {
                        const isSelected = dl.id === selected?.id;
                        return (
                          <tr
                            key={dl.id}
                            className={isSelected ? 'selected' : ''}
                            data-row-id={dl.id}
                            onClick={(e) => {
                              if ((e.target as HTMLElement).closest('button')) return;
                              handleSelectRow(dl);
                            }}
                            onContextMenu={(e) => {
                              e.preventDefault();
                              setSelectedId(dl.id);
                              setCtxMenu({ taskId: dl.id, x: e.clientX, y: e.clientY });
                            }}
                          >
                            <td>
                              <div className="cell-name">
                                <span className="text-s" style={{ flexShrink: 0 }}>{<FileTypeIcon dl={dl} />}</span>
                                <span className="truncate text-p" style={{ fontWeight: 500 }} title={dl.name}>{dl.name}</span>
                              </div>
                            </td>
                            <td className="mono text-s">{formatSize(dl.sizeMB)}</td>
                            <td>
                              <div className="cell-progress">
                                <SegmentedBar progress={dl.progress} status={dl.status} blocks={24} />
                                <span className="mono pct-label">{dl.progress.toFixed(1)}%</span>
                              </div>
                            </td>
                            <td className={`mono ${dl.status === 'active' ? 'text-p' : 'text-m'}`} style={{ fontWeight: dl.status === 'active' ? 500 : 400 }}>
                              {dl.status === 'active' ? `${dl.speed.toFixed(1)} MB/s` : '—'}
                            </td>
                            <td className="mono text-s">{formatETA(dl)}</td>
                            <td>
                              {dl.status === 'active' && (
                                <span className="text-p">Active <span className="mono text-m">({dl.segments.length} seg)</span></span>
                              )}
                              {dl.status === 'inspecting' && <span className="badge-neutral">Inspecting ZIP</span>}
                              {dl.status === 'expired' && <span className="badge-warn">{Icons.alert} 403 Expired</span>}
                              {dl.status === 'blocked_html' && <span className="badge-error">{Icons.shield} HTML Guard</span>}
                              {dl.status === 'queued' && <span className="text-m">Queued (#1)</span>}
                              {dl.status === 'paused' && <span className="text-m">Paused</span>}
                              {dl.status === 'completed' && (
                                dl.verified ? <span className="badge-verified">{Icons.check} Verified</span> : <span className="text-s">Completed</span>
                              )}
                            </td>
                            <td style={{ textAlign: 'right' }}>
                              <div style={{ display: 'inline-flex', alignItems: 'center', justifyContent: 'flex-end', gap: 4 }}>
                                {dl.status === 'expired' ? (
                                  <button type="button" className="btn-native btn-warn-inline" onClick={() => handleRefreshExpired(dl.id)} title="1-Click Silent Link Refresh">
                                    {Icons.refresh} Refresh Link
                                  </button>
                                ) : dl.status === 'blocked_html' ? (
                                  <button type="button" className="btn-native btn-row-icon" style={{ fontSize: 11 }} onClick={() => handleRetryBlocked(dl.id)} title="Retry with wreq TLS profile">
                                    {Icons.refresh} Retry
                                  </button>
                                ) : dl.status === 'completed' ? (
                                  <>
                                    <button type="button" className="btn-ghost btn-row-icon" title="Show in Explorer" aria-label={`Show ${dl.name} in Explorer`} onClick={() => pushToast(`Revealed ${dl.savePath} in Explorer`)}>
                                      {Icons.folder}
                                    </button>
                                    <button type="button" className="btn-ghost btn-row-icon" title="Remove" aria-label={`Remove ${dl.name}`} onClick={() => handleRemove(dl.id)}>
                                      {Icons.trash}
                                    </button>
                                  </>
                                ) : (
                                  <>
                                    <button type="button" className="btn-ghost btn-row-icon" title={dl.status === 'active' ? 'Pause' : 'Resume'} aria-label={`${dl.status === 'active' ? 'Pause' : 'Resume'} ${dl.name}`} onClick={() => handleTogglePause(dl.id)}>
                                      {dl.status === 'active' ? Icons.pause : Icons.play}
                                    </button>
                                    <button type="button" className="btn-ghost btn-row-icon" title="Remove" aria-label={`Remove ${dl.name}`} onClick={() => handleRemove(dl.id)}>
                                      {Icons.trash}
                                    </button>
                                  </>
                                )}
                              </div>
                            </td>
                          </tr>
                        );
                      })
                    )}
                  </tbody>
                </table>
              </div>
            </main>

            {inspectorOpen && selected && (
              <InspectorPanel
                selected={selected}
                tab={inspectorTab}
                prefs={prefs}
                sparklineHistory={sparklineHistory}
                zipTree={zipTree}
                zipFilter={zipFilter}
                onTabChange={setInspectorTab}
                onClose={() => setInspectorOpen(false)}
                onZipFilterChange={setZipFilter}
                onToggleZipNode={(nodeId) => setZipTree((prev) => toggleZipNodeCheck(prev, nodeId))}
                onToggleZipExpand={(dirId) => setZipTree((prev) => toggleZipDirExpand(prev, dirId))}
                onDownloadSelectedZip={handleDownloadSelectedZip}
                onReverifyHash={(id) => {
                  const dl = downloads.find((x) => x.id === id);
                  setDownloads((prev) => verifyDownloadHash(prev, id));
                  if (dl) pushToast(`SHA-256 matched for ${dl.name}`, 'verified');
                }}
                onRefreshExpired={handleRefreshExpired}
                onCopyUrl={(url) => copyText(url, 'Download URL copied')}
              />
            )}
          </div>

          <footer className="bottom-statusbar mono">
            <div className="status-cluster">
              <span className="text-p" style={{ fontWeight: 600 }}>Total Speed: {totalSpeed.toFixed(1)} MB/s</span>
              <span className="text-m">·</span>
              <span>Engine: Native Rust ({prefs.asyncBackend})</span>
              <span className="text-m">·</span>
              <span>RAM: {ramUsage} MB</span>
              <span className="text-m">·</span>
              <span>CPU: {cpuUsage}%</span>
              <span className="text-m">·</span>
              <span>Ring Cache: {ringUsed}/{prefs.ringBufferMB} MB</span>
            </div>
            <div className="status-cluster">
              <span>{counts.active} active, {counts.queued} queued</span>
              <span className="text-m">·</span>
              <span style={{ display: 'inline-flex', alignItems: 'center', gap: 4, color: 'var(--sem-verified)' }}>
                {Icons.shield} Zero Telemetry
              </span>
            </div>
          </footer>
        </>
      )}

      <BandwidthPopover
        open={bwOpen}
        anchorRect={bwRect}
        bandwidthLimit={bandwidthLimit}
        onSelectPreset={(v) => {
          setBandwidthLimit(v);
          setBwOpen(false);
          pushToast(v === 0 ? 'Bandwidth limit removed' : `Global speed capped at ${v} MB/s`);
        }}
        onSlide={setBandwidthLimit}
      />

      <ContextMenu
        task={ctxTask}
        x={ctxMenu?.x ?? 0}
        y={ctxMenu?.y ?? 0}
        onClose={() => setCtxMenu(null)}
        onTogglePause={handleTogglePause}
        onInspectSegments={() => {
          setInspectorOpen(true);
          setInspectorTab('segments');
        }}
        onRefreshExpired={handleRefreshExpired}
        onCopyUrl={(url) => copyText(url, 'Download URL copied')}
        onVerifyHash={(id) => {
          const dl = downloads.find((x) => x.id === id);
          setDownloads((prev) => verifyDownloadHash(prev, id));
          if (dl) pushToast(`SHA-256 verified for ${dl.name}`, 'verified');
        }}
        onToggleQueue={(id) => {
          const dl = downloads.find((x) => x.id === id);
          setDownloads((prev) => toggleDownloadQueue(prev, id));
          if (dl) {
            pushToast(`Moved ${dl.name} to ${dl.queue === 'Night Queue' ? 'Default Queue' : 'Night Queue'}`);
          }
        }}
        onRemove={handleRemove}
      />

      <NewDownloadModal
        open={modal === 'new'}
        onClose={() => setModal('none')}
        onAdd={handleAddDownload}
      />

      <SchedulerModal
        open={modal === 'scheduler'}
        scheduler={scheduler}
        onClose={() => setModal('none')}
        onSave={(next) => {
          setScheduler(next);
          pushToast('Queue schedule updated');
        }}
      />

      <TestCaptureModal
        open={modal === 'capture'}
        holdKeyBypass={prefs.holdKeyBypass}
        onClose={() => setModal('none')}
        onMuteAndLetBrowser={(domain, mute) => {
          if (mute && !prefs.bypassDomains.includes(domain)) {
            setPrefs((p) => ({ ...p, bypassDomains: [...p.bypassDomains, domain] }));
          }
          pushToast('Handed back to browser');
        }}
        onAddCapture={(savePath, status) => {
          handleAddDownload({
            name: 'fedora-workstation-43-x86_64.iso',
            url: 'https://download.fedoraproject.org/pub/fedora/fedora-workstation-43-x86_64.iso',
            sizeMB: 2478,
            protocol: 'HTTP/3 (QUIC)',
            category: 'Disk Images',
            queue: status === 'queued' ? 'Night Queue' : 'Default Queue',
            savePath,
            status,
          });
        }}
      />

      <PreferencesModal
        open={modal === 'prefs'}
        prefs={prefs}
        bandwidthLimit={bandwidthLimit}
        onClose={() => setModal('none')}
        onChangePrefs={setPrefs}
        onChangeBandwidth={setBandwidthLimit}
        onCopyToken={(tok) => copyText(tok, 'MCP auth token copied')}
      />

      <ToastStack toasts={toasts} />
    </div>
  );
}

export default App;
