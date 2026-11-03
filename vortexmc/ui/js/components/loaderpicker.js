// Loader choice shared by the new-instance dialog and the instance page.
import { api } from '../api.js';
import { h } from './dom.js';
import { select } from './controls.js';

export const LOADER_OPTIONS = [['', 'None'], ['fabric', 'Fabric'], ['quilt', 'Quilt'], ['forge', 'Forge'], ['neoforge', 'NeoForge']];
export const loaderName = (id) => LOADER_OPTIONS.find(([v]) => v === id)?.[1] ?? id;

const label = (b) => `${b.version}${b.recommended ? ' (recommended)' : ''}${b.stable ? '' : ' (unstable)'}`;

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
      h('button', { class: 'btn btn-sm', type: 'button', onclick: () => drawBuilds(host, { loader, mc, current, onChange, isCurrent }) }, 'Try again'));
    return;
  }
  if (!isCurrent()) return;
  host.className = '';
  const rows = res.versions;
  if (!rows.length) {
    host.replaceChildren(h('p', { class: 'dim' }, `${loaderName(loader)} has no build for Minecraft ${mc}.`));
    return;
  }
  const pick = rows.find((b) => b.version === current) ?? rows.find((b) => b.recommended) ?? rows[0];
  host.replaceChildren(
    select({ name: 'loader-build', label: `${loaderName(loader)} version`, options: rows.map((b) => [b.version, label(b)]), value: pick.version, onChange }),
    ...(res.stale ? [h('p', { class: 'dim' }, 'Could not reach the loader service, showing the saved list.')] : []));
  onChange(pick.version);
}
