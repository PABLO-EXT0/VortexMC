// Live console: level filter, search, follow, export. Renders a capped tail to stay fast.
import { api, on } from '../../api.js';
import { h } from '../../components/dom.js';
import { select, toggle } from '../../components/controls.js';
import { toast } from '../../components/toast.js';

const KEEP = 5000;
const SHOW = 1500;
const RANK = { TRACE: 0, DEBUG: 0, INFO: 1, WARN: 2, ERROR: 3, FATAL: 3 };
const LEVELS = [['1', 'All'], ['2', 'Warnings and errors'], ['3', 'Errors']];

export function consoleCard(instance) {
  let lines = [];
  let last = 0;
  let minRank = 1;
  let needle = '';
  let follow = true;
  let offConsole = null;

  const out = h('div', { class: 'console', role: 'log', tabindex: 0, 'aria-label': 'Game console' });
  const passes = (l) => (RANK[l.level] ?? 1) >= minRank && (!needle || l.text.toLowerCase().includes(needle));
  const row = (l) => h('div', { class: `console-line lv-${String(l.level).toLowerCase()}` }, l.text);
  const empty = () => h('p', { class: 'dim console-empty' }, lines.length ? 'No lines match.' : 'Console output appears here when the game starts.');
  const scroll = () => { if (follow) out.scrollTop = out.scrollHeight; };

  const redraw = () => {
    const rows = lines.filter(passes).slice(-SHOW).map(row);
    if (rows.length) out.replaceChildren(...rows); else out.replaceChildren(empty());
    scroll();
  };
  const add = (batch) => {
    const fresh = batch.filter((l) => l.seq > last || l.seq === 1);
    if (!fresh.length) return;
    if (fresh[0].seq === 1) { lines = []; out.replaceChildren(); }
    last = fresh.at(-1).seq;
    lines = lines.concat(fresh).slice(-KEEP);
    const shown = fresh.filter(passes);
    if (!shown.length) { if (!out.querySelector('.console-line')) redraw(); return; }
    out.querySelector('.console-empty')?.remove();
    out.append(...shown.map(row));
    while (out.childElementCount > SHOW) out.firstChild.remove();
    scroll();
  };

  const search = h('input', { class: 'input', type: 'search', placeholder: 'Search', 'aria-label': 'Search the console',
    oninput: (e) => { needle = e.target.value.toLowerCase(); redraw(); } });
  const exportLog = async () => {
    try { toast.success(`Saved to ${await api.export_console(instance.id)}`); } catch (e) { toast.error(e.message); }
  };
  const el = h('section', { class: 'card' },
    h('div', { class: 'row between' }, h('h2', { class: 'section-title' }, 'Console'),
      h('div', { class: 'row' }, search,
        select({ name: 'level', label: 'Log level', options: LEVELS, value: '1', onChange: (v) => { minRank = Number(v); redraw(); } }),
        h('label', { class: 'row console-follow' }, toggle({ name: 'follow', label: 'Follow new lines', checked: true, onChange: (v) => { follow = v; scroll(); } }), h('span', { class: 'dim' }, 'Follow')),
        h('button', { class: 'btn btn-sm', type: 'button', onclick: exportLog }, 'Export'))),
    out);

  return {
    el,
    start: async () => {
      offConsole = on('console', (e) => { if (e.instance_id === instance.id) add(e.lines); });
      try { add(await api.get_console(instance.id, 0)); } catch (e) { toast.error(e.message); }
      redraw();
    },
    stop: () => offConsole?.(),
  };
}
