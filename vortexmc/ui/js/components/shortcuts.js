// Global keyboard shortcuts and the help dialog that lists them.
import { h } from './dom.js';
import { openDialog } from './dialog.js';
import { iconButton } from './ui.js';
import { undoLast } from './toast.js';
import { t as tr } from '../i18n.js';

const KEYS = [
  [[tr('shortcuts.ctrl'), 'K'], tr('shortcuts.open_the_command_palette')],
  [[tr('shortcuts.ctrl'), ','], tr('shortcuts.open_settings')],
  [[tr('shortcuts.ctrl'), 'Z'], tr('shortcuts.undo_the_last_delete_or_update')],
  [['?'], tr('shortcuts.show_this_list')],
  [[tr('shortcuts.esc')], tr('shortcuts.close_a_dialog_or_the_palette')],
  [[tr('shortcuts.tab')], tr('shortcuts.move_between_controls')],
];

export function showShortcuts() {
  const rows = KEYS.map(([keys, what]) => h('div', { class: 'row between' },
    h('span', {}, what), h('span', { class: 'row' }, keys.map((k) => h('span', { class: 'kbd' }, k)))));
  const dlg = openDialog({ title: tr('shortcuts.keyboard_shortcuts'), body: h('div', { class: 'stack' }, rows),
    actions: [h('button', { class: 'btn', type: 'button', onclick: () => dlg.close() }, tr('common.close'))] });
}

const palette = () => import('./palette.js').then((m) => m.openPalette({ showShortcuts }));
const typing = (t) => t instanceof Element && (t.closest('input, textarea, select, [contenteditable]') !== null);

// host: the top-bar slot that gets the palette button.
export function initShortcuts(host) {
  window.addEventListener('keydown', (e) => {
    const mod = e.ctrlKey || e.metaKey;
    if (mod && !e.altKey && e.key.toLowerCase() === 'k') { e.preventDefault(); palette(); }
    else if (mod && !e.altKey && e.key === ',') { e.preventDefault(); location.hash = '#/settings'; }
    else if (mod && !e.altKey && !e.shiftKey && e.key.toLowerCase() === 'z' && !typing(e.target) && undoLast()) e.preventDefault();
    else if (e.key === '?' && !mod && !typing(e.target) && !document.querySelector('dialog[open]')) { e.preventDefault(); showShortcuts(); }
  });
  (window.requestIdleCallback ?? setTimeout)(() => import('./palette.js').catch(() => {}));   // first Ctrl+K opens at once
  host.append(iconButton({ icon: 'search', label: tr('shortcuts.search_or_run_a_command_ctrl'), tip: true, onclick: palette }));
}
