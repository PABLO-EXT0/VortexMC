// Prefetch on intent: hovering or focusing a card or nav item for ~120 ms warms the metadata its page will need
// (never files). Leaving cancels. Elements carry `data-prefetch='{"kind":...,"ref":{...}}'`.
// kind "instance" and "discover" ask the backend (which caps, allowlists and caches); kind "page" only loads the
// page's own script ahead of the click. Off in Lite mode and when Settings > Launcher > Prefetch is off.
import { api } from './api.js';
import { store } from './store.js';
import { ROUTES } from './routes.js';

const DELAY_MS = 120;

function enabled() {
  const c = store.get().config;
  return Boolean(c) && !c.ui.lite && c.launcher.prefetch !== false;
}

function spec(el) {
  try {
    const s = JSON.parse(el.dataset.prefetch);
    return s && typeof s.kind === 'string' && s.ref && typeof s.ref === 'object' ? s : null;
  } catch { return null; }
}

export function initPrefetch() {
  let timer = null;
  let active = null;   // { el, spec } being waited on or already asked for

  function cancel() {
    clearTimeout(timer);
    timer = null;
    if (active?.sent && active.spec.kind !== 'page') api.cancel_prefetch(active.spec.kind, active.spec.ref).catch(() => {});
    active = null;
  }

  function enter(e) {
    const el = e.target instanceof Element ? e.target.closest('[data-prefetch]') : null;
    if (!el || el === active?.el || !enabled()) return;
    const s = spec(el);
    if (!s) return;
    cancel();
    active = { el, spec: s, sent: false };
    const mine = active;
    timer = setTimeout(() => {
      if (active !== mine) return;
      mine.sent = true;
      if (s.kind === 'page') ROUTES.find((r) => r.path === s.ref.path)?.load().catch(() => {});
      else api.prefetch(s.kind, s.ref).catch(() => {});   // a refusal (Lite, rate limit) is not an error to show
    }, DELAY_MS);
  }

  function leave(e) {
    if (!active) return;
    const to = e.relatedTarget instanceof Node ? e.relatedTarget : null;
    if (to && active.el.contains(to)) return;
    cancel();
  }

  document.addEventListener('pointerover', enter, { passive: true });
  document.addEventListener('focusin', enter, { passive: true });
  document.addEventListener('pointerout', leave, { passive: true });
  document.addEventListener('focusout', leave, { passive: true });
  document.addEventListener('pointerdown', cancel, { passive: true });   // a click is going to happen anyway
}
