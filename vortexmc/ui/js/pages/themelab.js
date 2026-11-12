// Theme Lab (#/themelab, linked from Settings > About): the token system at work. Pick a look and see it at once, give a
// page its own accent, flip Lite and reduced motion, move a theme in or out as JSON, read the live token values.
// Looks preview without saving (like the gallery) and the page puts the saved one back when you leave.
import { h } from '../components/dom.js';
import { pageHeader, button } from '../components/ui.js';
import { field as setting, select, toggle } from '../components/controls.js';
import { colorField } from '../components/colorpicker.js';
import { block } from './design/kit.js';
import { transfer } from './settings/theme.js';
import { ROUTES } from '../routes.js';
import { BASES, PRESETS, THEME_KEYS } from '../presets.js';
import { allPresets, presetValues, setPageAccent } from '../preset_engine.js';
import { commit, currentUi, preview } from '../theme.js';
import { t } from '../i18n.js';

const GROUP = () => ({ color: t('lab.group_color'), type: t('lab.group_type'), space: t('lab.group_space'), shape: t('lab.group_shape'),
  blur: t('lab.group_blur'), shadow: t('lab.group_shadow'), motion: t('lab.group_motion') });
const TOKENS = {
  color: ['--bg', '--surface-1', '--surface-2', '--border', '--text-1', '--text-2', '--accent', '--status-danger', '--status-success'],
  type: ['--font-sans', '--fs-md', '--fs-xl', '--lh-base'],
  space: ['--space-2', '--space-4', '--space-5', '--control-h'],
  shape: ['--radius-sm', '--radius-md', '--radius-lg'],
  blur: ['--glass-blur', '--overlay-blur', '--bg-blur'],
  shadow: ['--shadow-1', '--shadow-3'],
  motion: ['--dur-2', '--dur-3', '--motion-scale', '--ease-out'],
};

function tokenTable() {
  const style = getComputedStyle(document.documentElement);
  const names = GROUP();
  const rows = Object.entries(TOKENS).flatMap(([group, list]) => list.map((n) => h('tr', {},
    h('td', { class: 'dim' }, names[group]), h('td', {}, h('code', {}, n)),
    h('td', {}, group === 'color' ? h('span', { class: 'gx-chip', style: { background: `var(${n})`, display: 'inline-block', width: '32px', height: '16px', verticalAlign: 'middle', marginRight: '8px' } }) : null,
      h('code', { class: 'num' }, style.getPropertyValue(n).trim() || '-')))));
  return h('table', { class: 'table' }, h('tbody', {}, rows));
}

export default function mount(host) {
  const ui = currentUi();
  const saved = { ...Object.fromEntries(THEME_KEYS.map((k) => [k, ui[k]])), theme_id: ui.theme_id };
  let tokens = tokenTable();
  const redraw = () => { const next = tokenTable(); tokens.replaceWith(next); tokens = next; };
  const show = (patch) => { preview(patch); requestAnimationFrame(redraw); };

  const looks = [...BASES.map((b) => [b.id, b.name]), ...allPresets(ui).map((p) => [`p:${p.id}`, p.name])];
  const pick = select({ name: 'lab-look', label: t('lab.look'), value: ui.theme, options: looks, onChange: (v) => {
    const p = v.startsWith('p:') ? allPresets(currentUi()).find((x) => x.id === v.slice(2)) : null;
    show(p ? presetValues(p) : { theme: v, colors: {}, theme_id: v });
  } });

  const pages = ROUTES.filter((r) => r.nav !== false).map((r) => [r.id, r.label]);
  let pageId = pages[0][0];
  const accent = () => colorField({ name: 'lab-page-accent', label: t('lab.page_accent'), value: currentUi().page_accents?.[pageId] ?? currentUi().accent,
    onChange: (hex) => { setPageAccent(pageId, hex); requestAnimationFrame(redraw); } });
  const swap = () => { const next = accent().el; swatch.replaceWith(next); swatch = next; };
  let swatch = accent().el;
  const pagePick = select({ name: 'lab-page', label: t('lab.page'), value: pageId, options: pages, onChange: (v) => { pageId = v; swap(); } });

  const flag = (name, label) => setting(label, toggle({ name, label, checked: Boolean(ui[name]), onChange: (on) => { commit({ [name]: on }); requestAnimationFrame(redraw); } }));

  host.append(
    pageHeader({ title: t('lab.title'), subtitle: t('lab.subtitle') }),
    block(t('lab.themes'), t('lab.themes_note'), h('div', { class: 'row' }, pick, button({ label: t('lab.save_this_look'), variant: 'primary', onclick: () => { const look = Object.fromEntries(THEME_KEYS.map((k) => [k, currentUi()[k]])); commit({ ...look, preset_id: '' }); Object.assign(saved, look); } }))),
    block(t('lab.page_accents'), t('lab.page_accents_note'), h('div', { class: 'row' }, pagePick, swatch,
      button({ label: t('lab.clear'), variant: 'ghost', onclick: () => { setPageAccent(pageId, ''); swap(); } }))),
    block(t('lab.presets'), t('lab.presets_note'), flag('lite', t('lab.lite')), flag('reduced_motion', t('lab.reduced_motion'))),
    block(t('lab.transfer'), t('lab.transfer_note'), transfer(ui, () => {})),
    block(t('lab.tokens'), t('lab.tokens_note'), tokens));
  return () => preview(saved);
}
