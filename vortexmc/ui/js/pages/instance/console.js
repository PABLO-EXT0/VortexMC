// Live console: level filter, search, follow, export. Shows what `console_store.js` keeps, so lines that arrive while
// this page is closed are here when it opens again.
import { api } from '../../api.js';
import { h } from '../../components/dom.js';
import { select, toggle } from '../../components/controls.js';
import { toast } from '../../components/toast.js';
import { banner, button } from '../../components/ui.js';
import { textInput } from '../../components/inputs.js';
import { emptyState } from '../../components/states.js';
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
  let from = 0;   // a layout's Clear hides what is already there (the feed keeps it, so a later open still has the whole log)
  let detach = null;
  let stopped = false;
  let started = false;

  let searchTimer = null;
  const out = h('div', { class: 'console', role: 'log', 'aria-live': 'off', tabindex: 0, 'aria-label': t('instance_console.game_console') });
  const list = virtualList({ className: 'console-lines', keepRows: true, estimate: LINE_PX, scroller: out, key: (l) => l.seq,
    render: (l) => h('div', { class: `console-line lv-${String(l.level).toLowerCase()}` }, l.text) });
  const passes = (l) => l.seq > from && (RANK[l.level] ?? 1) >= minRank && (!needle || l.text.toLowerCase().includes(needle));
  const empty = () => emptyState({ flat: true, iconName: lines.length ? 'search' : 'terminal', title: lines.length ? t('instance_console.no_lines_match') : t('instance_console.no_output_yet'), body: lines.length ? t('instance_console.try_another_word') : t('instance_console.console_output_appears_here_when_the') });
  const scroll = () => { if (follow) requestAnimationFrame(() => list.scrollToEnd()); };

  const redraw = () => {
    const rows = lines.filter(passes);
    if (rows.length) { if (list.el.parentNode !== out) out.replaceChildren(list.el); list.setItems(rows); list.attach(); } else out.replaceChildren(empty());
    scroll();
  };
  const search = textInput({ name: 'console-search', label: t('instance_console.search_the_console'), placeholder: t('instance_console.search'), iconName: 'search', clearable: true, type: 'search',
    onInput: (v) => { needle = v.toLowerCase(); clearTimeout(searchTimer); searchTimer = setTimeout(redraw, SEARCH_MS); } });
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
  const el = h('section', { class: 'card inst-console' },
    h('h2', { class: 'sr-only' }, t('instance_console.console')),
    h('div', { class: 'console-tools' }, search,
      h('div', { class: 'row' },
        select({ name: 'level', label: t('instance_console.log_level'), options: LEVELS, value: '1', onChange: (v) => { minRank = Number(v); redraw(); } }),
        h('label', { class: 'row console-follow' }, toggle({ name: 'follow', label: t('instance_console.follow_new_lines'), checked: true, onChange: (v) => { follow = v; scroll(); } }), h('span', { class: 'dim' }, t('instance_console.follow'))),
        button({ label: t('common.export'), icon: 'download', size: 'sm', onclick: exportLog }))),
    crashed, out);

  return {
    el,
    clear: () => { from = lines.at(-1)?.seq ?? from; redraw(); },
    text: () => lines.filter(passes).map((l) => l.text).join('\n'),
    start: async () => {
      if (started) { list.draw(); scroll(); return; }   // back on the tab: rows measured while hidden need one more pass
      started = true;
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
