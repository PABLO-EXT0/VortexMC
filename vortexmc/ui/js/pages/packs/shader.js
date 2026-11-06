// Shader packs: which program runs them, the active pack, and named presets of a pack with its settings.
import { api } from '../../api.js';
import { h } from '../../components/dom.js';
import { icon } from '../../components/icons.js';
import { badge, banner, button } from '../../components/ui.js';
import { formField } from '../../components/controls.js';
import { emptyState } from '../../components/states.js';
import { openPage } from '../../components/external.js';
import { virtualList } from '../../components/vlist.js';
import { timeAgo } from '../../components/format.js';
import { previewUpdates } from '../instance/horizon_updates.js';
import { tabHead } from './head.js';
import { packActions, packBadges, packMain, thumbnail } from './row.js';
import { t } from '../../i18n.js';

const ROW_PX = 76;
const NAME_MAX = 60;

function engineBanner(page, offer) {
  const { st, instance, actions, canEdit } = page;
  const { engine } = st.view;
  const back = () => h('a', { class: 'btn btn-sm', href: `#/instance?id=${encodeURIComponent(instance.id)}` }, t('packs.open_instance'));
  if (engine.state === 'off') return banner({ kind: 'warning', title: t('packs.engine_off_title', { name: engine.engine === 'iris' ? t('packs.iris') : t('packs.optifine') }), body: t('packs.engine_off_body'), actions: [back()] });
  if (engine.offer === 'loader') return banner({ kind: 'warning', title: t('packs.no_engine_title'), body: t('packs.need_loader_body'), actions: [back()] });
  if (engine.offer === 'optifine') {
    return banner({ kind: 'warning', title: t('packs.no_engine_title'), body: t('packs.need_optifine_body'),
      actions: [button({ label: t('packs.open_optifine'), icon: 'external-link', size: 'sm', onclick: () => openPage(offer?.optifine_url) })] });
  }
  const none = offer && !offer.available;
  return banner({ kind: 'warning', title: t('packs.no_engine_title'), body: none ? offer.reason : t('packs.need_iris_body'),
    actions: none ? [] : [button({ label: offer?.version ? t('packs.install_iris_version', { version: offer.version }) : t('packs.install_iris'), icon: 'download', variant: 'primary', size: 'sm', busy: !offer, disabled: !offer || !canEdit(), onclick: actions.engine })] });
}

function presetsCard(page) {
  const { st, actions, canEdit } = page;
  const input = h('input', { class: 'input', type: 'text', maxlength: NAME_MAX, id: 'preset-name', autocomplete: 'off' });
  const save = () => { const name = input.value.trim(); if (name) actions.preset.save(name); };
  input.addEventListener('keydown', (e) => { if (e.key === 'Enter') { e.preventDefault(); save(); } });
  const v = st.view;
  const can = canEdit() && Boolean(v.active);
  return h('section', { class: 'card stack' },
    h('div', {}, h('h3', {}, t('packs.presets')), h('p', { class: 'dim' }, t('packs.presets_hint'))),
    v.presets.length ? h('ul', { class: 'list' }, v.presets.map((p) => h('li', { class: 'list-row' },
      h('div', { class: 'list-main' }, h('span', {}, p.name), h('span', { class: 'dim mod-sub' }, `${p.pack} · ${timeAgo(p.time)}`)),
      h('div', { class: 'row' },
        button({ label: t('packs.apply'), size: 'sm', disabled: !canEdit(), onclick: () => actions.preset.apply(p) }),
        h('button', { class: 'btn btn-sm btn-ghost btn-icon', type: 'button', 'aria-label': t('packs.delete_preset', { name: p.name }), disabled: !canEdit() || null, onclick: () => actions.preset.remove(p) }, icon('trash-2')))))) : null,
    v.previous ? h('div', { class: 'mods-last' }, h('span', { class: 'dim' }, v.previous === 'off' ? t('packs.previous_off') : t('packs.previous', { pack: v.previous })),
      h('button', { class: 'btn btn-sm btn-ghost', type: 'button', disabled: !canEdit() || null, onclick: actions.preset.restore }, icon('rotate-ccw'), t('packs.go_back'))) : null,
    h('div', { class: 'pack-save' }, formField({ label: t('packs.preset_name'), control: input, id: 'preset-name', hint: v.active ? t('packs.saves_active', { pack: v.active }) : t('packs.pick_first') }),
      button({ label: t('packs.save_preset'), icon: 'check', disabled: !can, onclick: save })));
}

