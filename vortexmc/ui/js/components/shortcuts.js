// Global keyboard shortcuts and the help dialog that lists them.
import { h } from './dom.js';
import { openDialog } from './dialog.js';
import { icon } from './icons.js';
import { undoLast } from './toast.js';
import { presetByIndex, stepPreset } from '../preset_engine.js';
import { t as tr } from '../i18n.js';

const KEYS = [
  [[tr('shortcuts.ctrl'), 'K'], tr('shortcuts.open_the_command_palette')],
  [[tr('shortcuts.ctrl'), ','], tr('shortcuts.open_settings')],
  [[tr('shortcuts.ctrl'), 'Z'], tr('shortcuts.undo_the_last_delete_or_update')],
  [[tr('shortcuts.alt'), '1-9'], tr('shortcuts.switch_preset')],
  [[tr('shortcuts.ctrl'), tr('shortcuts.alt'), tr('shortcuts.arrow_keys')], tr('shortcuts.next_preset')],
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
    // e.code, because Alt+digit types a symbol on some keyboard layouts.
    if (e.altKey && !mod && /^Digit[1-9]$/.test(e.code)) { e.preventDefault(); presetByIndex(Number(e.code.slice(5)) - 1); }
    else if (e.ctrlKey && e.altKey && (e.key === 'ArrowLeft' || e.key === 'ArrowRight')) { e.preventDefault(); stepPreset(e.key === 'ArrowLeft' ? -1 : 1); }
    else if (mod && !e.altKey && e.key.toLowerCase() === 'k') { e.preventDefault(); palette(); }
    else if (mod && !e.altKey && e.key === ',') { e.preventDefault(); location.hash = '#/settings'; }
    else if (mod && !e.altKey && !e.shiftKey && e.key.toLowerCase() === 'z' && !typing(e.target) && undoLast()) e.preventDefault();
    else if (e.key === '?' && !mod && !typing(e.target) && !document.querySelector('dialog[open]')) { e.preventDefault(); showShortcuts(); }
  });
  (window.requestIdleCallback ?? setTimeout)(() => import('./palette.js').catch(() => {}));   // first Ctrl+K opens at once
  host.append(h('button', { class: 'search-pill', type: 'button', 'aria-keyshortcuts': 'Control+K', onclick: palette },
    icon('search', 16), h('span', { class: 'search-pill-text' }, tr('shell.search')), h('span', { class: 'kbd', 'aria-hidden': 'true' }, h('span', {}, tr('shortcuts.ctrl')), h('span', {}, 'K'))));
}
