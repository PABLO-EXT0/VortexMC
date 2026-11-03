// Browser-only mock backend for UI work: open index.html?mock=1 via any static server.
// Must implement every backend method (a test enforces this).

const config = {
  version: 1,
  ui: { theme: 'dark', accent: '#7c8cff', nav: 'sidebar', density: 'comfortable', reduced_motion: false, language: 'en' },
  launcher: { minimize_on_launch: false, check_updates: true },
  downloads: { max_parallel: 8 },
  window: { width: 1180, height: 760 },
};
const tasks = [];
const ok = (data) => Promise.resolve({ ok: true, data });
const merge = (dst, src) => {
  for (const [k, v] of Object.entries(src)) {
    if (v && typeof v === 'object' && !Array.isArray(v)) merge(dst[k] ??= {}, v); else dst[k] = v;
  }
};

export const mockApi = {
  app_info: () => ok({ name: 'VortexMC', version: '0.1.0-mock', platform: 'mock', python: 'n/a', data_dir: '/mock/VortexMC',
    configured: { microsoft_client_id: false, curseforge_api_key: false }, warnings: [] }),
  get_config: () => ok(structuredClone(config)),
  set_config: (patch) => { merge(config, patch); return ok(structuredClone(config)); },
  get_paths: () => ok({ data: '/mock', logs: '/mock/logs', instances: '/mock/instances', backups: '/mock/backups', cache: '/mock/cache', config: '/mock/config.json' }),
  open_folder: (which) => ok(`/mock/${which}`),
  get_log_tail: () => ok(['(mock) log line 1', '(mock) log line 2']),
  list_tasks: () => ok(structuredClone(tasks)),
  start_demo_task: (seconds = 3) => {
    const t = { id: String(Date.now()), name: `Demo task (${seconds}s)`, state: 'running', progress: 0, message: '', error: null, cancellable: true, started: Date.now() / 1000, finished: null };
    tasks.push(t);
    let i = 0;
    const timer = setInterval(() => {
      i += 1; t.progress = i / (seconds * 10); t.message = `Step ${i} of ${seconds * 10}`;
      if (i >= seconds * 10 || t.state === 'cancelled') { if (t.state === 'running') t.state = 'done'; t.finished = Date.now() / 1000; clearInterval(timer); }
      window.__vx_emit('task', { ...t });
    }, 100);
    return ok({ ...t });
  },
  cancel_task: (id) => { const t = tasks.find((x) => x.id === id); if (t?.state === 'running') t.state = 'cancelled'; return ok(Boolean(t)); },
  report_ui_error: () => ok(true),
};
