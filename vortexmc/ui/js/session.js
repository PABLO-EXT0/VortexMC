// Remember where you were: page, scroll, chosen instance, tab, search text and filters. Stored in config.session
// (small, validated by the backend, nothing secret). "Start on: last page / Home" lives in Settings > Launcher.
import { api } from './api.js';
import { store } from './store.js';

const SAVE_MS = 800;
const SCROLL_WAIT_MS = 2000;
const ID = /^[A-Za-z0-9_.-]{0,64}$/;
const part = { tab: '', query: '', filters: {} };   // what the open page reports (Discover today)
let timer = null;
let outlet = null;
let routes = [];

function here() {
  const raw = location.hash.replace(/^#/, '') || '/';
  const [path, qs = ''] = raw.split('?');
  return { path: path.replace(/\/+$/, '') || '/', query: new URLSearchParams(qs) };
}

function snapshot() {
  const { path, query } = here();
  const id = query.get('id') ?? query.get('instance') ?? part.instance ?? '';
  return { route: routes.some((r) => r.path === path) ? path : '', scroll: Math.max(0, Math.round(outlet?.scrollTop ?? 0)),
    instance: ID.test(id) ? id : '', tab: ID.test(part.tab) ? part.tab : '', query: String(part.query).slice(0, 100), filters: part.filters };
}

function flush() {
  clearTimeout(timer);
  timer = null;
  if (!outlet || !store.get().config) return;
  const s = snapshot();
  if (!s.route) return;
  api.save_session(s).catch(() => {});   // never blocks or complains: it is a convenience
}
const schedule = () => { clearTimeout(timer); timer = setTimeout(flush, SAVE_MS); };

// A page reports what it wants remembered, e.g. Discover: { tab: 'mod', query: 'sodium', filters: { sort: 'relevance' } }.
export const remember = (next) => { Object.assign(part, next); schedule(); };

// What the last visit left for this page, or null (other page, "Start on: Home" never gets here for the start page).
export function savedFor(path) {
  const s = store.get().config?.session;
  return s && s.route === path ? s : null;
}

// Before the router starts: with "Start on: last page" and no explicit link, open where the person left off.
export function startRoute(allRoutes) {
  routes = allRoutes;
  const { config } = store.get();
  const s = config?.session;
  if (location.hash.replace(/^#\/?/, '') !== '' || config?.launcher.start_on === 'home' || !s?.route || !routes.some((r) => r.path === s.route)) return false;
  const qs = s.instance ? (s.route === '/instance' ? `?id=${encodeURIComponent(s.instance)}` : s.route === '/discover' ? `?instance=${encodeURIComponent(s.instance)}` : '') : '';
  location.hash = `#${s.route}${qs}`;
  return true;
}

function restoreScroll(y) {
  const t0 = performance.now();
  const step = () => {
    if (!outlet) return;
    if (outlet.scrollHeight - outlet.clientHeight >= y || performance.now() - t0 > SCROLL_WAIT_MS) { outlet.scrollTop = y; return; }
    requestAnimationFrame(step);   // content (cards, search results) is still arriving
  };
  requestAnimationFrame(step);
}

// After the first page is on screen. Scroll comes back only for the page that was saved.
export function initSession(view, allRoutes) {
  outlet = view;
  routes = allRoutes;
  const s = store.get().config?.session;
  if (s?.route === here().path && s.scroll > 0 && store.get().config.launcher.start_on !== 'home') restoreScroll(s.scroll);
  outlet.addEventListener('scroll', schedule, { passive: true });
  window.addEventListener('hashchange', () => { part.tab = ''; part.query = ''; part.filters = {}; schedule(); });
  window.addEventListener('pagehide', flush);
  document.addEventListener('visibilitychange', () => { if (document.hidden) flush(); });
}
