// Browser-only mock backend for UI work: open index.html?mock=1 via any static server.
// Must implement every backend method (a test enforces this).
import { mockMods } from './mock_mods.js';
import { mockModpacks } from './mock_modpacks.js';
import { mockHealth } from './mock_health.js';
import { mockPerf } from './mock_perf.js';
import { mockHorizon } from './mock_horizon.js';
import { mockShots } from './mock_shots.js';
import { mockPlay } from './mock_play.js';
import { mockApp } from './mock_app.js';
import { mockSecurity, mockRisks } from './mock_security.js'; import { mockImport } from './mock_import.js';
import { mockFeel } from './mock_feel.js'; import { loginDev, mockLogin } from './mock_login.js'; import { mockElyby } from './mock_elyby.js';
import { mockPacks } from './mock_packs.js';
import { mockWorldMove } from './mock_worldmove.js';
import { mockHome } from './mock_home.js';
import { mockHomeMedia } from './mock_home_media.js';
import { mockHero, mockLocalSkins, seedData } from './mock_hero.js'; import { mockSkins } from './mock_skins.js';
import { APPEARANCE_DEFAULTS, lookQuery, mockAppearance } from './mock_appearance.js';
import { mockCategories, mockInstalled, mockPlan, mockRecord, mockSearch, mockVersions, mockWorlds } from './mock_content.js';

const UI_DEFAULTS = { theme: 'dark', accent: '#f7a830', colors: {}, nav: 'sidebar', nav_compact: false, title_bar: false, palette_recent: [], instances_view: 'grid', instances_sort: 'recent', tabs_order: [], tabs_hidden: [],
  density: 'comfortable', radius: 12, font: 'onest', bg_image: '', bg_blur: 8, bg_dim: 45, glass_intensity: 60, reduced_transparency: false, reduced_motion: false, motion_mode: 'animated', language: 'en',
  splash: true, lite: false, hero: true, hero_skin: true, sound: false, sound_volume: 40, pointer_effects: true, follow_system_motion: true, layout: 'vortex', ...APPEARANCE_DEFAULTS };

// Mock only: ?theme=glass-dark&glass=40&transparency=reduced start from that appearance (previews, screenshots).
const q = new URLSearchParams(location.search);
const queryUi = {
  ...(q.get('theme') && { theme: q.get('theme'), theme_id: q.get('theme'), preset_id: '' }),
  ...lookQuery(q),
  ...(q.get('glass') && { glass_intensity: Number(q.get('glass')) }),
  ...(q.get('transparency') && { reduced_transparency: q.get('transparency') === 'reduced' }),
  // Home hero switches: &lite=1 &hero=0 &skin=0 &sound=1 (previews, tests)
  ...(q.get('motion') && { reduced_motion: q.get('motion') === 'reduced' }),
  ...(q.get('lite') && { lite: q.get('lite') === '1' }), ...(q.get('hero') && { hero: q.get('hero') === '1' }),
  ...(q.get('skin') && { hero_skin: q.get('skin') === '1' }),
  ...(q.get('nav') && { nav: q.get('nav') }), ...(q.get('rail') && { nav_compact: q.get('rail') === 'compact' }), ...(q.get('titlebar') && { title_bar: q.get('titlebar') === '1' }),
  ...(q.get('sound') && { sound: q.get('sound') === '1' }), ...(q.get('fx') && { pointer_effects: q.get('fx') === '1' }), ...(q.get('layout') && { layout: q.get('layout') }),
};

