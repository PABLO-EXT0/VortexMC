// Discover for a Horizon instance: Horizon's own registry, the only source that applies. Java mods do not run on Horizon.
// Installing only places files. Native mods then wait for one prepare run, however many were added.
import { api } from '../../api.js';
import { h } from '../../components/dom.js';
import { icon } from '../../components/icons.js';
import { contentCard } from '../../components/contentcard.js';
import { select, tabs } from '../../components/controls.js';
import { textInput } from '../../components/inputs.js';
import { skyline } from '../../components/skyline.js';
import { instanceLabel } from '../../components/play.js';
import { badge, banner } from '../../components/ui.js';
import { emptyState } from '../../components/states.js';
import { toast } from '../../components/toast.js';
import { waitTask } from '../../components/waittask.js';
import { installListedPack } from '../instance/horizon_pack.js';
import { t } from '../../i18n.js';

const KINDS = [['', t('horizon_native.kind_all')], ['native-mod', t('horizon_native.kind_native')], ['mod', t('horizon_native.kind_content')], ['modpack', t('horizon_native.kind_pack')], ['shader', t('horizon_native.kind_shader')], ['resourcepack', t('packs.resource_packs')]];
const SORTS = [['downloads', t('hmods.sort_downloads')], ['newest', t('hmods.sort_newest')], ['name', t('hmods.sort_name')]];
const DEBOUNCE_MS = 180;
const BUILD_STATES = ['not_built', 'needs_rebuild'];
let queue = Promise.resolve();    // one install at a time: they share the instance's mod list

// Installs are shared with the project page.
export function installProject(instance, hit, done) {
  const run = async () => {
    try {
      if (hit.kind === 'modpack') { await installListedPack(instance, hit.id, done); return; }
      const task = await api.horizon_registry_install(instance.id, [hit.id]);
      const end = await waitTask(task.id);
      if (end.state === 'done') toast.success(t('horizon_native.added', { id: hit.title }));
      else if (end.state === 'error') toast.error(end.error);
    } catch (e) { toast.error(e.message); }
    done?.();
  };
  queue = queue.then(run);
  return queue;
}

export function prepareNote(instance) {
  const el = h('div', { class: 'stack' });
  const refresh = async () => {
    try {
      const view = await api.horizon_native_view(instance.id);
      const waiting = view.mods.filter((m) => m.kind === 'native' && m.enabled).length;
      el.replaceChildren(...(BUILD_STATES.includes(view.status.state) ? [banner({ kind: 'info', title: t('hmods.waiting_prepare', { count: waiting }), body: t('hmods.waiting_prepare_body'),
        actions: [h('a', { class: 'btn btn-sm btn-primary', href: `#/instance?id=${encodeURIComponent(instance.id)}&tab=mods` }, icon('wrench'), t('horizon_native.prepare'))] })] : []));
    } catch { el.replaceChildren(); }
  };
  return { el, refresh };
}

