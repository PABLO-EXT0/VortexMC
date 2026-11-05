// Shared keyboard rules for anything that opens from a top-bar or inline button.
// Esc closes and gives focus back; a press outside closes.
export function dismissable(host, { isOpen, close, trigger }) {
  host.addEventListener('keydown', (e) => {
    if (e.key === 'Escape' && isOpen()) { e.stopPropagation(); close(); trigger.focus(); }
  });
  document.addEventListener('pointerdown', (e) => { if (isOpen() && !host.contains(e.target)) close(); });
}

// Arrow keys, Home and End walk the items of a menu; Tab leaves it.
export function menuKeys(menu, { items, close }) {
  menu.addEventListener('keydown', (e) => {
    const all = items();
    const at = all.indexOf(document.activeElement);
    const to = { ArrowDown: (at + 1) % all.length, ArrowUp: (at - 1 + all.length) % all.length, Home: 0, End: all.length - 1 }[e.key];
    if (to !== undefined) { e.preventDefault(); all[to]?.focus(); } else if (e.key === 'Tab') close();
  });
}
