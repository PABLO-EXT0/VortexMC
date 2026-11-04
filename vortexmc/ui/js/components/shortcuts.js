// Global keyboard shortcuts and the help dialog that lists them.
import { h } from './dom.js';
import { openDialog } from './dialog.js';
import { iconButton } from './ui.js';
import { openPalette } from './palette.js';
import { undoLast } from './toast.js';

const KEYS = [
  [['Ctrl', 'K'], 'Open the command palette'],
  [['Ctrl', ','], 'Open Settings'],
  [['Ctrl', 'Z'], 'Undo the last delete or update while its Undo message shows'],
  [['?'], 'Show this list'],
  [['Esc'], 'Close a dialog or the palette'],
  [['Tab'], 'Move between controls'],
];

export function showShortcuts() {
  const rows = KEYS.map(([keys, what]) => h('div', { class: 'row between' },
    h('span', {}, what), h('span', { class: 'row' }, keys.map((k) => h('span', { class: 'kbd' }, k)))));
  const dlg = openDialog({ title: 'Keyboard shortcuts', body: h('div', { class: 'stack' }, rows),
    actions: [h('button', { class: 'btn', type: 'button', onclick: () => dlg.close() }, 'Close')] });
}

const typing = (t) => t instanceof Element && (t.closest('input, textarea, select, [contenteditable]') !== null);

// host: the top-bar slot that gets the palette button.
export function initShortcuts(host) {
  window.addEventListener('keydown', (e) => {
    const mod = e.ctrlKey || e.metaKey;
    if (mod && !e.altKey && e.key.toLowerCase() === 'k') { e.preventDefault(); openPalette({ showShortcuts }); }
    else if (mod && !e.altKey && e.key === ',') { e.preventDefault(); location.hash = '#/settings'; }
    else if (mod && !e.altKey && !e.shiftKey && e.key.toLowerCase() === 'z' && !typing(e.target) && undoLast()) e.preventDefault();
    else if (e.key === '?' && !mod && !typing(e.target) && !document.querySelector('dialog[open]')) { e.preventDefault(); showShortcuts(); }
  });
  host.append(iconButton({ icon: 'search', label: 'Search or run a command (Ctrl+K)', tip: true, onclick: () => openPalette({ showShortcuts }) }));
}
