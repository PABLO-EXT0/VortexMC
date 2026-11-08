// Bridge client. Backend methods return {ok, data} | {ok:false, error}; we unwrap and throw ApiError.
import { t } from './i18n.js';

export class ApiError extends Error {
  constructor(e) {
    super(e?.message || t('api.unknown_error'));
    this.name = 'ApiError';
    this.code = e?.code || 'error';
    this.details = e?.details || {};
  }
}

// Python -> JS events: backend calls window.__vx_emit(name, data).
const listeners = new Map();
window.__vx_emit = (name, data) => {
  for (const fn of listeners.get(name) ?? []) {
    try { fn(data); } catch (e) { console.error(e); }
  }
};
export function on(name, fn) {
  if (!listeners.has(name)) listeners.set(name, new Set());
  listeners.get(name).add(fn);
  return () => listeners.get(name)?.delete(fn);
}

export const NO_BACKEND = 'Open VortexMC in its app window, or add ?mock=1 to preview the UI.';
const BRIDGE_WAIT_MS = 8000;       // pywebview is there but its methods are still being attached (slow cold starts)
const NO_WEBVIEW_MS = 3000;        // no pywebview object at all: a plain browser, so say so quickly
const METHOD_WAIT_MS = 2500;       // one method not attached yet while the rest are
const MOCK = new URLSearchParams(location.search).has('mock');
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
let readyPromise = null;

// "pywebviewready" can fire (or the api object can exist) a moment before the methods are attached, which showed up
// as 'Backend method "app_info" is not available' on some starts. So ready means: the api has methods, not just exists.
const hasMethods = () => {
  const a = window.pywebview?.api;
  return Boolean(a) && Object.keys(a).length > 0;
};

export function ready() {
  readyPromise ??= new Promise((resolve, reject) => {
    if (MOCK) {
      import('./mock.js').then((m) => { window.pywebview = { api: m.mockApi }; resolve(); }, reject);
      return;
    }
    if (hasMethods()) return resolve();
    const t0 = performance.now();
    const poll = setInterval(() => {
      if (hasMethods()) { clearInterval(poll); return resolve(); }
      const waited = performance.now() - t0;
      if (waited > BRIDGE_WAIT_MS || (waited > NO_WEBVIEW_MS && !window.pywebview)) {
        clearInterval(poll);
        reject(new ApiError({ code: 'no_backend', message: NO_BACKEND }));
      }
    }, 40);
    window.addEventListener('pywebviewready', () => { if (hasMethods()) { clearInterval(poll); resolve(); } }, { once: true });
  });
  return readyPromise;
}

async function call(name, ...args) {
  await ready();
  let fn = window.pywebview.api[name];
  for (let waited = 0; typeof fn !== 'function' && waited < METHOD_WAIT_MS; waited += 50) {
    await sleep(50);
    fn = window.pywebview.api[name];
  }
  if (typeof fn !== 'function') {
    throw new ApiError({ code: 'missing', message: t('api.backend_method_name_is_not_available', { name }) });
  }
  let res;
  try {
    res = await fn(...args);
  } catch (e) {
    throw new ApiError({ code: 'bridge', message: String(e?.message ?? e) });
  }
  if (!res || typeof res.ok !== 'boolean') {
    throw new ApiError({ code: 'bad_response', message: t('api.bad_response_from_name', { name }) });
  }
  if (!res.ok) throw new ApiError(res.error);
  return res.data;
}

// Usage: await api.<method>(args) resolves with the unwrapped data.
export const api = new Proxy({}, {
  get: (_, name) => (typeof name === 'string' ? (...args) => call(name, ...args) : undefined),
});
