// One search result: icon, title, summary, stats and an action button.
import { h } from './dom.js';

export const SOURCE_LABEL = { modrinth: 'Modrinth', curseforge: 'CurseForge' };

export function compactNumber(n) {
  if (n >= 1e6) return `${(n / 1e6).toFixed(1)}M`;
  if (n >= 1e3) return `${(n / 1e3).toFixed(n >= 1e4 ? 0 : 1)}k`;
  return String(n);
}

function icon(hit) {
  const letter = h('div', { class: 'content-icon', 'aria-hidden': 'true' }, (hit.title || '?').slice(0, 1).toUpperCase());
  if (!hit.icon) return letter;
  const img = h('img', { class: 'content-icon', src: hit.icon, alt: '', loading: 'lazy', decoding: 'async', referrerpolicy: 'no-referrer' });
  img.addEventListener('error', () => img.replaceWith(letter));
  return img;
}

export function contentCard(hit, { actions, prefetch = null }) {
  const badges = [h('span', { class: 'badge' }, SOURCE_LABEL[hit.source] ?? hit.source)];
  for (const other of hit.also ?? []) badges.push(h('span', { class: 'badge', title: 'Also listed there' }, `+ ${SOURCE_LABEL[other] ?? other}`));
  if (hit.compatible === false) badges.push(h('span', { class: 'badge badge-warn' }, 'Not for this version'));
  if (hit.manual) badges.push(h('span', { class: 'badge badge-warn', title: 'The author only allows downloads from the CurseForge website' }, 'Manual download'));
  const attrs = prefetch ? { dataset: { prefetch: JSON.stringify(prefetch) } } : {};
  return h('article', { class: `card content-card${hit.compatible === false ? ' is-incompatible' : ''}`, ...attrs },
    icon(hit),
    h('div', { class: 'content-main' },
      h('div', { class: 'content-title', title: hit.title }, hit.title),
      h('div', { class: 'content-meta' }, hit.author ? `by ${hit.author}` : null, h('span', {}, `${compactNumber(hit.downloads)} downloads`), ...badges),
      h('p', { class: 'content-summary' }, hit.summary),
      h('div', { class: 'content-actions' }, actions)));
}
