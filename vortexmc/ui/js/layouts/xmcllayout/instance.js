// XMCL layout's instance page. VortexMC's page builds everything (plate, tabs, views); this dresses it as XMCL's:
// the big title with the Version / Playtime / Last played strip, XMCL's header buttons, the Launch pill with its gear,
// the content card on Overview, and VortexMC's tabs as XMCL's "Instance settings" menu down the left (CSS).
import vortexInstance from '../../pages/instance.js';
import { api } from '../../api.js';
import { h } from '../../components/dom.js';
import { tooltip } from '../../components/tooltip.js';
import { formatWhen } from '../../components/format.js';
import { formatPlaytime } from '../../pages/instances/card.js';
import { LOADER_OPTIONS, loaderName } from '../../components/loaderpicker.js';
import { icon } from '../../components/icons.js';
import { openLoaderPicker } from '../../pages/instance/loader.js';
import { serversCard } from '../../pages/instance/servers.js';
import { playButton } from '../../components/play.js';
import { toast } from '../../components/toast.js';
import { t } from '../../i18n.js';
import { mi } from './index.js';

const fail = (e) => toast.error(e.message);

function headButton(key, glyph, label, onclick) {
  const b = h('button', { class: 'xm-head-btn', type: 'button', 'aria-label': label, dataset: { key }, onclick }, mi(glyph));
  tooltip(b, label);
  return b;
}
const meta = (glyph, label, value) => h('div', { class: 'xm-meta' }, mi(glyph), h('div', {}, h('span', { class: 'xm-overline' }, label), h('span', { class: 'xm-meta-value' }, value)));

// XMCL's content card: what the instance holds, each row leading to where VortexMC manages it, with Install beside it.
function contentCard(instance, open) {
  const id = encodeURIComponent(instance.id);
  const list = h('div', { class: 'xm-content-rows' });
  const row = (key, glyph, text, go) => h('div', { class: 'xm-content-row', dataset: { key } },
    h('button', { class: 'xm-content-open', type: 'button', onclick: go }, mi(glyph), h('span', {}, text)),
    h('a', { class: 'xm-content-install', href: `#/discover?instance=${id}`, 'aria-label': `${t('common.install')}: ${text}` }, h('span', {}, t('common.install')), mi('download')));   // i18n-ok: icon name
  const packs = () => { location.hash = `#/packs?id=${id}`; };
  const count = (p) => p.then((n) => n, () => 0);
  Promise.all([
    count(instance.loader ? api.list_mods(instance.id).then((r) => r.mods.filter((m) => m.enabled !== false).length) : Promise.resolve(0)),
    api.packs_view(instance.id).catch(() => ({ resource: [], active: '' })),
    count(api.list_worlds(instance.id).then((w) => w.length)),
  ]).then(([mods, view, worlds]) => list.replaceChildren(
    row('mods', 'extension', t('xmcllayout.mods_enabled', { count: mods }), () => open('mods')),   // i18n-ok: icon name
    row('resourcepacks', 'palette', t('xmcllayout.resource_packs_enabled', { count: view.resource.filter((r) => r.enabled).length }), packs),   // i18n-ok: icon name
    row('shaderpacks', 'gradient', view.active ? t('xmcllayout.shader_active', { name: view.active }) : t('xmcllayout.no_shader'), packs),   // i18n-ok: icon name
    row('worlds', 'map', t('xmcllayout.worlds_count', { count: worlds }), () => open('worlds'))));   // i18n-ok: icon name
  return h('section', { class: 'xm-content-card', 'aria-label': t('instance.content') }, banner(instance), h('h3', { class: 'xm-content-title' }, t('instance.content')), list);
}

// XMCL's "Versions" card: the loader as tiles, then Minecraft and the loader's version. Picking a tile opens VortexMC's loader picker (same logic).
function versionsCard(instance, redraw) {
  const onChanged = (saved) => { Object.assign(instance, saved); redraw(); };
  const tiles = h('div', { class: 'xm-loader-tiles', role: 'group', 'aria-label': t('common.mod_loader') }, LOADER_OPTIONS.map(([id, name, glyph]) => {
    const b = h('button', { class: 'xm-loader-tile', type: 'button', 'aria-pressed': String((instance.loader || '') === id), dataset: { key: `versions-${id || 'none'}` },
      onclick: (e) => openLoaderPicker(instance, onChanged, e.currentTarget) }, icon(glyph, 24), h('span', {}, name));
    return b;
  }));
  const row = (title, text) => h('div', { class: 'xm-version-row' }, h('div', {}, h('div', { class: 'xm-row-title' }, title), h('div', { class: 'xm-row-hint' }, text)));
  return h('section', { class: 'xm-card xm-versions', dataset: { key: 'xm-versions' } }, h('h3', { class: 'xm-card-title' }, mi('layers'), t('xmcllayout.versions')),   // i18n-ok: icon name
    tiles, row('Minecraft', instance.mc_version),   // i18n-ok: product name
    instance.loader ? row(loaderName(instance.loader), instance.loader_version) : null);
}

