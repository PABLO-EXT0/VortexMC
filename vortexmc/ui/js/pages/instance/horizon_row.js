// One Horizon mod in the Mods tab, and its details dialog. Everything from a mod file or the index is shown as plain text.
import { h } from '../../components/dom.js';
import { icon } from '../../components/icons.js';
import { badge, iconButton } from '../../components/ui.js';
import { toggle } from '../../components/controls.js';
import { openDialog } from '../../components/dialog.js';
import { formatBytes } from '../../components/format.js';
import { t } from '../../i18n.js';

const SOURCE = { registry: 'horizon_native.from_registry', local: 'horizon_native.from_file' };
const COMPAT = { ok: '', warn: 'warn', bad: 'bad' };

function modIcon(mod) {
  const letter = h('div', { class: 'native-icon', 'aria-hidden': 'true' }, (mod.name || '?').slice(0, 1).toUpperCase());
  if (!mod.icon) return letter;
  const img = h('img', { class: 'native-icon', src: mod.icon, alt: '', loading: 'lazy', decoding: 'async', referrerpolicy: 'no-referrer' });
  img.addEventListener('error', () => img.replaceWith(letter));
  return img;
}

function signatureBadge(mod) {
  if (mod.signature === 'minisign') return badge(t('horizon_native.sig_minisign'), 'ok');
  if (mod.signature === 'registry') return badge(t('horizon_native.sig_registry'));
  return mod.kind === 'native' ? badge(t('horizon_native.sig_unsigned'), 'warn') : null;
}

const kv = (rows) => h('dl', { class: 'kv' }, rows.filter(([, v]) => v).flatMap(([k, v]) => [h('dt', {}, k), h('dd', {}, v)]));

export function modDetails(mod) {
  const dlg = openDialog({ title: mod.name, wide: true, body: h('div', { class: 'stack' },
    mod.description ? h('p', { class: 'dim' }, mod.description) : null,
    kv([[t('hmods.version'), mod.version], [t('hmods.author'), mod.author], [t('hmods.source'), t(SOURCE[mod.source] ?? SOURCE.local)], [t('hmods.size'), mod.size ? formatBytes(mod.size) : ''],
      [t('hmods.game'), mod.game], [t('hmods.mod_api'), mod.api], [t('hmods.side'), mod.side], [t('hmods.commit'), mod.horizon ? mod.horizon.slice(0, 7) : ''], [t('hmods.fits'), mod.compat?.text], [t('hmods.file'), mod.file], ['SHA-256', mod.sha256 ? h('code', { class: 'native-hash' }, mod.sha256) : '']]),
    mod.permissions?.length ? h('div', { class: 'stack' }, h('h4', {}, t('hmods.may_do')), h('ul', { class: 'health-list' }, mod.permissions.map((p) => h('li', {}, p)))) : null,
    mod.requires?.length ? h('div', { class: 'stack' }, h('h4', {}, t('hmods.lists_mods')), h('ul', { class: 'health-list' }, mod.requires.map((r) => h('li', {}, r)))) : null),
  actions: [h('button', { class: 'btn', type: 'button', onclick: () => dlg.close() }, t('common.close'))] });
}

export function modRow(mod, { onToggle, onRemove, onUpdate, onReveal }) {
  const chips = [signatureBadge(mod)];
  if (mod.compat && mod.compat.state !== 'ok') chips.push(badge(mod.compat.text, COMPAT[mod.compat.state]));
  if (mod.update) chips.push(badge(mod.update.blocked ? t('hmods.update_blocked') : t('hmods.update_to', { version: mod.update.version }), mod.update.blocked ? 'bad' : 'accent'));
  if (mod.revoked) chips.push(badge(t('horizon_native.revoked'), 'bad'));
  const note = mod.error || mod.revoked || mod.update?.blocked;
  const meta = [t(SOURCE[mod.source] ?? SOURCE.local), mod.author, mod.size ? formatBytes(mod.size) : '',
    mod.kind === 'native' && mod.horizon ? t(mod.hooks ? 'horizon_native.hooks_note' : 'horizon_native.pin_note', { commit: mod.horizon.slice(0, 7), hooks: mod.hooks }) : ''].filter(Boolean).join(' · ');
  return h('li', { class: 'list-row native-row', dataset: { flip: mod.file } },
    modIcon(mod),
    h('div', { class: 'list-main' },
      h('div', { class: 'row' }, h('strong', {}, mod.name), mod.version ? h('span', { class: 'dim' }, mod.version) : null, ...chips),
      h('div', { class: 'dim' }, meta),
      note ? h('div', { class: 'native-error' }, note) : null),
    mod.toggle ? toggle({ name: `mod-${mod.id || mod.name}`, label: t('horizon_native.turn_on', { name: mod.name }), checked: mod.enabled, disabled: Boolean(mod.error), onChange: (v) => onToggle(mod, v) }) : null,
    mod.update && !mod.update.blocked ? iconButton({ icon: 'download', label: t('hmods.update_named', { name: mod.name }), onclick: () => onUpdate(mod) }) : null,
    iconButton({ icon: 'info', label: t('hmods.details_named', { name: mod.name }), onclick: () => modDetails(mod) }),
    iconButton({ icon: 'folder', label: t('hmods.reveal_named', { name: mod.name }), onclick: () => onReveal(mod) }),
    h('button', { class: 'btn btn-sm btn-ghost', type: 'button', 'aria-label': t('horizon_native.remove_named', { name: mod.name }), onclick: () => onRemove(mod) }, icon('trash-2'), t('common.delete')));
}
