// One pack in a list. Everything in it came from the pack: it reaches the page only through text nodes.
import { api } from '../../api.js';
import { h } from '../../components/dom.js';
import { icon } from '../../components/icons.js';
import { badge, iconButton } from '../../components/ui.js';
import { formatBytes } from '../../components/format.js';
import { provenanceBadge } from '../instance/mods_row.js';
import { t } from '../../i18n.js';

const COMPAT = { old: 'packs.compat_old', new: 'packs.compat_new' };
const SOURCE = { modrinth: t('common.modrinth'), curseforge: t('common.curseforge'), registry: t('packs.source_registry'), manual: t('instance_mods_row.added_by_hand') };
const thumbs = new Map();     // "instance|pack|size" -> data URL or null, for this page's life

function thumbnail(instance, p) {
  const box = h('span', { class: 'pack-thumb', 'aria-hidden': 'true' }, icon('image'));
  if (!p.icon) return box;
  const key = `${instance.id}|${p.id}|${p.size}`;
  const show = (url) => { if (url) box.replaceChildren(h('img', { src: url, alt: '' })); };
  if (thumbs.has(key)) show(thumbs.get(key));
  else api.pack_thumbnail(instance.id, p.id).then((url) => { thumbs.set(key, url); show(url); }, () => thumbs.set(key, null));
  return box;
}

export function compatBadge(p, view) {
  if (!COMPAT[p.compat]) return null;
  const el = badge(t(COMPAT[p.compat]), 'warn', { dot: true });
  el.title = t('packs.compat_detail', { formats: p.formats, format: view.format ?? '', version: view.mc_version });
  return el;
}

export function packMain(p) {
  const sub = [p.version, p.size ? formatBytes(p.size) : '', p.folder ? t('packs.folder') : ''].filter(Boolean).join(' · ');
  return h('div', { class: 'list-main' },
    h('span', { title: p.title }, p.title),
    p.description ? h('span', { class: 'dim pack-desc', title: p.description }, p.description) : null,
    h('span', { class: 'dim mod-sub' }, sub));
}

export function packBadges(p, view, { update, busy, onUpdate }) {
  return h('div', { class: 'mod-badges' },
    p.problem ? Object.assign(badge(t('instance_mods_row.damaged'), 'bad'), { title: p.problem }) : compatBadge(p, view),
    update ? h('button', { class: 'btn btn-sm', type: 'button', disabled: busy || null, onclick: onUpdate }, icon('refresh-cw'), t('instance_mods_row.update_to_version', { version: update.version })) : null,
    p.prov?.state === 'manual' ? null : badge(SOURCE[p.source] ?? p.source),   // the mark below already says it came from outside
    provenanceBadge(p.prov, { quiet: true }));
}

export function packActions(p, { busy, onVersions, onRemove, extra = [] }) {
  const canSwitch = p.tracked && onVersions && ['modrinth', 'curseforge'].includes(p.source);
  return h('div', { class: 'mod-actions' }, ...extra,
    canSwitch ? iconButton({ icon: 'layers', label: t('instance_mods_row.change_version_of_title', { title: p.title }), tip: true, disabled: busy, onclick: onVersions }) : null,
    iconButton({ icon: 'trash-2', label: t('instance_mods_row.remove_title', { title: p.title }), tip: true, disabled: busy, onclick: onRemove }));
}

export { thumbnail };
