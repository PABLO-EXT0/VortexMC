// "Right now": games that are starting or running, and background downloads. Rows are kept and updated in place while the
// numbers move, so the bars slide instead of flashing. Nothing here asks the backend: the store already has it all.
import { api } from '../../api.js';
import { store } from '../../store.js';
import { h } from '../../components/dom.js';
import { icon } from '../../components/icons.js';
import { progressBar, setProgress } from '../../components/ui.js';
import { toast } from '../../components/toast.js';
import { STATE_LABEL, isActive } from '../../components/play.js';

const isDownload = (t) => t.state === 'running' && !t.name.startsWith('Launching ');

function gameRow(game, name) {
  return h('li', { class: 'status-row', dataset: { key: `g:${game.instance_id}` } },
    h('span', { class: 'status-icon', 'aria-hidden': 'true' }, icon('play')),
    h('div', { class: 'status-text' }, h('a', { class: 'status-name', href: `#/instance?id=${encodeURIComponent(game.instance_id)}` }, name),
      h('span', { class: 'dim' }, STATE_LABEL[game.state] ?? game.state)),
    h('button', { class: 'btn btn-sm', type: 'button', onclick: () => api.stop_instance(game.instance_id).catch((e) => toast.error(e.message)) }, game.state === 'preparing' ? 'Cancel' : 'Stop'));
}

function taskRow(t) {
  const bar = progressBar(t.progress);
  const text = h('span', { class: 'dim' });
  const name = h('strong', { class: 'status-name' });
  const el = h('li', { class: 'status-row status-task', dataset: { key: `t:${t.id}` } },
    h('span', { class: 'status-icon', 'aria-hidden': 'true' }, icon('download')), h('div', { class: 'status-text' }, name, text, bar));
  const set = (x) => { name.textContent = x.name; text.textContent = x.message || (x.progress == null ? 'Working' : `${Math.round(x.progress * 100)}%`); setProgress(bar, x.progress); };
  set(t);
  return { el, set };
}

export function statusCard(instances) {
  const names = new Map(instances.map((i) => [i.id, i.name]));
  const list = h('ul', { class: 'status-list' });
  const empty = h('div', { class: 'home-empty' }, h('span', { class: 'empty-icon', 'aria-hidden': 'true' }, icon('circle-check')),
    h('strong', {}, 'Nothing running'), h('p', { class: 'dim' }, 'Games you start and downloads in progress show up here.'));
  const el = h('section', { class: 'card', 'aria-label': 'Right now' }, h('h3', {}, 'Right now'), list, empty);
  const tasks = new Map();
  let gameKey = '';

  function draw() {
    const { games, tasks: all } = store.get();
    const active = Object.values(games).filter((g) => isActive(g.state));
    const running = Object.values(all).filter(isDownload);
    const key = active.map((g) => `${g.instance_id}:${g.state}`).join();
    if (key !== gameKey || [...tasks.keys()].join() !== running.map((t) => t.id).join()) {
      gameKey = key;
      tasks.clear();
      const taskRows = running.map((t) => { const row = taskRow(t); tasks.set(t.id, row); return row.el; });
      list.replaceChildren(...active.map((g) => gameRow(g, names.get(g.instance_id) ?? 'Instance')), ...taskRows);
    }
    for (const t of running) tasks.get(t.id)?.set(t);
    empty.hidden = list.children.length > 0;
    list.hidden = !list.children.length;
  }
  const offs = [store.select((s) => s.games, draw), store.select((s) => s.tasks, draw)];
  draw();
  return { el, stop: () => offs.forEach((f) => f()) };
}
