// Start-up bookkeeping: which real steps are still running (the splash shows the first one that is), and the
// timings sent to the local log. Nothing here waits for anything: it only watches.
import { api } from './api.js';
import { t } from './i18n.js';

export function createTracker(splash, labels) {
  const done = new Set();
  const show = () => splash.step(labels.find(([id]) => !done.has(id))?.[1] ?? t('startup.almost_ready'));
  show();
  return {
    // A step counts as finished whether it works or fails, so one slow or broken step never stalls the others.
    // soft: the failure is swallowed (a preload that fails only means a cold cache); otherwise it is passed on.
    track(id, promise, { soft = false } = {}) {
      const finish = () => { done.add(id); show(); };
      return Promise.resolve(promise).then((v) => { finish(); return v; }, (e) => { finish(); if (!soft) throw e; });
    },
  };
}

export const preloadSprite = () => fetch(new URL('../assets/icons.svg', import.meta.url)).then((r) => r.text());

export function reportStartup({ splashInfo, readyAt, revealAt, shown }) {
  const paint = performance.getEntriesByName('first-contentful-paint')[0] ?? performance.getEntriesByName('first-paint')[0];
  let kind = 'cold';
  try { kind = localStorage.getItem('vx.warm') ? 'warm' : 'cold'; localStorage.setItem('vx.warm', '1'); } catch { /* no storage: always cold */ }
  const marks = {
    first_paint: paint ? Math.round(paint.startTime) : null,
    interactive: Math.round(shown ? revealAt : readyAt),      // ready and visible: with the splash, when it let go
    splash_ms: shown ? Math.round(splashInfo.elapsed) : 0,
    boot_ms: Math.round(readyAt - (window.__vxStart?.t0 ?? 0)),
    kind, splash: shown,
  };
  window.__vxMarks = marks;
  api.report_startup(Object.fromEntries(Object.entries(marks).filter(([, v]) => v !== null))).catch(() => {});
  return marks;
}
