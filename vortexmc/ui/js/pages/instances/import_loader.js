// Import review: which Minecraft and loader the instance will use. Filled in from what the folder says about itself
// (its launcher, its logs, its mod jars); every part can be changed before importing.
import { h } from '../../components/dom.js';
import { select } from '../../components/controls.js';
import { LOADER_OPTIONS, drawBuilds, loaderName } from '../../components/loaderpicker.js';
import { t } from '../../i18n.js';

const FROM = { stated: 'import.loader_from_stated', mods: 'import.loader_from_mods', folder: 'import.loader_from_folder' };
const MC_FROM = { mods: 'import.mc_from_mods' };

// `choice` is the answer the wizard sends: {mc, loader, build}. It starts as what the review found.
export function loaderSection(r, choice) {
  choice.mc = r.mc_version || '';
  choice.loader = r.loader || '';
  choice.build = r.loader_version || '';
  const host = h('div', {});
  let turn = 0;
  const redraw = () => {
    const mine = ++turn;
    if (!choice.loader) { host.replaceChildren(); choice.build = ''; return; }
    if (!choice.mc) { host.replaceChildren(h('p', { class: 'dim' }, t('import.loader_needs_minecraft'))); return; }
    drawBuilds(host, { loader: choice.loader, mc: choice.mc, current: choice.build, onChange: (v) => { choice.build = v; }, isCurrent: () => mine === turn });
  };
  const mcInput = h('input', { class: 'input', type: 'text', maxlength: 64, value: choice.mc, placeholder: t('packreview.for_example_1_21_1'), 'aria-label': t('common.minecraft_version'),
    onchange: (e) => { choice.mc = e.target.value.trim(); choice.build = ''; redraw(); } });
  const loaderBox = select({ name: 'import-loader', label: t('packreview.loader'), options: LOADER_OPTIONS, value: choice.loader, onChange: (v) => { choice.loader = v; choice.build = ''; redraw(); } });
  const counts = r.detected?.counts ?? {};
  const notes = [];
  if (r.loader && FROM[r.loader_from]) {
    notes.push(t(FROM[r.loader_from], { loader: loaderName(r.loader), count: counts[r.loader] ?? 0, total: r.detected?.mods_read ?? 0 }));
  } else if (!r.loader) notes.push(t('import.loader_not_found'));
  if (MC_FROM[r.mc_from]) notes.push(t(MC_FROM[r.mc_from], { mc: r.mc_version }));
  const node = h('div', { class: 'stack' }, h('h3', {}, t('import.game_and_loader')), ...notes.map((n) => h('p', { class: 'dim' }, n)),
    h('div', { class: 'row' }, h('label', { class: 'stack' }, h('span', { class: 'dim' }, t('common.minecraft_version')), mcInput), h('div', { class: 'stack' }, h('span', { class: 'dim' }, t('packreview.loader')), loaderBox)),
    host);
  redraw();
  return node;
}