const config = {
  version: 6,
  ui: { ...UI_DEFAULTS, ...queryUi },
  launcher: { minimize_on_launch: false, check_updates: true, tray: false, close_to_tray: false, discord_rpc: false, discord_detail: 'minimal', start_on: 'last', prefetch: true },
  downloads: { max_parallel: 8, resume: 'ask' },
  trash: { keep_days: 7, max_mb: 2048 },
  world_trash: { keep_days: 7, max_gb: 50 },
  session: { route: '', scroll: 0, instance: '', tab: '', query: '', filters: {} },
  window: { width: 1180, height: 760 },
};
const tasks = [];
let maximized = false;
const versions = { latest: { release: '26.3', snapshot: '26.4-snapshot-7' }, stale: false, versions: [
  { id: '26.4-snapshot-7', type: 'snapshot', released: '2026-11-03T13:08:56+00:00' },
  { id: '26.3', type: 'release', released: '2026-09-01T00:00:00+00:00' },
  { id: '1.21.11', type: 'release', released: '2025-12-09T00:00:00+00:00' },
  { id: '1.12.2', type: 'release', released: '2017-09-18T00:00:00+00:00' },
  { id: 'b1.7.3', type: 'old_beta', released: '2011-07-08T00:00:00+00:00' },
] };
const seeded = seedData();
const instances = [...seeded.instances];
// &seed=many: most of a shelf is healthy, so the marks on the page mean something.
const healthMods = (i) => (q.get('seed') === 'many' && !['seed-4', 'seed-7'].includes(i.id) ? [] : mockMods.raw(i));
const loaderBuilds = (loader) => (loader === 'forge'
  ? [{ version: '52.0.40', stable: true, recommended: true }, { version: '52.0.2', stable: true, recommended: false }]
  : [{ version: '0.17.0-beta.1', stable: false, recommended: false }, { version: '0.16.9', stable: true, recommended: true }]);
const consoles = {};
let accounts = { accounts: seeded.account ? [seeded.account] : [], active: seeded.account?.id ?? null };
const accountsView = () => ({ ...structuredClone(accounts), token_store: loginDev.memory ? 'memory' : 'keychain', token_unsaved: '' });
const publishAccounts = () => { window.__vx_emit('accounts', accountsView()); return ok(accountsView()); };
const capes = [{ id: 'cape1', alias: 'Mock cape', active: false, image: null }];
let skinData = null;
// An original test pattern: flat colours per body part, so wrong faces are easy to spot.
async function mockSkin() {
  if (skinData) return skinData;
  const c = new OffscreenCanvas(64, 64);
  const g = c.getContext('2d');
  const paint = (x, y, w, t, color) => { g.fillStyle = color; g.fillRect(x, y, w, t); };
  paint(0, 0, 32, 16, '#c98f5e'); paint(8, 8, 8, 8, '#e0b080');
  paint(9, 11, 2, 2, '#1d2f6f'); paint(13, 11, 2, 2, '#1d2f6f');
  paint(16, 16, 24, 16, '#3a7bd5'); paint(40, 16, 16, 16, '#d5533a'); paint(0, 16, 16, 16, '#2e8b57');
  paint(32, 48, 16, 16, '#d59f3a'); paint(16, 48, 16, 16, '#7a3ad5');
  const blob = await c.convertToBlob({ type: 'image/png' });
  const bytes = new Uint8Array(await blob.arrayBuffer());
  return btoa(String.fromCharCode(...bytes));
}
const java = [{ id: 'temurin-21-x64', path: '/mock/runtimes/temurin-21-x64/bin/java', major: 21, version: '21.0.13', arch: 'x64', vendor: 'Eclipse Adoptium', managed: true },
  { id: '/usr/bin/java', path: '/usr/bin/java', major: 17, version: '17.0.9', arch: 'x64', vendor: 'Ubuntu', managed: false }];
