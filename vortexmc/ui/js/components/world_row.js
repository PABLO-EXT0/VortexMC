// World row (P10 composite): the world's icon, name and one line of facts, built from list-row, badges and the existing
// world icon. Used by the Worlds tab, the Transfer sheet's checklist and Trash > Worlds, so a world looks the same
// wherever it is. `lead` goes before the icon (a checkbox), `tail` after the text (badges, buttons).
import { h } from './dom.js';
import { icon } from './icons.js';
import { badge } from './ui.js';
import { formatBytes, formatNumber, formatWhen } from './format.js';
import { t } from '../i18n.js';

export const worldIcon = (w, size = 40) => (w.icon
  ? h('img', { class: 'world-icon', src: w.icon, alt: '', width: size, height: size, dataset: { worldIcon: '' } })
  : h('span', { class: 'world-icon world-icon-none', dataset: { worldIcon: '' } }, icon('globe')));

// Facts in reading order; empty parts drop out.
export function worldFacts(w, { played = true, size = true } = {}) {
  return [w.mode, w.version && t('instance_worlds.minecraft_version', { version: w.version }),
    size && w.size != null ? formatBytes(w.size, w.size_exact !== false) : '',
    played && w.last_played !== undefined ? t('instance_worlds.played_when', { when: formatWhen(w.last_played, { lower: true }) }) : '']
    .filter(Boolean).join(' · ');
}

// Compatibility marks for one target: red newer, amber older (opening upgrades it), blue modded or unknown.
const FLAG = {
  newer: ['bad', 'world_row.flag_newer'], older: ['warn', 'world_row.flag_older'], unknown: ['info', 'world_row.flag_unknown'],
  modded: ['info', 'world_row.flag_modded'], modded_same: ['info', 'world_row.flag_modded_same'],
  horizon_newer: ['bad', 'world_row.flag_horizon_newer'], horizon_mods: ['info', 'world_row.flag_horizon_mods'],
};
export function flagBadges(flags = []) {
  return flags.map((f) => { const [kind, key] = FLAG[f.code] ?? ['info', 'world_row.flag_unknown']; return badge(t(key, { loader: f.loader || '' }), kind, { dot: true }); });
}

export function worldRow(w, { lead = null, tail = [], meta, selected = false, cls = '', flip, ...rest } = {}) {
  return h('div', { class: `list-row world-row ${cls}`.trim(), 'aria-selected': selected ? 'true' : null, dataset: flip ? { flip } : undefined, ...rest },
    lead, worldIcon(w),
    h('div', { class: 'list-main' }, h('span', {}, w.title ?? w.world_name ?? w.folder),
      h('span', { class: 'dim world-meta' }, meta ?? (w.damaged ? t('instance_worlds.folder_folder', { folder: w.folder }) : worldFacts(w)))),
    ...tail);
}

// "6d 4h left", "3h 10m left", "12m left": units through Intl, the sentence through t().
export function timeLeft(seconds) {
  const s = Math.max(0, Math.floor(seconds));
  const unit = (n, u) => formatNumber(n, { style: 'unit', unit: u, unitDisplay: 'narrow' });
  const d = Math.floor(s / 86400), hr = Math.floor((s % 86400) / 3600), m = Math.floor((s % 3600) / 60);
  if (d) return t('world_row.left_two', { a: unit(d, 'day'), b: unit(hr, 'hour') });
  if (hr) return t('world_row.left_two', { a: unit(hr, 'hour'), b: unit(m, 'minute') });
  return t('world_row.left_one', { a: unit(Math.max(1, m), 'minute') });
}