export function mountHorizonDiscover(host, instance, kind = '') {
  const state = { query: '', kind: KINDS.some(([k]) => k === kind) ? kind : '', category: '', sort: 'downloads' };
  const nightly = instance.horizon_channel !== 'native';
  const grid = h('div', { class: 'content-grid' });
  const busy = new Set();
  const note = prepareNote(instance);
  const categoryHost = h('div', {});
  let timer = null, seq = 0, hits = [];

  async function install(hit) {
    busy.add(hit.id); draw();
    await installProject(instance, hit);
    busy.delete(hit.id);
    if (host.isConnected) { note.refresh(); load(); }
  }
  const actionFor = (hit) => {
    if (nightly || hit.cannot) return null;
    if (hit.installed) return h('span', { class: 'badge' }, hit.has_update ? t('hmods.update_available') : t('hmods.installed'));
    return h('button', { class: 'btn btn-sm content-install', type: 'button', disabled: busy.has(hit.id) || null, onclick: () => install(hit) }, busy.has(hit.id) ? t('discover.installing') : t('common.install'));
  };
  function card(hit) {
    const notes = h('div', { class: 'native-hit' },
      h('div', { class: 'row' }, hit.official ? badge(t('horizon_native.official'), 'ok') : null, badge(hit.signed ? t('horizon_native.signed') : t('horizon_native.not_signed'), hit.signed ? 'ok' : 'warn'), hit.version ? h('span', { class: 'dim' }, hit.version) : null, hit.license ? h('span', { class: 'dim' }, hit.license) : null),
      h('p', { class: 'dim' }, hit.cannot || hit.permission));
    return contentCard(hit, { foot: notes, actions: [actionFor(hit),
      h('a', { class: 'btn btn-sm btn-ghost', href: `#/horizon-project?instance=${encodeURIComponent(instance.id)}&id=${encodeURIComponent(hit.id)}` }, t('hmods.details'))] });
  }
  const draw = () => grid.replaceChildren(...hits.map(card));
  const drawCategories = (list) => {
    if (!list.includes(state.category)) state.category = '';
    categoryHost.replaceChildren(select({ name: 'hz-category', label: t('hmods.category'), value: state.category, options: [['', t('hmods.all_categories')], ...list.map((c) => [c, c])], onChange: (v) => { state.category = v; load(); } }));
  };

  async function load() {
    const mine = ++seq;
    grid.classList.add('is-stale');
    try {
      const res = await api.horizon_registry_search(instance.id, state.query, state.kind, state.category, state.sort);
      if (mine !== seq) return;
      hits = res.hits;
      drawCategories(res.categories);
      grid.classList.remove('is-stale');
      if (hits.length) draw();
      else grid.replaceChildren(emptyState({ iconName: 'search', title: t('discover.nothing_found'), body: t('horizon_native.registry_nothing') }));
    } catch (e) {
      if (mine !== seq) return;
      grid.classList.remove('is-stale');
      grid.replaceChildren(emptyState({ iconName: 'triangle-alert', tone: 'danger', title: t('discover.search_failed'), body: e.message, action: h('button', { class: 'btn', type: 'button', onclick: load }, t('common.try_again')) }));
    }
  }

  const search = textInput({ name: 'hz-search', label: t('discover_filters.search_2'), placeholder: t('discover_filters.search'), iconName: 'search', clearable: true, type: 'search',
    onInput: (v) => { state.query = v.trim(); clearTimeout(timer); timer = setTimeout(load, DEBOUNCE_MS); } });
  const panel = h('div', { id: 'hz-panel', class: 'disc-results' });
  panel.append(
    h('div', { class: 'disc-context' },
      h('div', { class: 'disc-target-host' }, h('div', { class: 'disc-target' }, h('span', { class: 'disc-target-art' }, skyline(instance.id)),
        h('span', { class: 'disc-target-text' }, h('span', { class: 'disc-target-eyebrow' }, t('horizon_native.registry_intro', { name: instance.name })), h('strong', { class: 'disc-target-name' }, instance.name), h('span', { class: 'dim disc-target-sub' }, instanceLabel(instance))))),
      h('div', { class: 'disc-context-end hz-filters' }, categoryHost, select({ name: 'hz-sort', label: t('hmods.sort'), value: 'downloads', options: SORTS, onChange: (v) => { state.sort = v; load(); } }),
        h('a', { class: 'btn btn-ghost', href: `#/instance?id=${encodeURIComponent(instance.id)}&tab=mods` }, icon('arrow-left'), t('horizon_native.back_to_mods')))),
    ...(nightly ? [banner({ kind: 'info', title: t('channel.mods_off_title'), body: t('channel.registry_off') })] : []),
    note.el, grid);
  host.append(h('div', { class: 'disc disc-horizon' },
    h('div', { class: 'disc-top' }, search, tabs({ name: 'hz-kind', label: t('discover_filters.content_type'), items: KINDS, value: state.kind, panel, onChange: (v) => { state.kind = v; load(); } })),
    panel));
  load();
  if (!nightly) note.refresh();
  return () => { seq += 1; clearTimeout(timer); };
}
