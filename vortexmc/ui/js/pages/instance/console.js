// Live console: level filter, search, follow, export. Shows what `console_store.js` keeps, so lines that arrive while
// this page is closed are here when it opens again.
import { api } from '../../api.js';
import { h } from '../../components/dom.js';
import { select, toggle } from '../../components/controls.js';
import { toast } from '../../components/toast.js';
import { banner, button } from '../../components/ui.js';
import { startSafeMode } from '../../components/safemode.js';
import { store } from '../../store.js';
import { consoleFeed } from '../../console_store.js';
import { virtualList } from '../../components/vlist.js';
import { t } from '../../i18n.js';

const LINE_PX = 20;
const SEARCH_MS = 150;
const RANK = { TRACE: 0, DEBUG: 0, INFO: 1, WARN: 2, ERROR: 3, FATAL: 3 };
const LEVELS = [['1', t('instance_console.all')], ['2', t('instance_console.warnings_and_errors')], ['3', t('instance_console.errors')]];

export function consoleCard(instance) {
  let lines = [];
  let minRank = 1;
  let needle = '';
  let follow = true;
  let detach = null;
  let stopped = false;

  let searchTimer = null;
  const out = h('div', { class: 'console', role: 'log', 'aria-live': 'off', tabindex: 0, 'aria-label': t('instance_console.game_console') });
  const list = virtualList({ className: 'console-lines', keepRows: true, estimate: LINE_PX, scroller: out, key: (l) => l.seq,
    render: (l) => h('div', { class: `console-line lv-${String(l.level).toLowerCase()}` }, l.text) });
  const passes = (l) => (RANK[l.level] ?? 1) >= minRank && (!needle || l.text.toLowerCase().includes(needle));
  const empty = () => h('p', { class: 'dim console-empty' }, lines.length ? t('instance_console.no_lines_match') : t('instance_console.console_output_appears_here_when_the'));
  const scroll = () => { if (follow) requestAnimationFrame(() => list.scrollToEnd()); };

  const redraw = () => {
    const rows = lines.filter(passes);
    if (rows.length) { if (list.el.parentNode !== out) out.replaceChildren(list.el); list.setItems(rows); list.attach(); } else out.replaceChildren(empty());
    scroll();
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
      try {
        const off = await consoleFeed.attach(instance.id, (next) => { lines = next; redraw(); });
        if (stopped) off(); else detach = off;
      } catch (e) { toast.error(e.message); }
      redraw();
      drawCrash();
    },
    stop: () => { stopped = true; detach?.(); unwatch(); clearTimeout(searchTimer); list.stop(); },
  };
}
