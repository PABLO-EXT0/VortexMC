// Live console: level filter, search, follow, export. Renders a capped tail to stay fast.
import { api, on } from '../../api.js';
import { h } from '../../components/dom.js';
import { select, toggle } from '../../components/controls.js';
import { toast } from '../../components/toast.js';
import { banner, button } from '../../components/ui.js';
import { startSafeMode } from '../../components/safemode.js';
import { store } from '../../store.js';
import { virtualList } from '../../components/vlist.js';
import { t } from '../../i18n.js';

const KEEP = 5000;
const LINE_PX = 20;
const SEARCH_MS = 150;
const RANK = { TRACE: 0, DEBUG: 0, INFO: 1, WARN: 2, ERROR: 3, FATAL: 3 };
const LEVELS = [['1', t('instance_console.all')], ['2', t('instance_console.warnings_and_errors')], ['3', t('instance_console.errors')]];

export function consoleCard(instance) {
  let lines = [];
  let last = 0;
  let minRank = 1;
  let needle = '';
  let follow = true;
  let offConsole = null;

  let searchTimer = null;
  const out = h('div', { class: 'console', role: 'log', 'aria-live': 'off', tabindex: 0, 'aria-label': t('instance_console.game_console') });
  const list = virtualList({ className: 'console-lines', estimate: LINE_PX, scroller: out, key: (l) => l.seq,
    render: (l) => h('div', { class: `console-line lv-${String(l.level).toLowerCase()}` }, l.text) });
  const passes = (l) => (RANK[l.level] ?? 1) >= minRank && (!needle || l.text.toLowerCase().includes(needle));
  const empty = () => h('p', { class: 'dim console-empty' }, lines.length ? t('instance_console.no_lines_match') : t('instance_console.console_output_appears_here_when_the'));
  const scroll = () => { if (follow) requestAnimationFrame(() => list.scrollToEnd()); };

  const redraw = () => {
    const rows = lines.filter(passes);
    if (rows.length) { if (list.el.parentNode !== out) out.replaceChildren(list.el); list.setItems(rows); list.attach(); } else out.replaceChildren(empty());
    scroll();
  };
  const add = (batch) => {
    const fresh = batch.filter((l) => l.seq > last || l.seq === 1);
    if (!fresh.length) return;
    if (fresh[0].seq === 1) lines = [];
    last = fresh.at(-1).seq;
    lines = lines.concat(fresh).slice(-KEEP);
    redraw();
  };

  const search = h('input', { class: 'input', type: 'search', placeholder: t('instance_console.search'), 'aria-label': t('instance_console.search_the_console'),
    oninput: (e) => { needle = e.target.value.toLowerCase(); clearTimeout(searchTimer); searchTimer = setTimeout(redraw, SEARCH_MS); } });
  const exportLog = async () => {
    try { toast.success(t('instance_console.saved_to_value1', { value1: await api.export_console(instance.id) })); } catch (e) { toast.error(e.message); }
  };
  // After a crash the quickest way to tell whether a mod is to blame is to start without them.
  const crashed = h('div', { hidden: true });
  const drawCrash = () => {
    const bad = instance.type !== 'horizon' && store.get().games[instance.id]?.state === 'crashed';
    crashed.hidden = !bad;
    crashed.replaceChildren(...(bad ? [banner({ kind: 'warning', title: t('instance_console.the_game_crashed'), body: t('instance_console.start_in_safe_mode_to_see'),
      actions: [button({ label: t('common.start_in_safe_mode'), icon: 'shield-check', size: 'sm', onclick: () => startSafeMode(instance) })] })] : []));
  };
  const unwatch = store.select((s) => s.games[instance.id]?.state, () => { if (el.isConnected) drawCrash(); });
  const el = h('section', { class: 'card' },
    h('div', { class: 'row between' }, h('h2', { class: 'section-title' }, t('instance_console.console')),
      h('div', { class: 'row' }, search,
        select({ name: 'level', label: t('instance_console.log_level'), options: LEVELS, value: '1', onChange: (v) => { minRank = Number(v); redraw(); } }),
        h('label', { class: 'row console-follow' }, toggle({ name: 'follow', label: t('instance_console.follow_new_lines'), checked: true, onChange: (v) => { follow = v; scroll(); } }), h('span', { class: 'dim' }, t('instance_console.follow'))),
        h('button', { class: 'btn btn-sm', type: 'button', onclick: exportLog }, t('common.export')))),
    crashed, out);

  return {
    el,
    start: async () => {
      offConsole = on('console', (e) => { if (e.instance_id === instance.id) add(e.lines); });
      try { add(await api.get_console(instance.id, 0)); } catch (e) { toast.error(e.message); }
      redraw();
      drawCrash();
    },
    stop: () => { offConsole?.(); unwatch(); clearTimeout(searchTimer); list.stop(); },
  };
}
