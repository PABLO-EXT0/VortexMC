// Windowed list: only the rows near the screen exist in the DOM, however long the list is.
// Rows may differ in height: each one is measured once it has been on screen, and unmeasured rows use `estimate`.
// Rows that stay in the window keep their node, so focus survives scrolling and Tab walks the whole list.
import { h } from './dom.js';

const OVERSCAN_PX = 600;
const FRAME_BACKUP_MS = 250;

// Pure: which rows [first, last) cover the pixels [top, bottom]? tops holds n + 1 offsets, ascending.
export function windowFor(tops, top, bottom) {
  const n = tops.length - 1;
  const find = (y) => {
    let lo = 0, hi = n;
    while (lo < hi) {
      const mid = (lo + hi) >> 1;
      if (tops[mid + 1] <= y) lo = mid + 1; else hi = mid;
    }
    return lo;
  };
  return [find(top), Math.min(n, find(bottom) + 1)];
}

const scrollParent = (el) => {
  for (let p = el.parentElement; p; p = p.parentElement) {
    const o = getComputedStyle(p).overflowY;
    if (o === 'auto' || o === 'scroll') return p;
  }
  return document.documentElement;
};

// render(item, index) -> element. key(item) -> stable id. scroller: optional, found from the DOM otherwise.
export function virtualList({ className = 'list', label, estimate = 56, render, key, scroller = null, tag = 'div', keepRows = false }) {
  const before = h('div', { 'aria-hidden': 'true', class: 'vlist-gap' });
  const after = h('div', { 'aria-hidden': 'true', class: 'vlist-gap' });
  const rows = h('div', { class: 'vlist-rows', role: 'list', 'aria-label': label ?? null });
  const el = h(tag, { class: `${className} vlist` }, before, rows, after);
  let items = [];
  let heights = new Map();
  let nodes = new Map();
  let tops = [0];
  let frame = 0;
  let backup = 0;
  let source = scroller;
  let live = false;

  const relayout = () => {
    tops = new Array(items.length + 1);
    tops[0] = 0;
    for (let i = 0; i < items.length; i++) tops[i + 1] = tops[i] + (heights.get(key(items[i])) ?? estimate);
  };

  function draw() {
    frame = 0;
    if (!el.isConnected) { if (live) schedule(); return; }   // the page is still being built off-screen
    source ??= scrollParent(el);
    const view = source.getBoundingClientRect();
    const start = el.getBoundingClientRect().top;
    const [first, last] = windowFor(tops, view.top - start - OVERSCAN_PX, view.bottom - start + OVERSCAN_PX);
    const wanted = new Map();
    for (let i = first; i < last; i++) wanted.set(key(items[i]), i);
    for (const [k, node] of nodes) {
      if (!wanted.has(k) && !node.contains(document.activeElement)) { node.remove(); nodes.delete(k); }
    }
    let cursor = rows.firstChild;
    for (const [k, i] of wanted) {
      let node = nodes.get(k);
      if (!node) {
        node = render(items[i], i);
        node.setAttribute('role', 'listitem');
        nodes.set(k, node);
      }
      node.setAttribute('aria-posinset', String(i + 1));
      node.setAttribute('aria-setsize', String(items.length));
      if (node === cursor) cursor = cursor.nextSibling;
      else rows.insertBefore(node, cursor);
    }
    before.style.height = `${tops[first]}px`;
    after.style.height = `${Math.max(0, tops[items.length] - tops[last])}px`;
    let moved = false;
    const gap = parseFloat(getComputedStyle(rows).rowGap) || 0;
    for (const k of wanted.keys()) {
      const measured = nodes.get(k).offsetHeight + gap;
      if (measured && heights.get(k) !== measured) { heights.set(k, measured); moved = true; }
    }
    if (moved) {
      relayout();
      before.style.height = `${tops[first]}px`;
      after.style.height = `${Math.max(0, tops[items.length] - tops[last])}px`;
    }
  }
  // A window the system is not painting gets no animation frames, so a timer backs the frame up: rows must not stay empty.
  const schedule = () => {
    if (frame) return;
    frame = requestAnimationFrame(draw);
    clearTimeout(backup);
    backup = setTimeout(() => { if (frame) { cancelAnimationFrame(frame); draw(); } }, FRAME_BACKUP_MS);
  };

  // Every row is rebuilt; heights already measured are kept, so the scroll position holds. With keepRows a row never changes
  // once drawn (console lines), so rows stay on screen and only the new ones are added: nothing blinks between frames.
  function setItems(next) {
    items = next;
    if (!keepRows) {
      for (const node of nodes.values()) node.remove();
      nodes = new Map();
    }
    relayout();
    schedule();
  }

  function attach() {
    if (live) return;
    live = true;
    source ??= scrollParent(el);
    source.addEventListener('scroll', schedule, { passive: true });
    window.addEventListener('resize', onResize);
    schedule();
  }
  const onResize = () => { heights = new Map(); relayout(); schedule(); };
  const stop = () => {
    live = false;
    source?.removeEventListener('scroll', schedule);
    window.removeEventListener('resize', onResize);
    cancelAnimationFrame(frame);
    clearTimeout(backup);
    frame = 0;
  };
  return { el, setItems, attach, stop, draw,
    scrollToEnd() { if (source) { source.scrollTop = source.scrollHeight; schedule(); } },
    get count() { return items.length; } };
}
