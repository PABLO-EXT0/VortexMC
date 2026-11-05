// The big Launch control: Play (the shared play button, so Preparing/Stop/crash behave everywhere the same) plus a
// picker showing the instance's name and version. The picker's menu switches instance and starts straight into a
// world or server. Menu items are real buttons: arrows move, Enter picks, Esc closes.
import { api } from '../../api.js';
import { h } from '../../components/dom.js';
import { icon } from '../../components/icons.js';
import { instanceLabel, launch, playButton } from '../../components/play.js';
import { quickPlayOk } from './quickplay.js';
import { menuKeys } from '../../components/popover.js';
import { t } from '../../i18n.js';

const horizonBadge = () => h('span', { class: 'badge badge-accent' }, t('common.horizon'));

export function launchSplit({ instances, current, onPick, onSound }) {
  const play = playButton(current);
  play.classList.add('launch-main');
  const nameRow = h('span', { class: 'launch-pick-name' }, h('span', { class: 'launch-pick-title' }, current.name), current.type === 'horizon' ? horizonBadge() : null);
  const pick = h('button', { class: 'launch-pick', type: 'button', 'aria-haspopup': 'menu', 'aria-expanded': 'false', title: t('home_launch.change_instance_or_start_in_a') },
    h('span', { class: 'sr-only' }, t('home_launch.instance')), h('span', { class: 'launch-pick-text' }, nameRow, h('span', { class: 'launch-pick-sub dim' }, instanceLabel(current))), icon('chevron-down'));
  const menu = h('div', { class: 'popover launch-menu', role: 'menu', hidden: true });
  const el = h('div', { class: 'launch' }, play, pick, menu);
  let quick = null;      // {worlds, servers} for the current instance, fetched when the menu first opens

  const items = () => [...menu.querySelectorAll('[role^="menuitem"]:not(:disabled)')];
  const setOpen = (open) => {
    menu.hidden = !open;
    pick.setAttribute('aria-expanded', String(open));
    if (open) { draw(); (menu.querySelector('[aria-checked="true"]') ?? items()[0])?.focus(); loadQuick(); }
  };
  const close = () => { if (!menu.hidden) { setOpen(false); pick.focus(); } };

  async function loadQuick() {
    if (quick || !quickPlayOk(current.mc_version, current.type)) return;
    const [worlds, servers] = await Promise.all([api.list_worlds(current.id).catch(() => []), api.list_servers(current.id).catch(() => [])]);
    quick = { worlds: worlds.filter((w) => !w.damaged).slice(0, 6), servers: servers.slice(0, 6) };
    if (!menu.hidden) draw();
  }
  const start = (q) => { setOpen(false); onSound?.('launch'); launch(current.id, false, q); };

  function draw() {
    const rows = [h('div', { class: 'menu-label' }, t('common.instance')), ...instances.map((i) => h('button', {
      class: 'menu-item', type: 'button', role: 'menuitemradio', 'aria-checked': String(i.id === current.id),
      onclick: () => { setOpen(false); onSound?.('click'); onPick(i); } },
    h('span', { class: 'menu-main' }, h('span', {}, i.name), h('span', { class: 'dim menu-sub' }, instanceLabel(i))),
    i.type === 'horizon' ? horizonBadge() : null, i.id === current.id ? icon('check') : null))];
    if (quickPlayOk(current.mc_version, current.type)) {
      rows.push(h('div', { class: 'menu-label' }, t('home_launch.start_straight_into')));
      if (!quick) rows.push(h('div', { class: 'menu-note dim' }, t('home_launch.looking_for_worlds_and_servers')));
      else if (!quick.worlds.length && !quick.servers.length) rows.push(h('div', { class: 'menu-note dim' }, t('home_launch.no_worlds_or_saved_servers_in')));
      else {
        for (const w of quick.worlds) rows.push(h('button', { class: 'menu-item', type: 'button', role: 'menuitem', onclick: () => start({ kind: 'world', folder: w.folder }) }, icon('globe'), h('span', { class: 'menu-main' }, w.title)));
        for (const s of quick.servers) rows.push(h('button', { class: 'menu-item', type: 'button', role: 'menuitem', onclick: () => start({ kind: 'server', index: s.index }) }, icon('server'), h('span', { class: 'menu-main' }, s.name || s.address)));
      }
    }
    menu.replaceChildren(...rows);
  }

  pick.addEventListener('click', () => setOpen(menu.hidden));
  menuKeys(menu, { items, close: () => setOpen(false) });
  el.addEventListener('keydown', (e) => { if (e.key === 'Escape') close(); });
  const away = (e) => { if (!el.contains(e.target)) setOpen(false); };
  document.addEventListener('pointerdown', away);
  return { el, play, stop: () => document.removeEventListener('pointerdown', away) };
}
