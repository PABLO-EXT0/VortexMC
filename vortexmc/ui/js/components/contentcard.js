// One search result: its mark, who made it, what it is, and one action on the right. The rest is behind the title
// (versions) or the action's menu. Every string on it came from a site: it reaches the page only through text nodes.
import { h } from './dom.js';
import { glyph } from './glyph.js';
import { badge } from './ui.js';
import { formatCompact, timeAgo } from './format.js';
import { t } from '../i18n.js';

export const SOURCE_LABEL = { modrinth: t('common.modrinth'), curseforge: t('common.curseforge'), horizon: t('common.horizon') };

export const compactNumber = formatCompact;

export function projectIcon(hit, className = 'content-icon') {
  const fallback = () => h('div', { class: className, 'aria-hidden': 'true' }, glyph(`${hit.source ?? ''}:${hit.id ?? hit.title}`));
  if (!hit.icon) return fallback();
  const img = h('img', { class: className, src: hit.icon, alt: '', loading: 'lazy', decoding: 'async', referrerpolicy: 'no-referrer' });
  img.addEventListener('error', () => img.replaceWith(fallback()));
  return img;
}

const age = (when) => { const s = Date.parse(when ?? '') / 1000; return Number.isFinite(s) ? t('contentcard.updated', { when: timeAgo(s) }) : ''; };

export function projectMeta(hit) {
  return [hit.author ? t('contentcard.by', { author: hit.author }) : '', hit.downloads != null ? t('contentcard.downloads', { value: formatCompact(hit.downloads) }) : ''].filter(Boolean).join(' · ');
}

function tags(hit) {
  const out = [badge(SOURCE_LABEL[hit.source] ?? hit.source)];
  for (const other of hit.also ?? []) out.push(Object.assign(badge(`+ ${SOURCE_LABEL[other] ?? other}`), { title: t('contentcard.also_listed_there') }));
  if (hit.compatible === false) out.push(badge(t('contentcard.not_for_this_version'), 'warn', { dot: true }));
  if (hit.manual) out.push(Object.assign(badge(t('contentcard.manual_download'), 'warn'), { title: t('contentcard.the_author_only_allows_downloads_from') }));
  return out;
}

// actions: what stands at the top right (redrawn by the owner through `.content-actions`). onOpen makes the title a button.
export function contentCard(hit, { actions, foot = null, prefetch = null, onOpen = null }) {
  const attrs = prefetch ? { dataset: { prefetch: JSON.stringify(prefetch) } } : {};
  const title = onOpen ? h('button', { class: 'content-title', type: 'button', title: hit.title, onclick: onOpen }, hit.title) : h('div', { class: 'content-title', title: hit.title }, hit.title);
  return h('article', { class: `card content-card${hit.compatible === false ? ' is-incompatible' : ''}`, ...attrs },
    projectIcon(hit),
    h('div', { class: 'content-main' },
      h('div', { class: 'content-top' },
        h('div', { class: 'content-name' }, title, h('div', { class: 'content-meta' }, projectMeta(hit))),
        h('div', { class: 'content-actions' }, actions)),
      h('p', { class: 'content-summary' }, hit.summary),
      h('div', { class: 'content-tags' }, tags(hit), hit.updated ? h('span', { class: 'content-age' }, age(hit.updated)) : null),
      foot));
}
