// Stat tiles with odometer numbers: each digit is a column of 0-9 that rolls to its value (transform only).
// Screen readers get the formatted value once, never the rolling columns. Reduced motion: the digits just change.
import { h } from './dom.js';
import { icon } from './icons.js';
import { formatNumber } from './format.js';

const digitColumn = () => h('span', { class: 'odo-digit' }, Array.from({ length: 10 }, (_, d) => h('span', {}, String(d))));

// Builds or updates the columns so they match `text`. Columns are reused from the right (ones stay ones), so a
// number that gains a digit rolls the old digits instead of rebuilding them.
function paint(el, text) {
  const chars = [...text];
  const old = [...el.children];
  const keep = old.slice(Math.max(0, old.length - chars.length));
  const nodes = chars.map((c, i) => {
    const prev = keep[i - (chars.length - keep.length)];
    if (/\d/.test(c)) {
      const col = prev?.classList.contains('odo-digit') ? prev : digitColumn();
      col.style.setProperty('--d', c);
      return col;
    }
    return prev?.classList.contains('odo-char') && prev.textContent === c ? prev : h('span', { class: 'odo-char' }, c);
  });
  el.replaceChildren(...nodes);
}

// format(value) -> text; digits in it roll, everything else is set directly.
export function odometer(value, { format = (v) => formatNumber(v) } = {}) {
  const text = format(value);
  const cols = h('span', { class: 'odo is-still', 'aria-hidden': 'true' });
  const el = h('span', { class: 'odo-wrap', role: 'img', 'aria-label': text }, cols);
  el._vxFormat = format;
  paint(cols, text.replace(/\d/g, '0'));
  // Start from zeros and roll to the value once the tile is on screen.
  requestAnimationFrame(() => requestAnimationFrame(() => { cols.classList.remove('is-still'); paint(cols, text); }));
  return el;
}

export function setOdometer(el, value) {
  const text = el._vxFormat(value);
  el.setAttribute('aria-label', text);
  paint(el.firstChild, text);
}

// A stat tile: icon and name on top, the number, an optional change line (delta > 0 up, < 0 down).
export function statTile({ label, value, format, iconName, delta, deltaText, loading = false }) {
  const num = loading ? h('span', { class: 'skeleton sk-line' }) : odometer(value, format ? { format } : {});
  const trend = delta == null ? null : h('span', { class: `stat-delta${delta > 0 ? ' is-up' : delta < 0 ? ' is-down' : ''}` },
    delta ? icon(delta > 0 ? 'trending-up' : 'trending-down', 16) : null, deltaText);
  return h('div', { class: `stat-tile${loading ? ' is-loading' : ''}`, 'aria-busy': loading ? 'true' : null },
    h('div', { class: 'stat-top' }, h('span', { class: 'stat-name' }, label), iconName ? icon(iconName, 16) : null),
    h('div', { class: 'stat-value' }, num), trend);
}
