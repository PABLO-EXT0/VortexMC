// Mod sets: named lists of what is on, with one click to switch. Switching back to a set that was built needs no compile.
import { api } from '../../api.js';
import { h } from '../../components/dom.js';
import { icon } from '../../components/icons.js';
import { badge, iconButton } from '../../components/ui.js';
import { openDialog } from '../../components/dialog.js';
import { toast } from '../../components/toast.js';
import { t } from '../../i18n.js';

function askName() {
  return new Promise((resolve) => {
    let value = null;
    const input = h('input', { class: 'input wide', type: 'text', maxlength: '48', 'aria-label': t('hmods.set_name') });
    const save = () => { if (input.value.trim()) { value = input.value.trim(); dlg.close(); } else input.focus(); };
    const dlg = openDialog({ title: t('hmods.save_set'), body: h('div', { class: 'stack' }, h('p', { class: 'dim' }, t('hmods.save_set_body')), input),
      actions: [h('button', { class: 'btn', type: 'button', onclick: () => dlg.close() }, t('common.cancel')), h('button', { class: 'btn btn-primary', type: 'button', onclick: save }, t('common.save'))] });
    input.addEventListener('keydown', (e) => { if (e.key === 'Enter') save(); });
    dlg.el.addEventListener('close', () => resolve(value));
  });
}

export function setsCard(instance, onChanged) {
  const list = h('ul', { class: 'list' });
  const fail = (e) => toast.error(e.message);
  const reload = async () => { try { draw(await api.horizon_sets(instance.id)); } catch (e) { fail(e); } };
  const after = () => { reload(); onChanged(); };

  const undo = () => api.horizon_set_undo(instance.id).then(after, fail);
  async function use(set) {
    try {
      const done = await api.horizon_set_switch(instance.id, set.id);
      toast.success(t(done.built ? 'hmods.set_on' : 'hmods.set_on_prepare', { name: done.name }), { label: t('common.undo'), onclick: undo });
      if (done.missing.length) toast.info(t('hmods.set_missing', { names: done.missing.join(', ') }));
    } catch (e) { fail(e); }
    after();
  }
  const row = (s) => h('li', { class: 'list-row' },
    h('div', { class: 'list-main' },
      h('div', { class: 'row' }, h('strong', {}, s.name), s.active ? badge(t('hmods.set_active'), 'ok') : null, s.built ? null : badge(t('hmods.set_needs_build'), 'warn')),
      h('div', { class: 'dim' }, s.builtin ? t('hmods.vanilla_note') : t('hmods.set_count', { count: s.count }))),
    s.active ? null : h('button', { class: 'btn btn-sm', type: 'button', onclick: () => use(s) }, t('hmods.use_set')),
    s.builtin ? null : iconButton({ icon: 'trash-2', label: t('hmods.delete_set', { name: s.name }), onclick: () => api.horizon_set_remove(instance.id, s.id).then(reload, fail) }));
  function draw(view) { list.replaceChildren(...view.sets.map(row)); }
  const add = async () => { const name = await askName(); if (name) api.horizon_set_save(instance.id, name).then(reload, fail); };
  return { el: h('section', { class: 'card stack' },
    h('div', { class: 'row between' }, h('h2', { class: 'section-title' }, t('hmods.sets')), h('button', { class: 'btn btn-sm', type: 'button', onclick: add }, icon('plus'), t('hmods.save_set'))),
    h('p', { class: 'dim' }, t('hmods.sets_note')), list), reload };
}
