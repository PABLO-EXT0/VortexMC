// Resource packs: what is on, in priority order, and what is available. Order changes by dragging, by the arrow buttons, or by
// Alt+Up / Alt+Down on a row; all three end in the same call.
import { h } from '../../components/dom.js';
import { icon } from '../../components/icons.js';
import { iconButton } from '../../components/ui.js';
import { toggle } from '../../components/controls.js';
import { emptyState } from '../../components/states.js';
import { virtualList } from '../../components/vlist.js';
import { flip } from '../../motion.js';
import { tabHead } from './head.js';
import { packActions, packBadges, packMain, thumbnail } from './row.js';
import { t } from '../../i18n.js';

const ROW_PX = 76;
const FILTER_FROM = 8;
const FLIP_MAX = 60;   // past this a toggle simply applies

export function resourceTab(page) {
  const { instance, st, actions, canEdit } = page;
  let filter = '', timer = null, dragging = null;
  const top = h('div', {});
  const onList = h('ul', { class: 'list pack-list', 'aria-label': t('packs.on_list') });
  const offHost = h('div', { class: 'stack' });
  const filterEl = h('input', { class: 'input', type: 'search', placeholder: t('packs.filter'), 'aria-label': t('packs.filter'), oninput: (e) => { filter = e.target.value; clearTimeout(timer); timer = setTimeout(drawOff, 200); } });
  const offList = virtualList({ className: 'list pack-list', label: t('packs.available'), estimate: ROW_PX, key: (p) => p.id, render: (p) => offRow(p) });
  const body = h('div', { class: 'pack-split' });
  const el = h('section', { class: 'card stack pack-card' }, top, body);

  const on = () => st.view.resource.filter((p) => p.enabled);
  const off = () => st.view.resource.filter((p) => !p.enabled);

  function move(p, to, focusKey) {
    const list = on();
    const from = list.indexOf(p);
    if (to < 0 || to >= list.length || to === from || !canEdit()) return;
    const ids = list.map((x) => x.id);
    ids.splice(to, 0, ids.splice(from, 1)[0]);
    flip(onList, () => actions.reorder(ids, p, to + 1));
    if (focusKey) requestAnimationFrame(() => onList.querySelector(`[data-key="${CSS.escape(`${focusKey}-${p.id}`)}"]`)?.focus());
  }

  function shared(p) {
    const busy = !canEdit();
    return { update: st.updates.get(p.id), busy, onUpdate: () => actions.update(p), onVersions: () => actions.versions(p, 'resourcepack'), onRemove: () => actions.remove(p) };
  }

  function onRow(p, i, total) {
    const opts = shared(p);
    return h('li', { class: 'list-row mod-row pack-row', draggable: canEdit() ? 'true' : null, dataset: { flip: p.id }, tabindex: null,
      ondragstart: (e) => { dragging = p; e.dataTransfer.effectAllowed = 'move'; e.dataTransfer.setData('text/plain', p.title); },
      ondragend: () => { dragging = null; },
      ondragover: (e) => { if (dragging) { e.preventDefault(); e.currentTarget.classList.add('drop-target'); } },
      ondragleave: (e) => e.currentTarget.classList.remove('drop-target'),
      ondrop: (e) => { if (dragging) { e.preventDefault(); e.stopPropagation(); e.currentTarget.classList.remove('drop-target'); move(dragging, i); } },
      onkeydown: (e) => { if (e.altKey && (e.key === 'ArrowUp' || e.key === 'ArrowDown')) { e.preventDefault(); move(p, i + (e.key === 'ArrowUp' ? -1 : 1), e.key === 'ArrowUp' ? 'up' : 'down'); } } },
    h('span', { class: 'tab-grip dim', 'aria-hidden': 'true' }, icon('grip-vertical')),
    h('span', { class: 'pack-rank', 'aria-hidden': 'true' }, i + 1),
    toggle({ name: `pack-${p.id}`, label: t('packs.is_on', { title: p.title }), checked: true, disabled: opts.busy, onChange: (v) => actions.toggle(p, v) }),
    thumbnail(instance, p), packMain(p),
    packActions(p, { ...opts, extra: [
      iconButton({ icon: 'chevron-up', label: t('packs.raise', { title: p.title }), disabled: opts.busy || i === 0, 'data-key': `up-${p.id}`, onclick: () => move(p, i - 1, 'up') }),
      iconButton({ icon: 'chevron-down', label: t('packs.lower', { title: p.title }), disabled: opts.busy || i === total - 1, 'data-key': `down-${p.id}`, onclick: () => move(p, i + 1, 'down') })] }),
    packBadges(p, st.view, opts));
  }

  function offRow(p) {
    const opts = shared(p);
    return h('div', { class: 'list-row mod-row pack-row is-off', dataset: { flip: p.id } },
      toggle({ name: `pack-${p.id}`, label: t('packs.is_off', { title: p.title }), checked: false, disabled: opts.busy || Boolean(p.problem), onChange: (v) => actions.toggle(p, v) }),
      thumbnail(instance, p), packMain(p), packActions(p, opts), packBadges(p, st.view, opts));
  }

  function drawOff() {
    const q = filter.trim().toLowerCase();
    const rows = off().filter((p) => !q || `${p.title} ${p.file} ${p.description}`.toLowerCase().includes(q));
    offHost.replaceChildren(...[off().length > FILTER_FROM ? filterEl : null, rows.length ? offList.el : off().length ? h('p', { class: 'dim' }, t('packs.no_match')) : null].filter(Boolean));
    offList.setItems(rows);
    offList.attach();
  }

  function draw() {
    const v = st.view;
    top.replaceChildren(tabHead(page, { title: t('packs.resource_packs'), kind: 'resourcepack', kindKey: 'resourcepack',
      count: v.resource.length ? t('packs.count_on', { count: v.resource.length, on: on().length }) : t('packs.none_yet') }));
    if (!v.resource.length) {
      body.replaceChildren(emptyState({ flat: true, iconName: 'image', title: t('packs.empty_resource_title'), body: t('packs.empty_resource_body'),
        action: h('a', { class: 'btn btn-primary', href: `#/discover?instance=${encodeURIComponent(instance.id)}&kind=resourcepack` }, icon('compass'), t('packs.browse')) }));
      return;
    }
    const list = on();
    const apply = () => {
      onList.replaceChildren(...list.map((p, i) => onRow(p, i, list.length)));
      const onCol = h('div', { class: 'pack-col' }, h('h4', { class: 'pack-section' }, t('packs.on_list')), h('p', { class: 'dim pack-hint' }, t(list.length ? 'packs.order_hint' : 'packs.none_on')));
      if (list.length) onCol.append(onList);
      body.replaceChildren(onCol,
        ...(off().length ? [h('div', { class: 'pack-col' }, h('h4', { class: 'pack-section' }, t('packs.available')), offHost)] : []),
        h('p', { class: 'dim native-drop-hint' }, t('packs.drop_hint')));
    };
    if (v.resource.length <= FLIP_MAX) flip(body, apply); else apply();
    drawOff();
  }
  return { el, draw, stop: () => { clearTimeout(timer); offList.stop(); } };
}
