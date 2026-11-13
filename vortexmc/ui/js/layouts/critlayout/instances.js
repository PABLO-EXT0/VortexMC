// Crit layout's Instances page: a title, the grid/list switch, Import and New; then one card or row per instance. Crit has no
// instance page, so everything an instance can do is a button here or an item in its menu, each opening a modal (modals.js).
// The same page module draws the New instance and Import views (create.js, import.js), as Crit does in place.
import { api } from '../../api.js';
import { store } from '../../store.js';
import { commit, currentUi } from '../../theme.js';
import { banner } from '../../components/ui.js';
import { contextMenu, menuButton } from '../../components/menu.js';
import { instanceLabel, playButton } from '../../components/play.js';
import { loaderName } from '../../components/loaderpicker.js';
import { removeInstance } from '../../components/removal.js';
import { toast } from '../../components/toast.js';
import { pickInstanceIcon, renameInstance } from '../../components/instance_icon.js';
import { formatPlaytime } from '../../pages/instances/card.js';
import { t } from '../../i18n.js';
import { h, icon, button, iconButton, segmented, instanceFace } from './kit.js';
import { currentOf, setPick } from './current.js';
import { statusLine } from './status.js';
import { openAddons, openConsole, openScreenshots, openFeature, featureLabel } from './modals.js';

const fail = (e) => toast.error(e.message);
const sub = (i) => (i.type === 'horizon' ? instanceLabel(i) : `${i.loader ? loaderName(i.loader) : t('instance_card.vanilla')} ${i.mc_version}`);
const meta = (i) => `${i.mc_version} · ${i.type === 'horizon' ? t('common.horizon') : i.loader ? `${loaderName(i.loader)} ${i.loader_version ?? ''}`.trim() : t('instance_card.vanilla')}`;

// The ⋮ menu (Crit: Rename, Change icon, View addons, Open console, Open game folder, Delete), then VortexMC's own instance
// features, each opening a modal in the same frame.
export function menuItems(i, { onRemoved, onChanged }) {
  const feature = (key, ic) => ({ label: featureLabel(key), icon: ic, onSelect: () => openFeature(key, i, { onChanged }) });
  return [
    { label: t('instance_icon.rename'), icon: 'pencil', onSelect: async () => { if (await renameInstance(i)) onChanged(); } },
    { label: t('instance_icon.change_icon'), icon: 'image', onSelect: async () => { if (await pickInstanceIcon(i)) onChanged(); } },
    { label: t('critlayout.view_addons'), icon: 'list', onSelect: () => openAddons(i) },
    { label: t('critlayout.open_console'), icon: 'terminal', onSelect: () => openConsole(i) },
    { label: t('critlayout.open_game_folder'), icon: 'folder-open', onSelect: () => api.open_instance_folder(i.id).catch(fail) },
    { separator: true },
    feature('health', 'activity'), feature('settings', 'sliders-horizontal'), feature('worlds', 'globe'), feature('packs', 'image'), feature('content', 'package'), feature('appearance', 'palette'),
    { separator: true },
    { label: t('common.delete'), icon: 'trash-2', danger: true, onSelect: async () => { if (await removeInstance(i, () => {})) onRemoved(i); } },
  ];
}

function play(i, label) {
  const b = playButton(i, { primary: false, idleLabel: label });
  b.classList.add('cr-play');
  return b;
}

function card(i, ctx) {
  const status = statusLine(i);
  const check = h('span', { class: 'cr-check', 'aria-hidden': 'true' }, icon('check', 22));
  const more = iconButton({ ic: 'ellipsis-vertical', label: t('home_side.more_for_name', { name: i.name }) });
  more.classList.add('cr-more-btn');
  menuButton(more, () => menuItems(i, ctx), { label: t('home_side.more_for_name', { name: i.name }), align: 'end', search: false, className: 'cr-menu' });
  const stat = h('div', { class: 'cr-icard-stat' }, status.el, i.playtime_s >= 60 ? h('span', {}, `· ${formatPlaytime(i.playtime_s)}`) : null);
  const el = h('article', { class: 'cr-icard', dataset: { id: i.id } },
    check,
    h('div', { class: 'cr-icard-top' }, h('span', { class: 'cr-tile' }, instanceFace(i, 29)),
      h('div', { class: 'cr-icard-meta' }, h('h3', { class: 'cr-iname', title: i.name }, i.name), h('p', { class: 'cr-isub' }, sub(i)), stat)),
    h('div', { class: 'cr-icard-bar' }, play(i, t('common.play')),
      button({ ic: 'puzzle', label: t('common.mods'), onclick: () => openAddons(i), dataset: { key: 'mods' } }),
      button({ ic: 'image', label: t('instance_screenshots.screenshots'), onclick: () => openScreenshots(i), dataset: { key: 'screenshots' } }), more));
  el.addEventListener('click', (e) => { if (!e.target.closest('button, a, [role=menuitem]')) ctx.select(i); });
  return { el, draw: status.draw };
}

