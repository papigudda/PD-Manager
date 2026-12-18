import {
  bridgeListTasks,
  bridgeShowMainWindow,
  type BridgeConfig,
  type DownloadSnapshot,
  loadPrefs,
  savePrefs,
} from './bridgeClient';
import { type ExtensionPrefs } from './headerCache';

let lastTasksKey = '';
let pointerDownInList = false;

function fmtSpeed(bps: number): string {
  return `${(bps / 1_048_576).toFixed(1)} MB/s`;
}

function renderTaskList(
  listEl: HTMLElement,
  tasks: DownloadSnapshot[],
) {
  if (pointerDownInList) return;
  if (tasks.length === 0) {
    if (lastTasksKey === '__empty__') return;
    lastTasksKey = '__empty__';
    listEl.innerHTML =
      '<div style="padding: 12px; color: #64748b; text-align: center">No downloads yet. Click any download link or paste a URL above.</div>';
    return;
  }

  const sorted = [...tasks].sort((a, b) => b.id.localeCompare(a.id)).slice(0, 12);
  const key = sorted
    .map((t) => `${t.id}:${t.status}:${t.downloaded_bytes}:${t.total_bytes}:${Math.round(t.speed_bps / 1024)}`)
    .join('|');
  if (key === lastTasksKey) return;
  lastTasksKey = key;

  listEl.innerHTML = '';
  for (const t of sorted) {
    const pct =
      t.total_bytes > 0
        ? Math.min(100, (t.downloaded_bytes / t.total_bytes) * 100)
        : t.status === 'completed'
          ? 100
          : 0;

    const item = document.createElement('div');
    item.className = 'task-item';
    item.innerHTML = `
      <div class="task-head">
        <span class="task-name" title="${t.filename}">${t.filename}</span>
        <span style="font-size: 10.5px; color: ${t.status === 'completed' ? '#15803d' : '#2563eb'}; font-weight: 600">${pct.toFixed(0)}%</span>
      </div>
      <div class="bar"><div class="bar-fill" style="width: ${pct.toFixed(1)}%; background: ${t.status === 'completed' ? '#15803d' : '#2563eb'}"></div></div>
      <div class="task-meta">
        <span>${t.status === 'downloading' ? fmtSpeed(t.speed_bps) : t.status}</span>
        <span>Open Popup ↗</span>
      </div>
    `;
    item.onclick = () => {
      chrome.runtime.sendMessage({ type: 'pd_open_task_popup', taskId: t.id }, () => {
        window.close();
      });
    };
    listEl.appendChild(item);
  }
}

async function init() {
  const statusEl = document.getElementById('bridge-status')!;
  const enabledEl = document.getElementById('ext-enabled') as HTMLInputElement;
  const holdEl = document.getElementById('ext-hold') as HTMLSelectElement;
  const tokenEl = document.getElementById('ext-token') as HTMLInputElement;
  const saveBtn = document.getElementById('ext-save') as HTMLButtonElement;
  const openMainBtn = document.getElementById('open-main-btn') as HTMLButtonElement;
  const quickUrlEl = document.getElementById('quick-url') as HTMLInputElement;
  const quickCapBtn = document.getElementById('quick-capture') as HTMLButtonElement;
  const taskListEl = document.getElementById('task-list')!;
  taskListEl.addEventListener('pointerdown', () => {
    pointerDownInList = true;
  });
  window.addEventListener('pointerup', () => {
    pointerDownInList = false;
  });
  window.addEventListener('pointercancel', () => {
    pointerDownInList = false;
  });

  let prefs = await loadPrefs();
  enabledEl.checked = prefs.enabled;
  holdEl.value = prefs.holdKeyBypass;
  tokenEl.value = prefs.bridgeToken;

  let activeCfg: BridgeConfig | null = null;

  const refreshBridge = () => {
    chrome.runtime.sendMessage({ type: 'pd_ensure_bridge' }, async (res) => {
      if (res?.ok && res.config) {
        activeCfg = res.config as BridgeConfig;
        tokenEl.value = activeCfg.token;
        statusEl.textContent = 'Connected';
        statusEl.className = 'badge ok';
        try {
          const tasks = await bridgeListTasks(activeCfg);
          renderTaskList(taskListEl, tasks);
        } catch {
          // ignore
        }
      } else {
        activeCfg = null;
        statusEl.textContent = 'Offline';
        statusEl.className = 'badge off';
        taskListEl.innerHTML =
          '<div style="padding: 12px; color: #b91c1c; text-align: center">Start PD Manager app or run Register Chrome Host in Settings.</div>';
      }
    });
  };

  enabledEl.onchange = async () => {
    prefs = { ...prefs, enabled: enabledEl.checked };
    await savePrefs(prefs);
  };

  holdEl.onchange = async () => {
    prefs = { ...prefs, holdKeyBypass: holdEl.value as ExtensionPrefs['holdKeyBypass'] };
    await savePrefs(prefs);
  };

  saveBtn.onclick = async () => {
    prefs = { ...prefs, bridgeToken: tokenEl.value.trim() };
    await savePrefs(prefs);
    refreshBridge();
  };

  openMainBtn.onclick = async () => {
    if (!activeCfg) {
      refreshBridge();
      return;
    }
    try {
      await bridgeShowMainWindow(activeCfg);
      window.close();
    } catch {
      refreshBridge();
    }
  };

  quickCapBtn.onclick = () => {
    const raw = quickUrlEl.value.trim();
    if (!/^https?:\/\//i.test(raw)) {
      quickUrlEl.focus();
      return;
    }
    chrome.runtime.sendMessage({ type: 'pd_open_capture_url', url: raw }, () => {
      window.close();
    });
  };

  refreshBridge();
  setInterval(() => {
    if (activeCfg) {
      void bridgeListTasks(activeCfg)
        .then((tasks) => renderTaskList(taskListEl, tasks))
        .catch(() => {});
    }
  }, 600);
}

void init();
