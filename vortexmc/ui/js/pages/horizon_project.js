// One project from Horizon's registry. All of it is remote text: it reaches the page only through text nodes.
import { api } from '../api.js';
import { h } from '../components/dom.js';
import { icon } from '../components/icons.js';
import { badge, banner } from '../components/ui.js';
import { projectIcon } from '../components/contentcard.js';
import { errorState } from '../components/states.js';
import { openPage } from '../components/external.js';
import { markdown } from '../components/markdown.js';
import { formatBytes, formatCompact } from '../components/format.js';
import { installProject, prepareNote } from './discover/horizon.js';
import { t } from '../i18n.js';

const kv = (rows) => h('dl', { class: 'kv' }, rows.filter(([, v]) => v).flatMap(([k, v]) => [h('dt', {}, k), h('dd', {}, v)]));

function versionsList(p) {
  return h('ul', { class: 'list' }, p.versions.map((v) => h('li', { class: 'list-row hproject-version' },
    h('div', { class: 'list-main' },
      h('div', { class: 'row' }, h('strong', {}, v.version), v.published ? h('span', { class: 'dim' }, v.published) : null, v.size ? h('span', { class: 'dim' }, formatBytes(v.size)) : null,
        v.fits ? null : badge(t('hmods.other_game', { game: v.game }), 'warn'), v.revoked ? badge(t('horizon_native.revoked'), 'bad') : null),
      v.changelog ? markdown(v.changelog) : h('p', { class: 'dim' }, t('hmods.no_changelog'))))));
}

export default async function mount(host, { query }) {
  const { instances } = await api.list_instances();
  const instance = instances.find((i) => i.id === query.instance && i.type === 'horizon');
  const back = instance ? `#/discover?instance=${encodeURIComponent(instance.id)}` : '#/discover';
  const note = instance ? prepareNote(instance) : null;
  const body = h('div', { class: 'stack page-stack hproject' }, h('div', { class: 'skeleton sk-card' }));
  host.append(h('div', { class: 'row' }, h('a', { class: 'btn btn-sm', href: back }, icon('arrow-left'), t('hmods.back_to_browse'))), ...(note ? [note.el] : []), body);

  async function load() {
    if (!instance) { body.replaceChildren(errorState({ message: t('hmods.pick_instance') }, null)); return; }
    let p;
    try { p = await api.horizon_registry_project(instance.id, query.id); } catch (e) { body.replaceChildren(errorState(e, load)); return; }
    const can = instance.horizon_channel === 'native' && !p.cannot && !p.installed && !p.revoked;
    const install = h('button', { class: 'btn btn-primary', type: 'button', disabled: !can || null, onclick: async () => { install.disabled = true; await installProject(instance, p); note.refresh(); load(); } }, icon('download'), p.installed ? t('hmods.installed') : t('common.install'));
    const icons = projectIcon({ source: 'horizon', id: p.id ?? query.id, title: p.title, icon: p.icon });
    const head = h('section', { class: 'card stack' },
        h('div', { class: 'hproject-head' }, icons, h('div', { class: 'list-main' }, h('h2', { class: 'section-title' }, p.title), h('p', { class: 'dim' }, p.summary),
          h('div', { class: 'row' }, p.official ? badge(t('horizon_native.official'), 'ok') : null, badge(p.signed ? t('horizon_native.signed') : t('horizon_native.not_signed'), p.signed ? 'ok' : 'warn'), badge(p.game_ok ? t('hmods.fits_game', { game: p.game || instance.mc_version }) : t('hmods.other_game', { game: p.game }), p.game_ok ? 'ok' : 'warn'))),
        h('div', { class: 'row' }, install, h('button', { class: 'btn', type: 'button', onclick: () => openPage(p.source_url) }, t('discover.view_online')))),
        p.revoked ? banner({ kind: 'danger', title: t('horizon_native.revoked'), body: p.revoked }) : null,
        p.cannot ? banner({ kind: 'warning', body: p.cannot }) : null,
        banner({ kind: p.kind === 'native-mod' ? 'warning' : 'info', title: t('hmods.what_it_can_do'), body: p.permission }),
        p.capabilities.length ? h('p', { class: 'dim' }, t('hmods.declares', { list: p.capabilities.join(', ') })) : null,
        h('p', { class: 'dim' }, t('hmods.review_status')));
    const about = h('section', { class: 'card stack' }, h('h3', {}, t('hmods.about')), p.description ? markdown(p.description) : h('p', { class: 'dim' }, p.summary),
        p.screenshots.length ? h('div', { class: 'hproject-shots' }, p.screenshots.map((u) => h('img', { src: u, alt: '', loading: 'lazy', referrerpolicy: 'no-referrer' }))) : null);
    const facts = h('section', { class: 'card stack' }, h('h3', {}, t('hmods.facts')), kv([[t('hmods.author'), p.author], [t('hmods.license'), p.license], [t('hmods.downloads'), formatCompact(p.downloads)], [t('hmods.version'), p.version], [t('hmods.installed_version'), p.installed_version],
        [t('hmods.side'), p.side], [t('hmods.tags'), p.tags.join(', ')], [t('hmods.categories'), p.categories.join(', ')]]),
        p.requires.length ? h('div', { class: 'stack' }, h('h4', {}, t('hmods.lists_mods')), h('ul', { class: 'health-list' }, p.requires.map((r) => h('li', {}, `${r.id} ${r.version}`)))) : h('p', { class: 'dim' }, t('hmods.no_dependencies')));
    body.replaceChildren(head, h('div', { class: 'hproject-split' }, h('div', { class: 'stack' }, about, h('section', { class: 'card stack' }, h('h3', {}, t('hmods.versions')), versionsList(p))), facts));
  }
  load();
  if (instance) note.refresh();
}
