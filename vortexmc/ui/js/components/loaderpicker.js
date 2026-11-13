// Loader choice shared by the new-instance dialog and the instance page.
import { api } from '../api.js';
import { h } from './dom.js';
import { select } from './controls.js';
import { t } from '../i18n.js';

// Neutral Lucide glyphs: the loaders' own logos are other projects' marks (docs/layouts/xmcl/ASSETS.md).
export const LOADER_OPTIONS = [['', t('loaderpicker.none'), 'box'], ['fabric', t('common.fabric'), 'puzzle'], ['quilt', t('loaderpicker.quilt'), 'layers'], ['forge', t('loaderpicker.forge'), 'wrench'], ['neoforge', t('loaderpicker.neoforge'), 'zap']];
export const loaderName = (id) => LOADER_OPTIONS.find(([v]) => v === id)?.[1] ?? id;

const label = (b) => [b.version, b.recommended ? t('loaderpicker.recommended') : '', b.stable ? '' : t('loaderpicker.unstable')].filter(Boolean).join(' ');

// Fills `host` with the builds of `loader` for Minecraft `mc`; reports the chosen build ('' if none).
// isCurrent() lets the caller drop an answer that arrived after the choice changed.
export async function drawBuilds(host, { loader, mc, current = '', onChange, isCurrent = () => true }) {
  host.className = 'skeleton dialog-sk';
  host.replaceChildren();
  onChange('');
  let res;
  try {
    res = await api.list_loader_versions(loader, mc, false);
  } catch (e) {
    if (!isCurrent()) return;
    host.className = '';
    host.replaceChildren(h('p', { class: 'badge-bad' }, e.message),
      h('button', { class: 'btn btn-sm', type: 'button', onclick: () => drawBuilds(host, { loader, mc, current, onChange, isCurrent }) }, t('common.try_again')));
    return;
  }
  if (!isCurrent()) return;
  host.className = '';
  const rows = res.versions;
  if (!rows.length) {
    host.replaceChildren(h('p', { class: 'dim' }, t('loaderpicker.loadername_has_no_build_for_minecraft', { loaderName: loaderName(loader), mc })));
    return;
  }
  const pick = rows.find((b) => b.version === current) ?? rows.find((b) => b.recommended) ?? rows[0];
  host.replaceChildren(
    select({ name: 'loader-build', label: `${loaderName(loader)} version`, options: rows.map((b) => [b.version, label(b)]), value: pick.version, onChange }),
    ...(res.stale ? [h('p', { class: 'dim' }, t('loaderpicker.could_not_reach_the_loader_service'))] : []));
  onChange(pick.version);
}
