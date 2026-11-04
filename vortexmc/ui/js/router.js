// Hash router with lazy page modules. A page module's default export is
// `async (host, { query }) => cleanup?` and fills `host` with DOM.
import { h } from './components/dom.js';
import { skeleton, errorState, notFoundState } from './components/states.js';

export function createRouter({ routes, outlet, onChange }) {
  let cleanup = null;
  let token = 0;

  function parse() {
    const raw = location.hash.replace(/^#/, '') || '/';
    const [path, qs = ''] = raw.split('?');
    return { path: path.replace(/\/+$/, '') || '/', query: Object.fromEntries(new URLSearchParams(qs)) };
  }

  async function render() {
    const mine = ++token;
    const { path, query } = parse();
    const route = routes.find((r) => r.path === path) ?? null;
    if (cleanup) {
      try { cleanup(); } catch (e) { console.error(e); }
      cleanup = null;
    }
    onChange?.(route);
    outlet.setAttribute('aria-busy', 'true');
    outlet.replaceChildren(skeleton());
    try {
      if (!route) { outlet.replaceChildren(notFoundState(path)); return; }
      const mod = await route.load();
      if (mine !== token) return;
      const host = h('div', { class: 'page page-enter' });
      const result = await mod.default(host, { query });
      if (mine !== token) { if (typeof result === 'function') result(); return; }
      outlet.replaceChildren(host);
      cleanup = typeof result === 'function' ? result : null;
      outlet.scrollTop = 0;
      requestAnimationFrame(() => { if (mine === token) outlet.scrollTop = 0; });  // after the first layout pass
      outlet.focus({ preventScroll: true });
    } catch (e) {
      console.error(e);
      if (mine === token) outlet.replaceChildren(errorState(e, render));
    } finally {
      if (mine === token) outlet.removeAttribute('aria-busy');
    }
  }

  return {
    start() {
      window.addEventListener('hashchange', render);
      return render();
    },
    go(path) { location.hash = '#' + path; },
    reload: render,
  };
}
