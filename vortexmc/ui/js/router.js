// Hash router with lazy page modules. A page module's default export is
// `async (host, { query }) => cleanup?` and fills `host` with DOM.
//
// Transitions (motion.js): the old page stays on screen while the next one loads. A skeleton appears only if
// the load takes longer than LOADING_DELAY_MS, and then stays at least LOADING_MIN_MS so it never flashes.
// The old page dims the moment a navigation starts and is replaced as soon as the new one is ready, so a switch
// costs only the page's own work; the two pages then move along one axis (motion/page.js): down the rail to a later tab,
// up to an earlier one (sideways with top tabs), in from the right to a child page and back from the left. A newer
// navigation cancels everything in flight.
import { h } from './components/dom.js';
import { skeleton, errorState, notFoundState } from './components/states.js';
import { loadingGate, retire, stagger } from './motion.js';
import { announce } from './components/live.js';

const depth = (route) => (route?.parent ? 1 : 0);

// next | prev | forward | back, or '' for the first page. order(): the page ids in the order the nav shows them.
function axisOf(from, to, order) {
  if (!from || !to) return '';
  if (depth(from) !== depth(to)) return depth(to) > depth(from) ? 'forward' : 'back';
  const ids = order?.() ?? [];
  const a = ids.indexOf(from.parent ?? from.id), b = ids.indexOf(to.parent ?? to.id);
  return a < 0 || b < 0 || a === b ? '' : b > a ? 'next' : 'prev';
}

export function createRouter({ routes, outlet, onChange, order }) {
  let cleanup = null;
  let token = 0;
  let previous = null;
  let shown = false;

  function parse() {
    const raw = location.hash.replace(/^#/, '') || '/';
    const [path, qs = ''] = raw.split('?');
    return { path: path.replace(/\/+$/, '') || '/', query: Object.fromEntries(new URLSearchParams(qs)) };
  }

  // Put `next` in and animate it. Budget: a page switch stays under 100 ms, so nothing waits for the old page.
  function show(next, direction, mine, label = '') {
    // Screen reader outline: h1 is the page title; cards use h3, so a page without an h2 gets a hidden one.
    if (label && !next.querySelector('h2')) next.prepend(h('h2', { class: 'sr-only' }, label));
    next.classList.add('page-enter');
    if (direction) next.classList.add(direction);
    else stagger(next.children);
    retire(outlet);
    outlet.append(next);
    next.addEventListener('animationend', (e) => { if (e.target === next) next.classList.remove('page-enter', 'is-forward', 'is-back'); }, { once: true });
    outlet.scrollTop = 0;
    requestAnimationFrame(() => { if (mine === token) outlet.scrollTop = 0; });  // after the first layout pass
    // After a navigation the keyboard starts on the page; on the first page it starts at the top (skip link, then the nav).
    if (shown && !document.querySelector('dialog[open]')) outlet.focus({ preventScroll: true });
    shown = true;
    if (label) announce(label);
    return true;
  }

  async function render() {
    const mine = ++token;
    const { path, query } = parse();
    const route = routes.find((r) => r.path === path || r.alias?.includes(path)) ?? null;
    const axis = axisOf(previous, route, order);
    const direction = axis === 'forward' || axis === 'back' ? `is-${axis}` : '';
    outlet.dataset.axis = axis;
    previous = route;
    if (cleanup) {
      try { cleanup(); } catch (e) { console.error(e); }
      cleanup = null;
    }
    onChange?.(route);
    outlet.setAttribute('aria-busy', 'true');
    for (const el of outlet.children) { el.inert = true; el.classList.add('page-leave'); }   // already cleaned up; it must not take clicks
    const gate = loadingGate({ show: () => {
      if (mine !== token) return;
      const sk = skeleton();
      sk.classList.add('page-sk');
      outlet.replaceChildren(sk);
    } });
    gate.start();
    let result = null;
    try {
      let host;
      if (!route) {
        host = notFoundState(path);
      } else {
        const mod = await route.load();
        if (mine !== token) { gate.cancel(); return; }
        host = h('div', { class: 'page' });
        result = await mod.default(host, { query });
      }
      await gate.finish();
      if (mine !== token || !show(host, direction, mine, route?.label)) { if (typeof result === 'function') result(); return; }
      cleanup = typeof result === 'function' ? result : null;
    } catch (e) {
      gate.cancel();
      console.error(e);
      if (typeof result === 'function') { try { result(); } catch { /* the page failed anyway */ } }
      if (mine === token) show(errorState(e, render), '', mine);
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
