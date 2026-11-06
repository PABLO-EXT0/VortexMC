// The top of an instance page: its skyline, its name, what it is, what it is doing, and the one thing to do here.
import { api } from '../../api.js';
import { store } from '../../store.js';
import { h } from '../../components/dom.js';
import { iconButton } from '../../components/ui.js';
import { menuButton } from '../../components/menu.js';
import { channelBadge } from '../../components/channel.js';
import { instanceLabel, playButton } from '../../components/play.js';
import { removeInstance } from '../../components/removal.js';
import { instanceStatus, runningFor, statusChip } from '../../components/instance_status.js';
import { skyline } from '../../components/skyline.js';
import { toast } from '../../components/toast.js';
import { instanceHash } from '../instances/card.js';
import { t } from '../../i18n.js';

export function plateActions(instance, remove) {
  const id = encodeURIComponent(instance.id);
  const fail = (e) => toast.error(e.message);
  return () => [
    { label: t('instance.open_folder'), icon: 'folder', onSelect: () => api.open_instance_folder(instance.id).catch(fail) },
    { label: t('instance.add_content'), icon: 'compass', onSelect: () => { location.hash = `#/discover?instance=${id}`; } },
    { label: t('packs.packs'), icon: 'image', onSelect: () => { location.hash = `#/packs?id=${id}`; } },
    { separator: true },
    { label: t('common.delete'), icon: 'trash-2', danger: true, onSelect: remove },
  ];
}

export function instancePlate(instance) {
  const remove = async () => {
    if (await removeInstance(instance, () => { location.hash = instanceHash(instance.id); })) location.hash = '#/instances';
  };
  const name = h('h2', { class: 't-title inst-name' }, instance.name);
  const sub = h('p', { class: 'dim inst-plate-sub' });
  const chip = statusChip(instance);
  const clock = h('span', { class: 'run-time', hidden: true });
  const more = iconButton({ icon: 'ellipsis', label: t('instance.more_actions'), class: 'btn btn-icon' });
  menuButton(more, plateActions(instance, remove), { label: t('instance.more_actions'), align: 'end', search: false });
  const el = h('section', { class: 'inst-plate', dataset: { shared: '' } },
    skyline(instance.id, { className: 'inst-sky' }),
    h('div', { class: 'inst-plate-text' },
      h('div', { class: 'inst-title' }, name, instance.type === 'horizon' ? channelBadge(instance.horizon_channel) : null),
      sub, h('div', { class: 'inst-plate-state' }, chip.el, clock)),
    h('div', { class: 'inst-plate-acts' }, more, playButton(instance)));
  const draw = () => {
    name.textContent = instance.name;
    document.getElementById('page-title').textContent = instance.name;
    sub.textContent = instanceLabel(instance);
  };
  const drawState = () => {
    chip.draw();
    const s = instanceStatus(instance);
    el.dataset.status = s.id;
    clock.hidden = s.id !== 'running' || !s.started;
    if (!clock.hidden) clock.textContent = runningFor(s.started);
  };
  draw();
  drawState();
  const offs = [store.select((s) => s.games[instance.id], drawState), store.select((s) => s.tasks, drawState), store.select((s) => s.health[instance.id], drawState)];
  const timer = setInterval(() => { if (!document.hidden && !clock.hidden) drawState(); }, 1000);
  return { el, draw, remove, stop: () => { offs.forEach((off) => off()); clearInterval(timer); } };
}