const horizon = { step: 'install', builds: [], server: { configured: false, phase: 'stopped' } };
const hasOwner = () => !loginDev.gate || accounts.accounts.some((a) => a.owner);
const horizonStatus = () => ({ owner: hasOwner(), supported: true, step: horizon.step, minecraft: horizon.builds.length ? '26.3' : null, builds: structuredClone(horizon.builds) });
const mockTask = (name, done) => mockApi.start_demo_task(1).then((r) => {
  const t = tasks.find((x) => x.id === r.data.id);
  t.name = name; r.data.name = name;
  setTimeout(() => { t.public = done() ?? null; }, 800);  // before the task reports finished, which is what the pages wait for
  return r;
});
const findInstance = (id) => instances.find((i) => i.id === id);
const setGame = (id, state, code = null) => {
  const i = findInstance(id); if (i) i.state = state;
  window.__vx_emit('game', { instance_id: id, state, exit_code: code, task_id: null, pid: null, started: state === 'running' ? Date.now() / 1000 : null });
};
const consoleLine = (id, level, text) => {
  const list = consoles[id] ??= [];
  const entry = { seq: list.length + 1, level, text };
  list.push(entry);
  window.__vx_emit('console', { instance_id: id, lines: [entry] });
};
const ok = (data) => Promise.resolve({ ok: true, data });
const fail = (code, message, details = {}) => Promise.resolve({ ok: false, error: { code, message, details } });
const merge = (dst, src) => {
  for (const [k, v] of Object.entries(src)) {
    // colors, prismlayout, instance_presets and page_accents are one value each to the backend (core/config.py _merge: a rule, not a section), so they are replaced whole.
    if (!['colors', 'prismlayout', 'instance_presets', 'page_accents'].includes(k) && v && typeof v === 'object' && !Array.isArray(v)) merge(dst[k] ??= {}, v); else dst[k] = v;
  }
};

let mp = null;   // built on first use, after mockApi exists
let pl = null;
let ap = null;
let hm = null;
const app = () => (ap ??= mockApp({ ok, mockTask, config }));
const home = () => (hm ??= mockHome({ ok }));
let sc = null;
const security = () => (sc ??= mockSecurity({ ok, fail, mockTask, find: findInstance, setGame, consoleLine, api: mockApi }));
let hr = null;
const hero = () => (hr ??= mockHero({ ok, fail, findInstance, setGame, consoleLine }));
let ls = null;
const localSkins = () => (ls ??= mockLocalSkins({ ok, fail, account: (id) => accounts.accounts.find((a) => a.id === id), publish: () => publishAccounts() }));
const msVariant = (id, variant) => { accounts.accounts.find((a) => a.id === id).variant = variant; return mockApi.get_skin_profile(id); };
const msReset = (id) => { skinData = null; return mockApi.get_skin_profile(id); };
const isOffline = (id) => accounts.accounts.find((a) => a.id === id)?.type === 'offline';
let fl = null;
const feel = () => (fl ??= mockFeel({ ok, fail, mockTask, find: findInstance }));
const play = () => (pl ??= mockPlay({ ok, fail, mockTask, find: findInstance }));
const packs = () => (mp ??= mockModpacks({ ok, fail, mockTask, api: mockApi, mockMods, find: findInstance }));

