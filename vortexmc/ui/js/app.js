import { api, on } from './api.js';
import { store } from './store.js';
import { ROUTES, visibleRoutes } from './routes.js';
import { createRouter } from './router.js';
import { applyTheme } from './theme.js';
import { createNav } from './components/sidebar.js';
import { initTasks } from './components/tasks.js';
import { errorState, noBackendState } from './components/states.js';
import { initGames } from './components/play.js';
import { initHealth } from './components/health.js';
import { initAccountMenu } from './components/accountmenu.js';
import { initShortcuts } from './components/shortcuts.js';
import { initUpdates } from './components/updates.js';
import { initNotifications } from './components/notify.js';
import { openWizard } from './components/wizard/index.js';
import { startSplash } from './splash/splash.js';
import { initSession, startRoute } from './session.js';
import { initPrefetch } from './prefetch.js';
import { createTracker, preloadSprite, reportStartup } from './startup.js';

// Log UI crashes to the launcher log (never throws).
const report = (message, stack) => api.report_ui_error(String(message).slice(0, 2000), String(stack ?? '').slice(0, 4000)).catch(() => {});
window.addEventListener('error', (e) => report(e.message, e.error?.stack));
window.addEventListener('unhandledrejection', (e) => report(e.reason?.message ?? e.reason, e.reason?.stack));

async function boot() {
  const [info, config, tasks, accounts] = await Promise.all([api.app_info(), api.get_config(), api.list_tasks(), api.list_accounts()]);
  store.set({ info, config, accounts, tasks: Object.fromEntries(tasks.map((t) => [t.id, t])) });
  applyTheme(config.ui);
  document.getElementById('version').textContent = `v${info.version}`;
}

async function main() {
  // The splash starts first so the window is never blank; it tells the player which real step is running.
  const reduced = document.documentElement.dataset.motion === 'reduced' || (typeof matchMedia === 'function' && matchMedia('(prefers-reduced-motion: reduce)').matches);
  const splash = startSplash({ enabled: document.documentElement.dataset.splash === 'on', reducedMotion: reduced });
  const steps = createTracker(splash, [['profiles', 'Loading profiles'], ['java', 'Checking Java'], ['caches', 'Warming caches'], ['home', 'Opening Home']]);
  const java = steps.track('java', api.list_java(), { soft: true });
  const caches = steps.track('caches', Promise.all([document.fonts?.ready, preloadSprite()]), { soft: true });
  const view = document.getElementById('view');
  const nav = createNav(document.getElementById('nav'));
  const router = createRouter({ routes: ROUTES, outlet: view, onChange: nav.setActive });

  on('task', (t) => store.set((s) => ({ tasks: { ...s.tasks, [t.id]: t } })));
  initTasks(document.getElementById('task-pill'));
  on('accounts', (accounts) => store.set({ accounts }));
  initGames();
  initHealth();
  initUpdates();

  try {
    await steps.track('profiles', boot());
  } catch (e) {
    nav.setRoutes(ROUTES);
    view.replaceChildren(e.code === 'no_backend' ? noBackendState(e.message) : errorState(e, () => location.reload()));
    return;
  }
  initAccountMenu(document.getElementById('account-menu'));
  initShortcuts(document.getElementById('palette-button'));
  initNotifications(document.getElementById('notify'));
  // Rendered after boot so hidden tabs never flash. Hidden pages stay reachable by URL.
  const tabs = () => visibleRoutes(ROUTES, store.get().config.ui);
  nav.setRoutes(tabs());
  store.select((s) => tabs().map((r) => r.id).join(), () => nav.setRoutes(tabs()));
  const onboarding = api.get_onboarding(); // asked in parallel so the wizard never waits on warm-up work
  startRoute(ROUTES);   // "Start on: last page" sets the hash before the first render
  await steps.track('home', router.start());
  initSession(view, ROUTES);
  initPrefetch();
  await Promise.all([java, caches]);
  const readyAt = performance.now();
  splash.ready();
  splash.finished.then((splashInfo) => reportStartup({ splashInfo, readyAt, revealAt: performance.now(), shown: splash.shown }));
  // First run (or a setup left half-done) opens over Home. A failed read just means no wizard: nothing is blocked.
  onboarding.then((ob) => {
    if (!ob.show) return;
    openWizard(ob, { onFinished: (target) => {
      const before = location.hash;
      if (target) location.hash = '#' + target;
      if (location.hash === before) router.reload();
    } });
  }, () => {});
}

main();
