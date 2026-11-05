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
const BRIDGE_WAIT_MS = 3000;
const MOCK = new URLSearchParams(location.search).has('mock');
let readyPromise = null;

export function ready() {
  readyPromise ??= new Promise((resolve, reject) => {
    if (MOCK) {
      import('./mock.js').then((m) => { window.pywebview = { api: m.mockApi }; resolve(); }, reject);
      return;
    }
    const has = () => Boolean(window.pywebview?.api);
    if (has()) return resolve();
    window.addEventListener('pywebviewready', () => resolve(), { once: true });
    setTimeout(() => {
      if (has()) resolve();
      else reject(new ApiError({ code: 'no_backend', message: NO_BACKEND }));
    }, BRIDGE_WAIT_MS);
  });
  return readyPromise;
}

async function call(name, ...args) {
  await ready();
  const fn = window.pywebview.api[name];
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