function row(i, ctx) {
  const status = statusLine(i);
  const rowEl = h('div', { class: 'cr-irow', dataset: { id: i.id } },
    h('button', { class: 'cr-tile cr-tile-btn', type: 'button', title: t('instance_icon.change_icon'), 'aria-label': t('instance_icon.change_icon'), dataset: { key: 'icon' }, onclick: async () => { if (await pickInstanceIcon(i)) ctx.onChanged(); } }, instanceFace(i, 20)),
    h('div', { class: 'cr-irow-main' }, h('div', { class: 'cr-iname', title: i.name }, i.name),
      h('div', { class: 'cr-irow-meta' }, h('span', {}, meta(i)), status.el, i.playtime_s >= 60 ? h('span', {}, formatPlaytime(i.playtime_s)) : null)),
    h('div', { class: 'cr-irow-acts' }, play(i, t('home_launch.launch')),
      iconButton({ ic: 'image', label: t('critlayout.view_screenshots'), onclick: () => openScreenshots(i), dataset: { key: 'screenshots' } }),
      iconButton({ ic: 'list', label: t('critlayout.view_addons'), onclick: () => openAddons(i), dataset: { key: 'addons' } }),
      iconButton({ ic: 'terminal', label: t('critlayout.open_console'), onclick: () => openConsole(i), dataset: { key: 'console' } }),
      iconButton({ ic: 'folder-open', label: t('critlayout.open_game_folder'), onclick: () => api.open_instance_folder(i.id).catch(fail), dataset: { key: 'folder' } }),
      iconButton({ ic: 'trash-2', label: t('critlayout.delete_instance'), onclick: async () => { if (await removeInstance(i, () => {})) ctx.onRemoved(i); }, dataset: { key: 'delete' } })));
  // The row's menu is the right-click menu, so VortexMC's extra features are one gesture away in this view too.
  contextMenu(rowEl, () => menuItems(i, ctx), { label: t('home_side.more_for_name', { name: i.name }) });
  return { el: rowEl, draw: status.draw };
}

export default async function mount(host, { query }) {
  if (query.view === 'new') return (await import('./create.js')).default(host, { query });
  if (query.view === 'import') return (await import('./import.js')).default(host, { query });
  const { instances, broken } = await api.list_instances();
  const st = { view: currentUi().instances_view === 'list' ? 'list' : 'grid', list: instances };
  const body = h('div', { class: 'cr-ilist' });
  let parts = [];
  const mark = () => {
    const cur = currentOf(st.list)?.id;
    for (const p of parts) p.el.classList.toggle('is-current', p.el.dataset.id === cur);
  };
  const ctx = {
    select: (i) => { setPick(i.id); mark(); document.querySelector('.cr-rail')?.dispatchEvent(new CustomEvent('cr-select')); },
    onRemoved: (i) => { st.list = st.list.filter((x) => x.id !== i.id); draw(); },
    onChanged: async () => { st.list = (await api.list_instances()).instances; draw(); document.querySelector('.cr-rail')?.dispatchEvent(new CustomEvent('cr-redraw')); },
  };
  function draw() {
    parts = st.list.map((i) => (st.view === 'list' ? row(i, ctx) : card(i, ctx)));
    body.dataset.view = st.view;
    body.replaceChildren(...parts.map((p) => p.el),
      ...(st.view === 'grid' ? [h('a', { class: 'cr-icreate', href: '#/instances?view=new' }, icon('plus', 34), h('span', {}, t('critlayout.create_instance')))] : []));
    mark();
  }
  const seg = segmented({ name: 'instances-view', label: t('instances.view'), items: [['grid', '', 'layout-grid'], ['list', '', 'list']], value: st.view,
    onChange: (v) => { st.view = v; commit({ instances_view: v }); draw(); } });
  for (const b of seg.el.children) b.setAttribute('aria-label', t(b.dataset.value === 'grid' ? 'instances.view_grid' : 'instances.view_list'));
  host.append(
    h('div', { class: 'cr-phead' }, h('div', {}, h('h2', { class: 'cr-title' }, t('common.instances')), h('p', { class: 'cr-sub' }, t('critlayout.instances_sub'))),
      h('div', { class: 'cr-pacts' }, seg.el,
        button({ ic: 'download', label: t('instances.import'), onclick: () => { location.hash = '#/instances?view=import'; }, dataset: { key: 'import' } }),
        button({ ic: 'plus', label: t('critlayout.new'), kind: 'primary', onclick: () => { location.hash = '#/instances?view=new'; }, dataset: { key: 'new' } }))),
    ...(broken.length ? [banner({ kind: 'warning', title: t('instances.some_instance_folders_could_not_be'), body: broken.join(', ') })] : []), body);
  draw();
  // Each card or row follows its game; one watcher for the page.
  const redraw = () => { for (const p of parts) p.draw(); };
  const offs = [store.select((s) => s.games, redraw), store.select((s) => s.tasks, redraw), store.select((s) => s.health, redraw)];
  return () => offs.forEach((off) => off());
}
