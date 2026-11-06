// Restoring a world from the world trash, and the typed confirmation for deleting one for good.
// Restore asks only when it must: the instance is gone (pick another) or the name is taken (rename or replace; the
// replaced world goes to the world trash, so nothing is lost either way).
import { api } from '../../api.js';
import { h } from '../../components/dom.js';
import { openDialog } from '../../components/dialog.js';
import { select } from '../../components/controls.js';
import { textInput } from '../../components/inputs.js';
import { toast } from '../../components/toast.js';
import { t as tr } from '../../i18n.js';

function choose({ title, body, actions, from }) {
  return new Promise((resolve) => {
    let answer = null;
    const dlg = openDialog({ title, body, from, actions: [
      h('button', { class: 'btn', type: 'button', onclick: () => dlg.close() }, tr('common.cancel')),
      ...actions.map(([value, label, cls]) => h('button', { class: `btn ${cls}`, type: 'button', onclick: () => { answer = typeof value === 'function' ? value() : value; dlg.close(); } }, label))] });
    dlg.el.addEventListener('close', () => resolve(answer));
  });
}

async function pickInstance(item, from) {
  const { instances } = await api.list_instances();
  const usable = instances.filter((i) => i.type !== 'horizon');
  if (!usable.length) { toast.error(tr('world_trash.no_instance_to_restore_into')); return null; }
  let chosen = usable[0].id;
  const field = select({ name: 'wt-target', label: tr('world_trash.restore_into'), value: chosen, options: usable.map((i) => [i.id, i.name]), onChange: (v) => { chosen = v; } });
  return choose({ title: tr('world_trash.instance_gone_title', { title: item.world_name }), from,
    body: h('div', { class: 'stack' }, h('p', { class: 'dim' }, tr('world_trash.instance_gone_body')), field),
    actions: [[() => chosen, tr('common.restore'), 'btn-primary']] });
}

// Returns true when the world is back.
export async function restoreFlow(item, from) {
  let target = '';
  let mode = 'ask';
  for (let step = 0; step < 3; step++) {
    try {
      const r = await api.restore_world_trash(item.id, target, mode);
      toast.success(r.renamed ? tr('world_trash.restored_as', { name: r.name }) : tr('world_trash.restored', { title: item.world_name }));
      return true;
    } catch (e) {
      if (e.code === 'world_trash_no_instance') {
        target = await pickInstance(item, from);
        if (!target) return false;
      } else if (e.code === 'world_conflict') {
        mode = await choose({ title: tr('world_trash.name_taken_title'), from, body: h('p', { class: 'dim' }, tr('world_trash.name_taken_body', { name: e.details?.name ?? item.folder })),
          actions: [['replace', tr('transfer.replace'), 'btn-danger'], ['rename', tr('world_trash.keep_both'), 'btn-primary']] });
        if (!mode) return false;
      } else { toast.error(e.message); return false; }
    }
  }
  return false;
}

// "Type the name to confirm": the button wakes only when the text matches.
export function confirmTyped({ title, body, word, confirm }) {
  return new Promise((resolve) => {
    let answer = false;
    const go = h('button', { class: 'btn btn-danger', type: 'button', disabled: true, onclick: () => { answer = true; dlg.close(); } }, confirm);
    const input = textInput({ name: 'confirm-name', label: tr('world_trash.type_to_confirm', { word }), placeholder: word,
      onInput: (v) => { go.disabled = v.trim() !== word; } });
    const dlg = openDialog({ title, body: h('div', { class: 'stack' }, h('p', { class: 'dim' }, body),
      h('label', { class: 'field-label' }, tr('world_trash.type_to_confirm', { word })), input),
    actions: [h('button', { class: 'btn', type: 'button', onclick: () => dlg.close() }, tr('common.cancel')), go] });
    dlg.el.addEventListener('keydown', (e) => { if (e.key === 'Enter' && !go.disabled) go.click(); });
    dlg.el.addEventListener('close', () => resolve(answer));
  });
}
