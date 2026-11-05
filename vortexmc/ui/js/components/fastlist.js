// The curated performance mods as a checklist. Mods with no build for this Minecraft version are shown dimmed with why.
import { h } from './dom.js';
import { checkbox } from './controls.js';
import { badge } from './ui.js';
import { t } from '../i18n.js';

// `selected` is a Set of slugs the caller owns; onChange fires after it changes.
export function fastList(mods, selected, onChange) {
  for (const m of mods) if (m.available && !m.installed) selected.add(m.slug);
  return h('div', { class: 'list fast-list' }, mods.map((m) => {
    const usable = m.available && !m.installed;
    const side = m.installed ? badge(t('common.installed'), 'ok') : m.available ? h('span', { class: 'dim fast-version' }, m.version) : badge(t('fastlist.not_available'), 'warn');
    const label = h('span', { class: 'perf-opt' }, h('span', { class: 'perf-opt-title' }, m.title), h('span', { class: 'dim' }, m.available || m.installed ? m.does : m.reason));
    return h('div', { class: `list-row${usable ? '' : ' fast-off'}` },
      h('div', { class: 'list-main' }, checkbox({ name: `fast-${m.slug}`, label, checked: usable, disabled: !usable,
        onChange: (on) => { on ? selected.add(m.slug) : selected.delete(m.slug); onChange?.(); } })),
      side);
  }));
}
