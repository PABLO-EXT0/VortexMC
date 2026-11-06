// Home's right column: the account card, the Instances section and the player's own community link.
import { api } from '../../api.js';
import { store } from '../../store.js';
import { currentUi } from '../../theme.js';
import { h } from '../../components/dom.js';
import { icon } from '../../components/icons.js';
import { avatar } from '../../components/avatar.js';
import { badge } from '../../components/ui.js';
import { menuButton } from '../../components/menu.js';
import { instanceLabel, gameState, playButton } from '../../components/play.js';
import { openPage } from '../../components/external.js';
import { toast } from '../../components/toast.js';
import { newInstanceDialog } from '../instances/lazy.js';
import { clock } from './status_panel.js';
import { t } from '../../i18n.js';

const SHOWN = 6;

// Ready, Updating, Needs repair, Issues, Running. Pure, so a test can walk the table.
export function chipState({ state, updating, worst }) {
  if (state === 'running' || state === 'preparing') return ['running', 'ok', t('common.running')];
  if (updating) return ['updating', 'info', t('home_side.updating')];
  if (worst === 'red') return ['repair', 'bad', t('home_side.needs_repair')];
  if (worst === 'amber') return ['issues', 'warn', t('home_side.issues')];
  return ['ready', '', t('play.ready')];
}

const typeName = (a) => (a.type === 'microsoft' ? t('accountmenu.microsoft') : t('common.offline'));

export function accountCard() {
  const box = h('section', { class: 'card home-account', 'aria-label': t('accountmenu.account') });
  const list = h('div', { class: 'account-more', hidden: true });
  let open = false;
  const pick = (id) => api.set_active_account(id).then((accounts) => { store.set({ accounts }); open = false; }).catch((e) => toast.error(e.message));
  function draw() {
    const data = store.get().accounts;
    const active = data.accounts.find((a) => a.id === data.active);
    if (!active) {
      box.replaceChildren(h('a', { class: 'account-add', href: '#/accounts' }, h('span', { class: 'quick-mark', 'aria-hidden': 'true' }, icon('plus', 16)),
        h('span', { class: 'home-row-text' }, h('strong', {}, t('home_side.add_a_profile')), h('span', { class: 'dim' }, t('home_side.you_need_one_to_play')))));
      return;
    }
    const toggle = h('button', { class: 'account-head', type: 'button', 'aria-expanded': String(open), onclick: () => { open = !open; draw(); } },
      avatar(active, { size: 40 }), h('span', { class: 'home-row-text' }, h('strong', { class: 'home-row-name' }, active.name), h('span', { class: 'dim' }, typeName(active))), icon('chevron-down'));
    list.hidden = !open;
    list.replaceChildren(...data.accounts.filter((a) => a.id !== data.active).map((a) => h('button', { class: 'account-row', type: 'button', onclick: () => pick(a.id) }, avatar(a, { size: 24 }), h('span', { class: 'home-row-name' }, a.name), h('span', { class: 'dim' }, typeName(a)))),
      h('a', { class: 'account-row', href: '#/accounts' }, icon('plus', 16), h('span', {}, t('home_side.add_or_manage_accounts'))));
    box.replaceChildren(toggle, list);
  }
  const off = store.select((s) => s.accounts, draw);
  draw();
  return { el: box, stop: off };
}

function rowMenu(i) {
  const more = h('button', { class: 'btn btn-ghost btn-icon btn-sm home-row-more', type: 'button', 'aria-label': t('home_side.more_for_name', { name: i.name }) }, icon('ellipsis', 16));
  menuButton(more, () => [
    { label: t('home_side.open_instance'), icon: 'box', onSelect: () => { location.hash = `#/instance?id=${encodeURIComponent(i.id)}`; } },
    { label: t('home_status_panel.show_console'), icon: 'terminal', onSelect: () => { location.hash = `#/instance?id=${encodeURIComponent(i.id)}&focus=console`; } },
    { label: t('common.repair'), icon: 'wrench', onSelect: () => api.repair_instance(i.id).then(() => toast.info(t('home_status_panel.repair_started_progress_is_in_the')), (e) => toast.error(e.message)) },
  ], { label: t('home_side.more_for_name', { name: i.name }), align: 'end', search: false });
  return more;
}

function instanceRow(i) {
  const chip = h('span', { class: 'home-row-chip' });
  const time = h('span', { class: 'run-time', hidden: true });
  const draw = () => {
    const s = store.get();
    const state = gameState(i);
    const updating = Object.values(s.tasks).some((x) => x.state === 'running' && x.name.includes(i.name) && !x.name.startsWith('Launching '));   // i18n-ok: backend task name, not shown
    const [id, kind, label] = chipState({ state, updating, worst: s.health[i.id]?.worst });
    row.dataset.status = id;
    chip.replaceChildren(badge(label, kind, { dot: id !== 'ready', live: id === 'running' }));
    const started = s.games[i.id]?.started;
    time.hidden = id !== 'running' || !started;
    if (started) time.textContent = clock(Date.now() / 1000 - started);
  };
  const row = h('li', { class: 'home-row', dataset: { flip: i.id } },
    h('span', { class: 'quick-mark', 'aria-hidden': 'true' }, [...i.name][0]?.toUpperCase() ?? '?'),
    h('a', { class: 'home-row-text', href: `#/instance?id=${encodeURIComponent(i.id)}` }, h('strong', { class: 'home-row-name' }, i.name), h('span', { class: 'dim home-row-name' }, instanceLabel(i))),
    h('div', { class: 'home-row-tail' }, chip, time), h('div', { class: 'home-row-acts' }, rowMenu(i), playButton(i, { primary: false })));
  draw();
  return { el: row, draw };
}

export function instancesSection(instances) {
  const rows = instances.slice(0, SHOWN).map(instanceRow);
  const add = h('button', { class: 'btn btn-ghost btn-icon btn-sm', type: 'button', 'aria-label': t('common.new_instance'), onclick: () => newInstanceDialog() }, icon('plus', 16));
  const redraw = () => rows.forEach((r) => r.draw());
  const offs = [store.select((s) => s.games, redraw), store.select((s) => s.tasks, redraw), store.select((s) => s.health, redraw)];
  const timer = setInterval(() => { if (!document.hidden && rows.some((r) => r.el.dataset.status === 'running')) redraw(); }, 1000);
  const el = h('section', { class: 'card home-instances', 'aria-label': t('home_side.instances') },
    h('div', { class: 'section-head' }, h('h2', { class: 'section-title' }, t('home_side.instances'), ' ', h('span', { class: 'dim tnum' }, String(instances.length))), add),
    rows.length ? h('ul', { class: 'home-rows' }, rows.map((r) => r.el)) : h('p', { class: 'dim' }, t('home_side.none_yet')),
    instances.length > SHOWN ? h('a', { class: 'btn btn-sm btn-ghost', href: '#/instances' }, t('home.all_instances')) : null);
  return { el, stop() { clearInterval(timer); offs.forEach((f) => f()); } };
}

// The player's own link, hidden until they add one in Settings. No ads, no partners: only what they typed.
export function communityCard() {
  const url = currentUi().community_url;
  if (!url) return null;
  let host = url;
  try { host = new URL(url).hostname; } catch { /* the setting is validated; show it as it is */ }
  return h('section', { class: 'card', 'aria-label': t('home_side.community') }, h('h3', {}, t('home_side.community')),
    h('button', { class: 'btn btn-sm', type: 'button', onclick: () => openPage(url) }, icon('external-link', 16), host));
}