export const mockApi = Object.assign({
  get_security_status: () => security().get_security_status(),
  clear_caches: () => security().clear_caches(),
  clear_stored_tokens: () => security().clear_stored_tokens(),
  preview_diagnostics: () => security().preview_diagnostics(),
  save_diagnostics: (handle) => security().save_diagnostics(handle),
  list_audit_log: (limit) => security().list_audit_log(limit),
  clear_audit_log: () => security().clear_audit_log(),
  launch_safe_mode: (id) => security().launch_safe_mode(id),
  verify_instance_files: (id) => security().verify_instance_files(id),
  get_verify_report: (id) => security().get_verify_report(id),
  pick_instance_zip: () => security().pick_instance_zip(),
  review_instance_import: (handle) => security().review_instance_import(handle),
  install_instance_import: (handle, options) => security().install_instance_import(handle, options),
  get_onboarding: () => home().get_onboarding(),
  set_onboarding_step: (step) => home().set_onboarding_step(step),
  finish_onboarding: (skipped) => home().finish_onboarding(skipped),
  restart_onboarding: () => home().restart_onboarding(),
  get_data_folder: () => home().get_data_folder(),
  choose_data_folder: () => home().choose_data_folder(),
  reset_data_folder: () => home().reset_data_folder(),
  restart_app: () => home().restart_app(),
  list_notifications: () => home().list_notifications(),
  mark_notification_read: (id) => home().mark_notification_read(id),
  mark_all_notifications_read: () => home().mark_all_notifications_read(),
  dismiss_notification: (id) => home().dismiss_notification(id),
  clear_notifications: () => home().clear_notifications(),
  list_home_servers: () => hero().list_home_servers(),
  add_home_server: (name, address) => hero().add_home_server(name, address),
  remove_home_server: (id) => hero().remove_home_server(id),
  ping_home_servers: () => hero().ping_home_servers(),
  report_startup: (marks) => hero().report_startup(marks),
  get_integrations: () => app().get_integrations(),
  check_for_updates: () => app().check_for_updates(),
  install_update: () => app().install_update(),
  quit_app: () => app().quit_app(),
  app_info: () => ok({ name: 'VortexMC', version: '0.1.0-mock', platform: 'mock', python: 'n/a', data_dir: '/mock/VortexMC',
    configured: { microsoft_client_id: loginDev.flag !== 'unconfigured', curseforge_api_key: false }, features: { microsoft_login: loginDev.flag !== 'off', owner_gate: loginDev.gate && !location.search.includes('msa') }, warnings: [] }),
  window_action: (action) => { if (action === 'maximize') maximized = !maximized; return ok({ maximized }); },
  window_resize: () => ok(true),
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
  list_versions: () => ok(structuredClone(versions)),
  list_instances: () => ok({ instances: structuredClone(instances), broken: [] }),
  get_instance: (id) => (findInstance(id) ? ok(structuredClone(findInstance(id))) : fail('not_found', 'That instance no longer exists')),
  create_instance: ({ type = 'vanilla', name, mc_version = '26.3', memory_mb = 4096, loader = '', loader_version = '', channel = 'nightly' }) => {
    const i = { id: `mock-${Date.now()}`, name: name || (type === 'horizon' ? 'Horizon' : mc_version), type, horizon_build: '', horizon_channel: channel, horizon_subtitle: channel === 'native' ? '' : 'Nightly 2026-11-04 · 6475f62', mc_version, created: Date.now() / 1000, last_played: null, playtime_s: 0, memory_mb, width: 0, height: 0, java_path: '', jvm_args: '', loader, loader_version: loader_version || (loader ? loaderBuilds(loader)[0].version : ''), state: 'idle' };
    instances.push(i);
    return ok(structuredClone(i));
  },
  list_loader_games: (loader) => (['fabric', 'quilt', 'forge', 'neoforge'].includes(loader)
    ? ok({ versions: versions.versions.filter((v) => v.type !== 'old_beta').map((v) => v.id), stale: false }) : fail('validation', `Unknown loader: ${loader}`)),
  list_loader_versions: (loader, mc) => (mc === '26.4-snapshot-7' && loader === 'forge'
    ? ok({ versions: [], stale: false }) : ok({ versions: loaderBuilds(loader), stale: false })),
  set_instance_loader: (id, loader = '', version = '') => {
    const i = findInstance(id);
    if (i.state === 'preparing' || i.state === 'running') return fail('validation', 'Stop the game first');
    const build = loader ? (version || loaderBuilds(loader).find((b) => b.recommended).version) : '';
    return mockTask(loader ? `Installing ${loader} for ${i.name}` : `Removing the loader from ${i.name}`, () => { i.loader = loader === 'vanilla' ? '' : loader; i.loader_version = build; });
  },
  get_performance: (id) => { const i = findInstance(id); return !i ? fail('not_found', 'That instance no longer exists') : i.type === 'horizon' ? fail('validation', 'Horizon is a native game: it has no Java heap or JVM arguments to tune.') : ok(mockPerf.view(i)); },
  apply_jvm_preset: (id, preset) => { const i = findInstance(id); if (!i) return fail('not_found', 'That instance no longer exists'); if (i.state === 'preparing' || i.state === 'running') return fail('validation', 'Stop the game first'); return ok(mockPerf.preset(i, preset)); },
  fast_mode_catalog: (mc, id = '') => (location.search.includes('offline') ? fail('network', 'Could not reach Modrinth to look up the performance mods. Check the connection and try again.') : ok(mockPerf.catalog(mc, findInstance(id)))),
  install_fast_mods: (id, slugs = null) => { const i = findInstance(id); if (i.loader !== 'fabric') return fail('validation', 'Performance mods are for Fabric instances. Switch this instance to Fabric first.'); return mockTask(`Adding performance mods to ${i.name}`, () => mockPerf.add(i, slugs)); },
  create_fast_instance: async ({ name, mc_version, mods = null, tune = true }) => {
    const made = (await mockApi.create_instance({ name: name || `${mc_version} Fast`, mc_version, loader: 'fabric' })).data;
    const i = findInstance(made.id);
    if (tune) { const v = mockPerf.catalog(mc_version, i); i.memory_mb = v.memory_mb; mockPerf.preset(i, v.jvm_preset); }
    const task = await mockApi.install_fast_mods(i.id, mods);
    return ok({ instance: structuredClone(i), task: task.data });
  },
  list_worlds: (id) => play().worlds(id),
  open_world_folder: () => ok('World'),
  backup_world: (id, world) => play().backupWorld(id, world),
  backup_instance: (id) => play().backupInstance(id),
  list_backups: (id) => play().backups(id),
  restore_backup: (id, bid) => play().restore(id, bid),
  delete_backup: (id, bid) => play().deleteBackup(id, bid),
  open_backups_folder: () => ok('backups'),
  open_screenshots_folder: () => ok('screenshots'),
  list_servers: (id) => play().servers(id),
  add_server: (id, name, address) => play().mutate(id, (l) => { if (!String(name).trim()) throw new Error('Give the server a name of up to 64 characters'); l.push({ name: String(name).trim(), address: play().address(address), hidden: false, icon: '' }); }),
  update_server: (id, index, name, address) => play().mutate(id, (l) => { if (!l[index]) throw new Error('That server is no longer in the list'); Object.assign(l[index], { name: String(name).trim(), address: play().address(address) }); }),
  remove_server: (id, index) => play().mutate(id, (l) => { if (!l[index]) throw new Error('That server is no longer in the list'); l.splice(index, 1); }),
  ping_servers: (id, indices = null) => play().ping(id, indices),
  search_content: (p) => ok(mockSearch(p)),
  list_content_categories: () => ok(mockCategories()),
  list_content_versions: (source, id, kind, mc, loader) => ok(mockVersions(source, id, mc, loader)),
  plan_content_install: (id, source, pid, kind, versionId = '', world = '') => { try { return ok(mockPlan(findInstance(id), source, pid, kind, versionId, world)); } catch (e) { return fail('validation', e.message); } },
  install_content: (id, source, pid, kind, versionId = '', world = '', force = false) => {
    const plan = mockPlan(findInstance(id), source, pid, kind, versionId, world);
    if (plan.problems.some((p) => p.level === 'warning') && !force) return fail('validation', 'This install needs your confirmation first.');
    return mockTask(`Adding to ${findInstance(id).name}`, () => mockRecord(findInstance(id), plan));
  },
  list_installed_content: (id) => ok(structuredClone(mockInstalled(id))),
  list_instance_worlds: () => ok(mockWorlds()),
  open_content_page: (url, confirmed = false) => {
    if (/^https:\/\/(www\.)?(modrinth|curseforge)\.com\//.test(url)) return ok(true);
    const host = /^https:\/\/([a-z0-9.-]+\.[a-z]+)(\/|$)/i.exec(url)?.[1];
    if (!host) return fail('validation', 'Only https addresses can be opened from here');
    return confirmed ? ok(true) : fail('confirm_required', `This opens ${host} in your browser, a site VortexMC does not know.`, { host });
  },
  check_health: (id) => { const i = findInstance(id); return i ? ok(mockHealth.report(i, healthMods(i))) : fail('not_found', 'Instance not found'); },
  health_summaries: (ids) => ok(Object.fromEntries(ids.map((id) => [id, findInstance(id) ? mockHealth.report(findInstance(id), healthMods(findInstance(id))).summary : null]))),
  fix_health_issue: (id, finding, n) => {
    try {
      const i = findInstance(id);
      const res = mockHealth.fix(i, mockMods.raw(i), finding, n, mockMods);
      if (res.task) return mockTask('Repairing game files', () => {}).then((t) => ok({ message: res.message, undo: null, task: t.data, recheck: true }));
      return ok({ message: res.message, undo: res.undo && { ...res.undo }, task: null, recheck: true });
    } catch (e) { return fail('validation', e.message); }
  },
  ignore_health_issue: (id, finding, reason) => { try { const i = findInstance(id); return ok(mockHealth.ignore(i, mockMods.raw(i), finding, reason)); } catch (e) { return fail('validation', e.message); } },
  unignore_health_issue: (id, finding) => { const i = findInstance(id); return ok(mockHealth.unignore(i, mockMods.raw(i), finding)); },
  repair_instance: () => mockTask('Repairing game files', () => {}),
  reinstall_loader: () => mockTask('Reinstalling the loader', () => {}),
  reset_instance_config: () => ok({ backup: 'config-reset-mock.zip', name: 'Mock' }),
  restore_instance_config: () => ok({ name: 'Mock' }),
  list_mods: (id) => { try { return ok(mockMods.list(findInstance(id))); } catch (e) { return fail('validation', e.message); } },
  set_mod_enabled: (id, path, on) => { try { return ok(mockMods.toggle(findInstance(id), path, on)); } catch (e) { return fail('not_found', e.message); } },
  remove_mod: (id, path) => { try { return ok(mockMods.remove(findInstance(id), path)); } catch (e) { return fail('not_found', e.message); } },
  undo_mod_change: (id, change) => { try { return ok(mockMods.undo(findInstance(id), change)); } catch (e) { return fail('not_found', e.message); } },
  check_mod_updates: (id) => ok(mockMods.check(findInstance(id))),
  update_mods: (id, paths = []) => mockTask('Updating mods', () => mockMods.update(findInstance(id), paths)),
  switch_mod_version: (id, path, versionId) => mockTask('Changing version', () => mockMods.switch(findInstance(id), path, versionId)),
  pick_modpack_file: () => packs().pick(),
  fetch_modpack: (source, projectId, versionId) => packs().fetch(source, projectId, versionId),
  review_modpack: (handle) => packs().review(handle),
  discard_modpack: (handle) => packs().discard(handle),
  install_modpack: (handle, options) => packs().install(handle, options),
  get_modpack_info: (id) => packs().info(id),
  check_modpack_update: (id) => packs().check(id),
  update_modpack: (id, versionId) => packs().update(id, versionId),
  preview_modpack_export: (id, options) => packs().preview(id, options),
  export_modpack: (id, options) => packs().export(id, options),
  update_instance: (id, patch, confirmed = false) => {
    const i = findInstance(id);
    const risks = mockRisks(i, patch);
    if (risks.length && !confirmed) return fail('confirm_required', 'This change needs your confirmation first.', { risks });
    Object.assign(i, patch);
    return ok(structuredClone(i));
  },
  set_instance_icon: (id, key) => { const i = findInstance(id); i.icon = key; return ok(structuredClone(i)); },
  upload_instance_icon: (id, data) => { const i = findInstance(id); i.icon = 'custom'; i.icon_data = `data:image/png;base64,${data}`; return ok(structuredClone(i)); },
  delete_instance: (id, mode = 'trash') => { instances.splice(instances.findIndex((i) => i.id === id), 1); return ok({ mode, trash_id: '' }); },
  instance_delete_info: (id) => feel().instance_delete_info(id),
  list_downloads: () => feel().list_downloads(),
  resume_downloads: (g) => feel().resume_downloads(g),
  pause_download: (t) => feel().pause_download(t),
  dismiss_downloads: (g) => feel().dismiss_downloads(g),
  list_trash: () => feel().list_trash(),
  get_storage_usage: () => feel().get_storage_usage(),
  restore_trash: (id, c) => feel().restore_trash(id, c),
  purge_trash: (id) => feel().purge_trash(id),
  empty_trash: () => feel().empty_trash(),
  prefetch: (k, r) => feel().prefetch(k, r),
  cancel_prefetch: (k, r) => feel().cancel_prefetch(k, r),
  save_session: (s) => feel().save_session(s),
  open_instance_folder: (id) => ok(`/mock/instances/${id}/minecraft`),
  launch_instance: (id, confirmed = false, quick = null) => {
    if (!accounts.active) return fail('no_account', 'Add a player profile on the Accounts page first');
    if (findInstance(id)?.type === 'horizon' && horizon.step !== 'ready') return fail('horizon_setup', 'Install Horizon on the Horizon page first');
    const health = findInstance(id)?.type === 'horizon' ? null : mockHealth.report(findInstance(id), healthMods(findInstance(id))).summary;
    if (health?.worst === 'red' && !confirmed) {
      const found = mockHealth.report(findInstance(id), mockMods.raw(findInstance(id))).findings.filter((f) => f.severity === 'red');
      return Promise.resolve({ ok: false, error: { code: 'launch_blocked', message: `${found.length} problems will probably stop the game from starting`,
        details: { total: found.length, findings: found.slice(0, 6).map((f) => ({ id: f.id, title: f.title, detail: f.detail, evidence: f.evidence })) } } });
    }
    consoles[id] = [];
    window.__vxLastQuick = quick;
    consoleLine(id, 'INFO', quick ? `[VortexMC] Preparing (mock), quick play: ${JSON.stringify(quick)}` : '[VortexMC] Preparing (mock)');
    if (new URLSearchParams(location.search).get('steps') !== '0') hero().launchSteps(id);
    else {
      setGame(id, 'preparing');
      setTimeout(() => {
        setGame(id, 'running');
        consoleLine(id, 'INFO', '[Render thread/INFO] Setting user: mock');
        consoleLine(id, 'WARN', '[Render thread/WARN] A mock warning');
        consoleLine(id, 'ERROR', '[Render thread/ERROR] A mock error');
      }, 500);
    }
    return ok({ instance_id: id, state: 'preparing', exit_code: null, task_id: null, pid: null, health });
  },
  stop_instance: (id) => { consoleLine(id, 'INFO', '[VortexMC] Game exited with code 0'); setGame(id, 'stopped', 0); return ok(true); },
  get_console: (id, after = 0) => ok((consoles[id] ?? []).filter((l) => l.seq > after)),
  export_console: (id) => ok(`/mock/instances/${id}/minecraft/logs/vortexmc-console.log`),
  list_accounts: () => ok(accountsView()),
  add_offline_account: (name) => {
    if (!/^[A-Za-z0-9_]{3,16}$/.test(name)) return fail('validation', 'Player names are 3 to 16 letters, digits or underscores');
    const a = { id: String(Date.now()), type: 'offline', name, uuid: '0'.repeat(32) };
    accounts.accounts.push(a); accounts.active ??= a.id;
    return publishAccounts();
  },
  remove_account: (id) => {
    accounts.accounts = accounts.accounts.filter((a) => a.id !== id);
    if (accounts.active === id) accounts.active = accounts.accounts[0]?.id ?? null;
    return publishAccounts();
  },
  set_active_account: (id) => { accounts.active = id; return publishAccounts(); },
  ...mockLogin(accounts, publishAccounts, ok, () => { const task = { id: `login-${Date.now()}`, name: 'Signing in', state: 'running', progress: null, message: 'Waiting for you to finish in the browser', error: null, cancellable: true, started: Date.now() / 1000, finished: null }; tasks.push(task); window.__vx_emit('task', { ...task }); return task; }),
  ...mockElyby(accounts, publishAccounts, ok, fail),
  open_microsoft_login: () => ok(true),
  get_account_skin: async (id) => (isOffline(id) ? localSkins().head(id) : accounts.accounts.find((a) => a.id === id)?.skin_url ? ok({ data: await mockSkin(), variant: 'classic' }) : ok(null)),
  get_skin_profile: async (id) => {
    if (isOffline(id)) return localSkins().profile(id);
    const a = accounts.accounts.find((x) => x.id === id);
    if (a?.type === 'elyby') return ok(mockApi.elyProfile(a, await mockSkin()));
    if (a?.type !== 'microsoft') return fail('validation', 'Skins need a Microsoft account');
    return ok({ name: a.name, skin: await mockSkin(), variant: a.variant, capes: structuredClone(capes), stale: false });
  },
  upload_skin: (id, data, variant) => (isOffline(id) ? localSkins().upload(id, data, variant) : (skinData = data, mockApi.set_skin_variant(id, variant))),
  set_skin_variant: (id, variant) => (isOffline(id) ? localSkins().setVariant(id, variant) : msVariant(id, variant)),
  reset_skin: (id) => (isOffline(id) ? localSkins().reset(id) : msReset(id)),
  set_cape: (id, capeId) => { for (const c of capes) c.active = c.id === capeId; return mockApi.get_skin_profile(id); },
  list_java: () => ok(structuredClone(java)),
  install_java: (major) => mockApi.start_demo_task(2).then((r) => { r.data.name = `Installing Java ${major}`; return r; }),
  remove_java: (id) => { java.splice(java.findIndex((j) => j.id === id), 1); return ok(true); },
  horizon_status: () => ok(horizonStatus()),
  horizon_check_update: () => ok({ id: 'nightly-2026-11-03-mock', title: 'Nightly 2026-11-03 · mock', installed: horizon.builds.length > 0 }),
  horizon_install: () => (!hasOwner() ? fail('owner_required', 'Sign in with a Microsoft account that owns Minecraft: Java Edition to use Horizon.') : mockTask('Installing Horizon', () => {
    horizon.builds = [{ id: 'nightly-2026-11-03-mock', title: 'Nightly 2026-11-03 · mock', horizon: '0.0.0', minecraft: '26.3', launch_api: '0.1.0', prepared: true }];
    horizon.step = 'ready';
  })),
  horizon_remove_build: (id) => { horizon.builds = horizon.builds.filter((b) => b.id !== id); if (!horizon.builds.length) horizon.step = 'install'; return ok(true); },
  horizon_prepare: () => (!hasOwner() ? fail('owner_required', 'Sign in with a Microsoft account that owns Minecraft: Java Edition to use Horizon.') : mockTask('Preparing Horizon', () => {})),
  horizon_mods: () => ok(['example.hmod']),
  open_horizon_mods: (id) => ok(`/mock/instances/${id}/minecraft/horizon-mods`),
  horizon_server_status: () => ok({ available: horizon.builds.length > 0, tps: horizon.server.phase === 'running' ? 20 : null, ...horizon.server }),
  horizon_server_setup: ({ eula }) => {
    if (!eula) return fail('validation', 'Agree to the Minecraft EULA first');
    horizon.server.configured = true;
    return mockApi.horizon_server_status();
  },
  horizon_server_start: () => mockTask('Starting the Horizon server', () => { horizon.server.phase = 'running'; }),
  horizon_server_stop: () => mockTask('Stopping the Horizon server', () => { horizon.server.phase = 'stopped'; }),
  horizon_server_logs: () => ok(['[Server thread/INFO]: Done (mock)']),
  horizon_server_command: (text) => ok(`ran ${text}`),
  ...mockAppearance({ ok, fail, config: () => config }),
  ...mockHomeMedia({ ok, fail, config: () => config, instances: () => instances }),
  ...mockSkins({ ok, skin: () => mockSkin(), local: () => localSkins() }),
  set_background: (data) => { config.ui.bg_image = `data:image/png;base64,${data}`; return ok(structuredClone(config)); },
  clear_background: () => { config.ui.bg_image = ''; return ok(structuredClone(config)); },
  set_look_background: (id, data) => { const p = config.ui.presets.find((r) => r.id === id); if (!p) return fail('validation', 'That look does not exist'); p.values.bg_image = `data:image/png;base64,${data}`; return ok(structuredClone(config)); },
  clear_look_background: (id) => { const p = config.ui.presets.find((r) => r.id === id); if (!p) return fail('validation', 'That look does not exist'); delete p.values.bg_image; return ok(structuredClone(config)); },
  reset_appearance: () => { const { themes, presets, instance_presets } = config.ui; Object.assign(config.ui, UI_DEFAULTS, { themes, presets, instance_presets }); return ok(structuredClone(config)); },
}, mockHorizon({ ok, fail, mockTask, instances }), mockShots({ ok, play: () => play(), feel: () => feel() }), mockPacks({ ok, fail, mockTask, find: findInstance }), mockImport({ ok, fail, mockTask, create: (o) => mockApi.create_instance(o) }),
  mockWorldMove({ ok, fail, find: findInstance, tasks, config: () => config }));   // P10: world transfer, world trash, world delete
