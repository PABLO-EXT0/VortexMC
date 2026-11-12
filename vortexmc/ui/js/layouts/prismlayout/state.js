// What only Prism Layout keeps: instance groups, which are collapsed, notes and a few switches. Saved as ui.prismlayout
// (core/appearance_schema.py _prismlayout checks it), so it travels with the settings file and survives a layout switch.
import { commit, currentUi } from '../../theme.js';
import { h } from '../../components/dom.js';
import { openDialog } from '../../components/dialog.js';
import { formField } from '../../components/controls.js';
import { t } from '../../i18n.js';

const NAME_MAX = 60;                      // NAME_MAX and _BAD_NAME in core/appearance_schema.py
const BAD = /[<>{}]|:\/\/|url\(/i;

export function prismState() {
  const s = currentUi().prismlayout ?? {};
  return { ...s, groups: s.groups ?? {}, collapsed: s.collapsed ?? [], notes: s.notes ?? {} };
}
export const saveState = (patch) => commit({ prismlayout: { ...prismState(), ...patch } });

// The group an instance is in, or null (Prism's "Ungrouped").
export const groupOf = (st, id) => Object.keys(st.groups).find((name) => st.groups[name].includes(id)) ?? null;

// [{ name, list }] in the order the view shows them: named groups by name, then the ungrouped instances (name null).
// A group whose instances are all gone is not shown; the ungrouped section is shown whenever it has something, or nothing else exists.
export function groupsOf(st, instances) {
  const named = Object.keys(st.groups).sort((a, b) => a.localeCompare(b))
    .map((name) => ({ name, list: instances.filter((i) => st.groups[name].includes(i.id)) })).filter((g) => g.list.length);
  const taken = new Set(named.flatMap((g) => g.list.map((i) => i.id)));
  const rest = instances.filter((i) => !taken.has(i.id));
  return rest.length || !named.length ? [...named, { name: null, list: rest }] : named;
}

// Prism's "Change Group": an editable list of the groups there are. Resolves with the group name, '' for no group, or
// null when cancelled.
export function changeGroupDialog(instance) {
  return new Promise((resolve) => {
    const st = prismState();
    let answer = null;
    const listId = 'pl-group-names';
    const input = h('input', { class: 'input', value: groupOf(st, instance.id) ?? '', maxlength: NAME_MAX, list: listId, placeholder: t('prismlayout.no_group'), spellcheck: 'false', dataset: { key: 'group-input' } });
    const error = h('div', { class: 'field-error', role: 'alert', hidden: true }, t('appearance.name_plain'));
    const save = () => {
      const name = input.value.trim();
      const ok = !BAD.test(name);
      error.hidden = ok;
      input.setAttribute('aria-invalid', String(!ok));
      if (ok) { answer = name; dlg.close(); }
    };
    input.addEventListener('keydown', (e) => { if (e.key === 'Enter') { e.preventDefault(); save(); } });
    const dlg = openDialog({ title: t('prismlayout.change_group_title', { name: instance.name }), body: h('div', {},
      formField({ label: t('prismlayout.group'), control: input, id: 'pl-group-input', hint: t('prismlayout.change_group_hint') }),
      h('datalist', { id: listId }, Object.keys(st.groups).sort((a, b) => a.localeCompare(b)).map((name) => h('option', { value: name }))), error), actions: [
      h('button', { class: 'btn', type: 'button', onclick: () => dlg.close() }, t('common.cancel')),
      h('button', { class: 'btn btn-primary', type: 'button', dataset: { key: 'group-save' }, onclick: save }, t('prismlayout.ok')),
    ] });
    dlg.el.addEventListener('close', () => resolve(answer));
    input.select();
  });
}
