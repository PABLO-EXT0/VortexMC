// Discover for a Horizon instance: Horizon's own registry, the only source that applies. Java mods do not run on Horizon.
import { api } from '../../api.js';
import { h } from '../../components/dom.js';
import { icon } from '../../components/icons.js';
import { contentCard } from '../../components/contentcard.js';
import { segmented } from '../../components/controls.js';
import { badge, banner } from '../../components/ui.js';
import { emptyState } from '../../components/states.js';
import { toast } from '../../components/toast.js';
import { openPage } from '../../components/external.js';
import { waitTask } from '../../components/waittask.js';
import { t } from '../../i18n.js';

const KINDS = [['', t('horizon_native.kind_all')], ['native-mod', t('horizon_native.kind_native')], ['mod', t('horizon_native.kind_content')], ['modpack', t('horizon_native.kind_pack')], ['shader', t('horizon_native.kind_shader')]];
const DEBOUNCE_MS = 180;

export function mountHorizonDiscover(host, instance) {
  const state = { query: '', kind: '' };
  const nightly = instance.horizon_channel !== 'native';
  const grid = h('div', { class: 'content-grid' });
  const busy = new Set();
  let timer = null, seq = 0, hits = [];

  async function install(hit) {
    busy.add(hit.id); draw();
    try {
      const task = await api.horizon_registry_install(instance.id, hit.id);
      const end = await waitTask(task.id);
      if (end.state === 'done') toast.success(t('horizon_native.added', { id: hit.title }));
      else if (end.state === 'error') toast.error(end.error);
    } catch (e) { toast.error(e.message); }
    busy.delete(hit.id);
    if (host.isConnected) draw();
  }

  function card(hit) {
    const notes = h('div', { class: 'native-hit' },
      h('div', { class: 'row' }, hit.official ? badge(t('horizon_native.official'), 'ok') : null, badge(hit.signed ? t('horizon_native.signed') : t('horizon_native.not_signed'), hit.signed ? 'ok' : 'warn'), hit.version ? h('span', { class: 'dim' }, hit.version) : null, hit.license ? h('span', { class: 'dim' }, hit.license) : null),
      h('p', { class: 'dim' }, hit.permission));
    return contentCard(hit, { actions: [notes,
      nightly ? null : h('button', { class: 'btn btn-sm btn-primary', type: 'button', disabled: busy.has(hit.id) || null, onclick: () => install(hit) }, busy.has(hit.id) ? t('discover.installing') : t('common.install')),
      h('button', { class: 'btn btn-sm btn-ghost', type: 'button', onclick: () => openPage(hit.page) }, t('discover.view_online'))] });
  }
  const draw = () => grid.replaceChildren(...hits.map(card));

  async function load() {
    const mine = ++seq;
    grid.classList.add('is-stale');
    try {
      const res = await api.horizon_registry_search(state.query, state.kind);
      if (mine !== seq) return;
      hits = res.hits;
      grid.classList.remove('is-stale');
      if (hits.length) draw();
      else grid.replaceChildren(emptyState({ iconName: 'search', title: t('discover.nothing_found'), body: t('horizon_native.registry_nothing') }));
    } catch (e) {
      if (mine !== seq) return;
      grid.classList.remove('is-stale');
      grid.replaceChildren(emptyState({ iconName: 'triangle-alert', tone: 'danger', title: t('discover.search_failed'), body: e.message, action: h('button', { class: 'btn', type: 'button', onclick: load }, t('common.try_again')) }));
    }
  }

  const search = h('input', { class: 'input wide', type: 'search', placeholder: t('discover_filters.search'), 'aria-label': t('discover_filters.search_2'),
    oninput: (e) => { state.query = e.target.value.trim(); clearTimeout(timer); timer = setTimeout(load, DEBOUNCE_MS); } });
  host.append(
    h('div', { class: 'row between' }, h('span', { class: 'dim' }, t('horizon_native.registry_intro', { name: instance.name })),
      h('a', { class: 'btn btn-sm', href: `#/instance?id=${encodeURIComponent(instance.id)}&tab=mods` }, icon('arrow-left'), t('horizon_native.back_to_mods'))),
    nightly ? banner({ kind: 'info', title: t('channel.mods_off_title'), body: t('channel.registry_off') }) : null,
    h('section', { class: 'card discover-bar' }, search,
      segmented({ name: 'hz-kind', label: t('discover_filters.content_type'), options: KINDS, value: '', onChange: (v) => { state.kind = v; load(); } })),
    grid);
  load();
  return () => { seq += 1; clearTimeout(timer); };
}