// XMCL's General page is one scroll of cards: Versions and Server List come from VortexMC's own pieces, added under the settings sheets.
function dressSettings(host, instance, redraw) {
  const view = host.querySelector('.inst-panel [data-view="settings"]');
  if (!view || view.dataset.xm) return;
  view.dataset.xm = '1';
  const stack = view;
  if (instance.type !== 'horizon') {
    stack.querySelector('.inst-sheet')?.after(versionsCard(instance, redraw));
    const servers = serversCard(instance);
    stack.querySelector('.inst-danger')?.before(servers.el);
  }
}

// The Overview banner: the latest screenshots, with arrows.
function banner(instance) {
  const img = h('img', { class: 'xm-banner-img', alt: '', hidden: true });
  const prev = h('button', { class: 'xm-banner-nav is-prev', type: 'button', 'aria-label': t('common.previous'), hidden: true }, mi('chevron_left'));   // i18n-ok: icon name
  const next = h('button', { class: 'xm-banner-nav is-next', type: 'button', 'aria-label': t('common.next'), hidden: true }, mi('chevron_right'));   // i18n-ok: icon name
  const el = h('div', { class: 'xm-banner', hidden: true }, img, prev, next);
  api.list_screenshots(instance.id).then((rows) => {
    const shots = rows.slice(0, 12);
    if (!shots.length) return;
    let at = 0;
    const show = (i) => { at = (i + shots.length) % shots.length; img.src = shots[at].url; };
    prev.onclick = () => show(at - 1);
    next.onclick = () => show(at + 1);
    show(0);
    img.hidden = el.hidden = false;
    prev.hidden = next.hidden = shots.length < 2;
  }).catch(() => {});
  return el;
}

export default async function mount(host, args) {
  const stop = await vortexInstance(host, args);
  const plate = host.querySelector('.inst-plate');
  if (!plate) return stop;   // "instance not found": VortexMC's own empty state
  const instance = await api.get_instance(args.query.id);
  const bar = host.querySelector('.inst-tabs');
  const open = (tab) => bar.querySelector(`[data-key="instance-${tab}"]`)?.click();
  host.classList.add('xm-instance');
  bar.dataset.xmTitle = t('xmcllayout.instance_settings');
  bar.append(h('div', { class: 'xm-menu-foot' }, h('span', {}, `Minecraft ${instance.mc_version}`)));   // i18n-ok: product name
  const name = h('div', { class: 'xm-menu-name' }, instance.name);
  bar.prepend(name);
  const redraw = () => { name.textContent = instance.name; };
  const panel = host.querySelector('.inst-panel');
  const watch = new MutationObserver(() => dressSettings(host, instance, redraw));
  if (panel) { watch.observe(panel, { childList: true, subtree: true }); dressSettings(host, instance, redraw); }

  const version = instance.loader ? `${instance.mc_version}-${instance.loader}${instance.loader_version}` : instance.mc_version;
  plate.querySelector('.inst-plate-text').append(h('div', { class: 'xm-meta-strip' },
    meta('label', t('common.version'), version),   // i18n-ok: icon name
    instance.loader ? meta('extension', t('common.mod_loader'), `${loaderName(instance.loader)} ${instance.loader_version}`) : null,   // i18n-ok: icon name
    meta('schedule', t('instance_overview.time_played'), instance.playtime_s ? formatPlaytime(instance.playtime_s) : t('xmcllayout.never_played')),   // i18n-ok: icon name
    meta('update', t('instance_overview.last_played'), instance.last_played ? formatWhen(instance.last_played) : t('xmcllayout.never_played'))));   // i18n-ok: icon name

  const acts = plate.querySelector('.inst-plate-acts');
  const play = playButton(instance, { idleLabel: t('home_launch.launch') });   // the same button, with XMCL's word
  acts.querySelector('.btn-play').remove();
  const gear = h('button', { class: 'xm-launch-gear', type: 'button', 'aria-label': t('xmcllayout.instance_settings'), dataset: { key: 'launch-settings' }, onclick: () => open('settings') }, mi('settings'));   // i18n-ok: icon name
  tooltip(gear, t('xmcllayout.instance_settings'));
  acts.append(h('div', { class: 'xm-launch' }, play, gear));
  acts.prepend(
    headButton('screenshots', 'photo_camera', t('instance_screenshots.screenshots'), () => open('screenshots')),   // i18n-ok: icon name
    headButton('log', 'subtitles', t('instance_console.console'), () => open('console')),   // i18n-ok: icon name
    headButton('folder', 'folder', t('instance.open_folder'), () => api.open_instance_folder(instance.id).catch(fail)),   // i18n-ok: icon name
    instance.type === 'horizon' ? null : headButton('share', 'share', t('common.export'), () => import('../../pages/instance/export.js').then((m) => m.exportDialog(instance)).catch(fail)));   // i18n-ok: icon name

  const overview = host.querySelector('.inst-panel [data-view="overview"]');
  const card = contentCard(instance, open);
  // The card belongs to Overview; that view is built on first show, so wait for it when the page opened on another tab.
  if (overview) overview.append(card);
  else bar.addEventListener('click', function add() { const o = host.querySelector('.inst-panel [data-view="overview"]'); if (o) { o.append(card); bar.removeEventListener('click', add); } });
  return () => { watch.disconnect(); stop?.(); };
}