export function shaderTab(page) {
  const { instance, st, actions, canEdit } = page;
  let offer = null, asked = false;
  const top = h('div', { class: 'stack' });
  const list = virtualList({ className: 'list pack-list', label: t('packs.shader_packs'), estimate: ROW_PX, key: (p) => p.id, render: (p) => row(p) });
  const body = h('div', { class: 'stack' });
  const presets = h('div', {});
  const now = h('div', {});
  const el = h('div', { class: 'pack-shaders' }, h('section', { class: 'card stack pack-card' }, top, now, body), presets);
  const horizon = () => st.view.type === 'horizon';

  function row(p) {
    const busy = !canEdit();
    const engineOk = Boolean(st.view.engine.engine);
    const update = horizon() ? p.update : st.updates.get(p.id);
    const onUpdate = horizon() && p.update ? () => previewUpdates(instance, () => page.reload()) : () => actions.update(p);
    const blocked = busy || !engineOk || Boolean(p.problem);
    return h('div', { class: `list-row mod-row pack-row${p.active ? ' is-active' : ''}`, dataset: { flip: p.id } },
      thumbnail(instance, p), packMain(p),
      p.active ? badge(t('packs.in_use'), 'accent') : button({ label: t('packs.use'), size: 'sm', disabled: blocked, onclick: () => actions.setActive(p.id) }),
      packActions(p, { busy, onRemove: () => actions.remove(p), onVersions: horizon() ? null : () => actions.versions(p, 'shader') }),
      packBadges(p, st.view, { update, busy, onUpdate }));
  }

  function draw() {
    const v = st.view;
    const missing = v.engine.state !== 'ready';
    if (missing && v.engine.offer === 'iris' && !asked) {
      asked = true;
      api.shader_engine_offer(instance.id).then((o) => { offer = o; draw(); }, () => { offer = { available: true, version: '' }; draw(); });
    } else if (missing && !asked) { asked = true; api.shader_engine_offer(instance.id).then((o) => { offer = o; draw(); }, () => {}); }
    const active = v.shader.find((s) => s.active);
    top.replaceChildren(tabHead(page, { title: t('packs.shader_packs'), kind: 'shader', kindKey: 'shader',
      count: active ? t('packs.active_is', { title: active.title }) : v.shader.length ? t('packs.no_active') : t('packs.none_yet') }),
    ...(missing ? [engineBanner(page, offer)] : []),
    ...(v.active && !v.active_listed ? [banner({ kind: 'info', body: t('packs.active_elsewhere', { pack: v.active }) })] : []),
    ...(horizon() ? [h('p', { class: 'dim' }, t('packs.horizon_shader_note'))] : []));
    now.replaceChildren(...(active ? [h('div', { class: 'shader-now' }, thumbnail(instance, active), packMain(active), button({ label: t('packs.turn_off'), disabled: !canEdit(), onclick: () => actions.setActive('') }))] : []));
    if (!v.shader.length) {
      body.replaceChildren(emptyState({ flat: true, iconName: 'sparkles', title: t('packs.empty_shader_title'), body: horizon() ? t('packs.empty_shader_horizon') : t('packs.empty_shader_body'),
        action: h('a', { class: 'btn btn-primary', href: `#/discover?instance=${encodeURIComponent(instance.id)}&kind=shader` }, icon('compass'), t('packs.browse')) }));
    } else {
      const sorted = [...v.shader].sort((a, b) => Number(b.active) - Number(a.active));
      body.replaceChildren(list.el, h('p', { class: 'dim native-drop-hint' }, horizon() ? t('packs.drop_hint_hshader') : t('packs.drop_hint')));
      list.setItems(sorted);
      list.attach();
    }
    presets.replaceChildren(...(v.shader.length && !missing ? [presetsCard(page)] : []));
  }
  return { el, draw, stop: () => list.stop() };
}
