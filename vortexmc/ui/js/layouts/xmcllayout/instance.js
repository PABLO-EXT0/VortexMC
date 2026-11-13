// XMCL layout's instance page. VortexMC's page builds everything (plate, tabs, views); this dresses it as XMCL's:
// the big title with the Version / Playtime / Last played strip, XMCL's header buttons, the Launch pill with its gear,
// the content card on Overview, and VortexMC's tabs as XMCL's "Instance settings" menu down the left (CSS).
import vortexInstance, { instanceHooks } from '../../pages/instance.js';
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
import { projectIcon } from '../../components/contentcard.js';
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
  const none = (p, empty) => p.then((v) => v, () => empty);
  // One read feeds the small card and the expanded dashboard.
  const data = Promise.all([
    none(instance.loader ? api.list_mods(instance.id).then((r) => r.mods.filter((m) => m.enabled !== false)) : Promise.resolve([]), []),
    api.packs_view(instance.id).catch(() => ({ resource: [], active: '' })),
    none(api.list_worlds(instance.id).then((w) => w.length), 0),
    none(api.list_screenshots(instance.id, 4), []),
  ]);
  data.then(([mods, view, worlds]) => list.replaceChildren(
    row('mods', 'extension', t('xmcllayout.mods_enabled', { count: mods.length }), () => open('mods')),   // i18n-ok: icon name
    row('resourcepacks', 'palette', t('xmcllayout.resource_packs_enabled', { count: view.resource.filter((r) => r.enabled).length }), packs),   // i18n-ok: icon name
    row('shaderpacks', 'gradient', view.active ? t('xmcllayout.shader_active', { name: view.active }) : t('xmcllayout.no_shader'), packs),   // i18n-ok: icon name
    row('worlds', 'map', t('xmcllayout.worlds_count', { count: worlds }), () => open('worlds'))));   // i18n-ok: icon name
  const card = h('section', { class: 'xm-content-card', 'aria-label': t('instance.content') }, banner(instance), h('h3', { class: 'xm-content-title' }, t('instance.content')), list);
  return { card, dash: dashboard(instance, data, open, packs) };
}

// XMCL's expanded overview: Mods, Saves, Shader Pack and Resource Packs as cards, then the screenshot gallery.
// It replaces the small card when the arrow is pressed or the window is too short for the card (css).
function dashboard(instance, data, open, packs) {
  const id = encodeURIComponent(instance.id);
  const install = h('a', { class: 'xm-x-install', href: `#/discover?instance=${id}` }, mi('download'), h('span', {}, t('common.install')));   // i18n-ok: icon name
  const card = (key, glyph, title, text, body, go) => h('section', { class: 'xm-x-card', dataset: { key } },
    h('button', { class: 'xm-x-head', type: 'button', onclick: go }, mi(glyph), h('span', { class: 'xm-x-title' }, title)),
    h('p', { class: 'xm-x-text' }, text), body ?? null, install.cloneNode(true));
  const el = h('div', { class: 'xm-dash' });
  data.then(([mods, view, worlds, shots]) => {
    const icons = h('div', { class: 'xm-x-icons' }, mods.slice(0, 24).map((m) => projectIcon({ source: m.source, id: m.project_id || m.path, title: m.title, icon: m.icon }, 'xm-x-icon')));
    const gallery = h('section', { class: 'xm-x-card xm-x-gallery', dataset: { key: 'gallery' } },
      h('div', { class: 'xm-x-head' }, mi('photo_library'), h('span', { class: 'xm-x-title' }, t('xmcllayout.screenshot_gallery'))),   // i18n-ok: icon name
      shots.length ? h('div', { class: 'xm-x-shots' }, shots.map((s) => h('img', { src: s.url, alt: '', loading: 'lazy' }))) : h('p', { class: 'xm-x-text' }, t('xmcllayout.no_screenshots')),
      h('button', { class: 'btn btn-sm', type: 'button', onclick: () => open('screenshots') }, mi('photo_camera'), t('xmcllayout.screenshot_manager')));   // i18n-ok: icon name
    el.replaceChildren(
      card('mods', 'extension', t('common.mods'), t('xmcllayout.mods_enabled', { count: mods.length }), icons, () => open('mods')),   // i18n-ok: icon name
      card('saves', 'map', t('xmcllayout.saves'), t('xmcllayout.worlds_count', { count: worlds }), null, () => open('worlds')),   // i18n-ok: icon name
      card('shader', 'gradient', t('xmcllayout.shader_pack'), view.active ? t('xmcllayout.shader_active', { name: view.active }) : t('xmcllayout.no_shader'), null, packs),   // i18n-ok: icon name
      card('resourcepacks', 'palette', t('xmcllayout.resource_packs'), t('xmcllayout.resource_packs_enabled', { count: view.resource.filter((r) => r.enabled).length }), null, packs),   // i18n-ok: icon name
      gallery);
  });
  return el;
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
function dressSettings(stack, instance, redraw) {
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
  let name = null;
  // Runs while VortexMC builds the Settings tab, so the extra cards are there from its first frame.
  instanceHooks.settings = (el, ctx) => dressSettings(el, ctx.instance, () => { if (name) name.textContent = ctx.instance.name; });
  const stop = await vortexInstance(host, args);
  const plate = host.querySelector('.inst-plate');
  if (!plate) { instanceHooks.settings = null; return stop; }   // "instance not found": VortexMC's own empty state
  const instance = await api.get_instance(args.query.id);
  const bar = host.querySelector('.inst-tabs');
  const open = (tab) => bar.querySelector(`[data-key="instance-${tab}"]`)?.click();
  host.classList.add('xm-instance');
  bar.dataset.xmTitle = t('xmcllayout.instance_settings');
  bar.append(h('div', { class: 'xm-menu-foot' }, h('span', {}, `Minecraft ${instance.mc_version}`)));   // i18n-ok: product name
  name = h('div', { class: 'xm-menu-name' }, instance.name);
  bar.prepend(name);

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
  const { card, dash } = contentCard(instance, open);
  // The arrow swaps the small card and the dashboard. With no choice made yet, css picks by window height (short window: dashboard).
  const arrow = (glyph, label, to) => h('button', { class: 'xm-x-toggle', type: 'button', 'aria-label': label, dataset: { key: `content-${to}` }, onclick: () => { host.dataset.card = to; } }, mi(glyph));
  card.append(arrow('open_in_full', t('xmcllayout.expand_content'), 'expanded'));   // i18n-ok: icon name
  const area = h('div', { class: 'xm-overview-extra' }, card, h('div', { class: 'xm-dash-wrap' }, arrow('close_fullscreen', t('xmcllayout.collapse_content'), 'compact'), dash));   // i18n-ok: icon name
  // The card belongs to Overview; that view is built on first show, so wait for it when the page opened on another tab.
  if (overview) overview.append(area);
  else bar.addEventListener('click', function add() { const o = host.querySelector('.inst-panel [data-view="overview"]'); if (o) { o.append(area); bar.removeEventListener('click', add); } });
  return () => { instanceHooks.settings = null; stop?.(); };
}
