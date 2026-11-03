// Browser-only mock backend for UI work: open index.html?mock=1 via any static server.
// Must implement every backend method (a test enforces this).

const UI_DEFAULTS = { theme: 'dark', accent: '#7c8cff', colors: {}, nav: 'sidebar', tabs_order: [], tabs_hidden: [],
  density: 'comfortable', radius: 12, font: 'system', bg_image: '', bg_blur: 8, bg_dim: 45, reduced_motion: false, language: 'en' };

const config = {
  version: 1,
  ui: { ...UI_DEFAULTS },
  launcher: { minimize_on_launch: false, check_updates: true },
  downloads: { max_parallel: 8 },
  window: { width: 1180, height: 760 },
};
const tasks = [];
const ok = (data) => Promise.resolve({ ok: true, data });
const fail = (code, message) => Promise.resolve({ ok: false, error: { code, message, details: {} } });
const merge = (dst, src) => {
  for (const [k, v] of Object.entries(src)) {
    if (k !== 'colors' && v && typeof v === 'object' && !Array.isArray(v)) merge(dst[k] ??= {}, v); else dst[k] = v;
  }
};

export const mockApi = {
  app_info: () => ok({ name: 'VortexMC', version: '0.1.0-mock', platform: 'mock', python: 'n/a', data_dir: '/mock/VortexMC',
    configured: { microsoft_client_id: false, curseforge_api_key: false }, warnings: [] }),
  get_config: () => ok(structuredClone(config)),
  set_config: (patch) => { merge(config, patch); return ok(structuredClone(config)); },
  get_paths: () => ok({ data: '/mock', logs: '/mock/logs', instances: '/mock/instances', backups: '/mock/backups', cache: '/mock/cache', themes: '/mock/themes', config: '/mock/config.json' }),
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
  export_theme: (name) => ok({ name: `theme-${name}.json`, path: `/mock/themes/theme-${name}.json` }),
  import_theme: (text) => {
    let raw = null;
    try { raw = JSON.parse(text); } catch { /* reported below */ }
    if (raw?.format !== 'vortexmc-theme') return fail('validation', 'That file is not a VortexMC theme');
    const { theme, accent, colors = {}, density, radius, font } = raw;
    merge(config.ui, Object.fromEntries(Object.entries({ theme, accent, colors, density, radius, font }).filter(([, v]) => v !== undefined)));
    return ok(structuredClone(config));
  },
  set_background: (data) => { config.ui.bg_image = `data:image/png;base64,${data}`; return ok(structuredClone(config)); },
  clear_background: () => { config.ui.bg_image = ''; return ok(structuredClone(config)); },
  reset_appearance: () => { Object.assign(config.ui, UI_DEFAULTS); return ok(structuredClone(config)); },
};
