// Worlds tab helpers (P10): the per-world menu, the selection toolbar and the drop shelf that appears while a world is
// dragged. Dragging is a shortcut only: every action is also in the menu (and the menu opens with Shift+F10).
import { api } from '../../api.js';
import { h } from '../../components/dom.js';
import { icon } from '../../components/icons.js';
import { button } from '../../components/ui.js';
import { t as tr } from '../../i18n.js';

export function worldMenuItems(w, { busy, locked, onCopy, onMove, onBackup, onFolder, onTrash }) {
  return [
    { label: tr('worlds_move.copy_to'), icon: 'copy', disabled: busy || w.damaged, onSelect: onCopy },
    { label: tr('worlds_move.move_to'), icon: 'folder-open', disabled: busy || locked || w.damaged, onSelect: onMove },
    { separator: true },
    { label: tr('instance_worlds.back_up'), icon: 'hard-drive', disabled: busy || locked, onSelect: onBackup },
    { label: tr('worlds_move.open_folder'), icon: 'folder', onSelect: onFolder },
    { separator: true },
    { label: tr('worlds_move.move_to_trash'), icon: 'trash-2', danger: true, disabled: busy || locked, onSelect: onTrash },
  ];
}

export function selectionBar({ count, busy, locked, onCopy, onMove, onTrash, onClear }) {
  return h('div', { class: 'row xfer-bar', role: 'toolbar', 'aria-label': tr('worlds_move.selected_worlds') },
    h('span', { class: 'xfer-bar-count', role: 'status' }, tr('worlds_move.n_selected', { count })),
    h('div', { class: 'row tight' },
      button({ label: tr('worlds_move.copy_to'), icon: 'copy', size: 'sm', disabled: busy, onclick: (e) => onCopy(e.currentTarget) }),
      button({ label: tr('worlds_move.move_to'), icon: 'folder-open', size: 'sm', disabled: busy || locked, onclick: (e) => onMove(e.currentTarget) }),
      button({ label: tr('worlds_move.move_to_trash'), icon: 'trash-2', size: 'sm', variant: 'danger-quiet', disabled: busy || locked, onclick: onTrash }),
      button({ label: tr('worlds_move.clear_selection'), icon: 'x', size: 'sm', variant: 'ghost', onclick: onClear })));
}

// Other instances as drop targets. Shown only while a world is being dragged; a drop opens the Transfer sheet with that
// world and that instance picked (Copy, or Move when Shift is held). Horizon instances are targets like any other.
export function dropShelf(instance, onDrop) {
  const list = h('div', { class: 'xfer-shelf-list', role: 'list' });
  const shelf = h('div', { class: 'xfer-shelf', hidden: true },
    h('p', { class: 'dim t-small' }, tr('worlds_move.drop_on_an_instance')), list);
  let loaded = false;
  async function fill() {
    if (loaded) return;
    loaded = true;
    try {
      const { instances } = await api.list_instances();
      const others = instances.filter((i) => i.id !== instance.id);
      list.replaceChildren(...(others.length ? others.map((i) => {
        const el = h('div', { class: 'chip xfer-drop', role: 'listitem', dataset: { target: i.id } }, icon(i.type === 'horizon' ? 'zap' : 'box', 16), i.name);
        el.addEventListener('dragover', (e) => { e.preventDefault(); e.dataTransfer.dropEffect = e.shiftKey ? 'move' : 'copy'; el.classList.add('drop-target'); });
        el.addEventListener('dragleave', () => el.classList.remove('drop-target'));
        el.addEventListener('drop', (e) => { e.preventDefault(); el.classList.remove('drop-target'); onDrop(e.dataTransfer.getData('text/plain'), i.id, e.shiftKey ? 'move' : 'copy', el); });
        return el;
      }) : [h('span', { class: 'dim t-small' }, tr('transfer.no_other_instances'))]));
    } catch { loaded = false; }
  }
  fill();
  return { el: shelf, show: () => { fill(); shelf.hidden = false; }, hide: () => { shelf.hidden = true; } };
}
