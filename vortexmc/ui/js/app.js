import { api, on } from './api.js';
import { store } from './store.js';
import { ROUTES, visibleRoutes } from './routes.js';
import { createRouter } from './router.js';
import { applyTheme } from './theme.js';
import { layoutEntry, layoutOf } from './layouts.js';
import { createNav } from './components/sidebar.js';
import { createTopbar } from './components/topbar.js';
import { initRailToggle } from './components/rail.js';
import { initTitlebar } from './components/titlebar.js';
import { initTasks } from './components/tasks.js';
import { errorState, noBackendState } from './components/states.js';
import { initGames } from './components/play.js';
import { initConsole } from './console_store.js';
import { initHealth } from './components/health.js';
import { initAccountMenu } from './components/accountmenu.js';
import { initShortcuts } from './components/shortcuts.js';
import { initUpdates } from './components/updates.js';
import { initNotifications } from './components/notify.js';
import { startSplash } from './splash/splash.js';
import { initSession, startRoute } from './session.js';
import { initPrefetch } from './prefetch.js';
import { initPresetChip } from './components/presetchip.js';
import { initBindings } from './preset_engine.js';
import { initAutoTint } from './auto_tint.js';
import { initGlassSheen } from './glass_sheen.js';
import { initAlive } from './alive/index.js';
import { initSounds } from './sound.js';
import { initPointerEffects } from './motion.js';
import { createTracker, preloadSprite, reportStartup } from './startup.js';
import { t as tr } from './i18n.js';

// Log UI crashes to the launcher log (never throws).
const report = (message, stack) => api.report_ui_error(String(message).slice(0, 2000), String(stack ?? '').slice(0, 4000)).catch(() => {});
window.addEventListener('error', (e) => report(e.message, e.error?.stack));
window.addEventListener('unhandledrejection', (e) => report(e.reason?.message ?? e.reason, e.reason?.stack));

async function boot() {
  const [info, config, tasks, accounts] = await Promise.all([api.app_info(), api.get_config(), api.list_tasks(), api.list_accounts()]);
  store.set({ info, config, accounts, tasks: Object.fromEntries(tasks.map((t) => [t.id, t])) });
  document.documentElement.dataset.os = info.platform;
  applyTheme(config.ui);
  document.getElementById('version').textContent = `v${info.version}`;
}

// index.html is static: its few strings are filled in from the same dictionary.
function translateShell() {
  for (const el of document.querySelectorAll('[data-i18n]')) el.textContent = tr(el.dataset.i18n);
  for (const el of document.querySelectorAll('[data-i18n-label]')) el.setAttribute('aria-label', tr(el.dataset.i18nLabel));
}

async function main() {
  translateShell();
  // Fetch the first page's modules while boot() talks to the backend. Without this they load one import at a time
  // after boot, and a first page slower than the skeleton delay pays the skeleton's minimum on top (P9: ~300 ms).
  // A saved "start on last page" route is not known yet; Home and the hashed page cover almost every start.
  const firstPath = (location.hash.replace(/^#/, '').split('?')[0].replace(/\/+$/, '') || '/');
  ROUTES.find((r) => r.path === firstPath)?.load().catch(() => {});
  // The splash starts first so the window is never blank; it tells the player which real step is running.
  const reduced = document.documentElement.dataset.motion === 'reduced' || (typeof matchMedia === 'function' && matchMedia('(prefers-reduced-motion: reduce)').matches);
  const splash = startSplash({ enabled: document.documentElement.dataset.splash === 'on', reducedMotion: reduced });
  const steps = createTracker(splash, [['profiles', tr('app.loading_profiles')], ['caches', tr('app.warming_caches')], ['home', tr('app.opening_home')]]);
  const caches = steps.track('caches', Promise.all([document.fonts?.ready, preloadSprite()]), { soft: true });
  const view = document.getElementById('view');
  document.getElementById('skip-link').addEventListener('click', (e) => { e.preventDefault(); view.focus(); });
  const nav = createNav(document.getElementById('nav'));
  const topbar = createTopbar({ routes: ROUTES, view });
  const pages = [...ROUTES];   // a layout with its own shell may swap page modules in this copy (LAYOUT_GUIDE.md)
  const router = createRouter({ routes: pages, outlet: view, order: () => visibleRoutes(ROUTES, store.get().config.ui).map((r) => r.id),
    onChange: (route) => { nav.setActive(route); topbar.setRoute(route); } });
  initTitlebar(document.getElementById('titlebar'));

  on('task', (t) => store.set((s) => ({ tasks: { ...s.tasks, [t.id]: t } })));
  initTasks(document.getElementById('task-pill'));
  on('accounts', (accounts) => store.set({ accounts }));
  initGames();
  initConsole();
  initHealth();
  initUpdates();

  try {
    await steps.track('profiles', boot());
  } catch (e) {
    nav.setRoutes(ROUTES);
    view.replaceChildren(e.code === 'no_backend' ? noBackendState(e.message) : errorState(e, () => location.reload()));
    splash.ready();   // retries are exhausted: let the splash go so the message is visible
    return;
  }
  initRailToggle(document.getElementById('rail-toggle'));
  initPresetChip(document.getElementById('preset-chip'));
  initGlassSheen();
  initAccountMenu(document.getElementById('account-menu'));
  initShortcuts(document.getElementById('palette-button'));
  initNotifications(document.getElementById('notify'));
  // Rendered after boot so hidden tabs never flash. Hidden pages stay reachable by URL.
  const tabs = () => visibleRoutes(ROUTES, store.get().config.ui);
  nav.setRoutes(tabs());
  store.select((s) => tabs().map((r) => r.id).join(), () => nav.setRoutes(tabs()));
  const onboarding = api.get_onboarding(); // asked in parallel so the wizard never waits on warm-up work
  startRoute(ROUTES);   // "Start on: last page" sets the hash before the first render
  // A layout that brings its own windows (registry entry: shell). If it fails to load, VortexMC's own shell is still there.
  await layoutEntry(layoutOf(store.get().config.ui)).shell?.().then((m) => m.mount({ pages, view, router }))
    .catch((e) => { document.documentElement.dataset.layout = 'vortex'; report(e.message, e.stack); });
  await steps.track('home', router.start());
  initSession(view, ROUTES);
  initBindings();
  initAutoTint();
  // Alive layer (P3) after the first page is up: the ambient canvas, pointer effects and sounds never delay it.
  initAlive();
  initPointerEffects();
  initSounds();
  initPrefetch();
  await caches;
  const readyAt = performance.now();
  splash.ready();
  splash.finished.then((splashInfo) => reportStartup({ splashInfo, readyAt, revealAt: performance.now(), shown: splash.shown }));
  // First run (or a setup left half-done) opens over Home. A failed read just means no wizard: nothing is blocked.
  onboarding.then((ob) => {
    if (!ob.show) return null;
    return import('./components/wizard/index.js').then(({ openWizard }) => openWizard(ob, { onFinished: (target) => {
      const before = location.hash;
      if (target) location.hash = '#' + target;
      if (location.hash === before) router.reload();
    } }));
  }).catch(() => {});
}

main();
