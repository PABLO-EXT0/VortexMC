// Mods' text config files, from the game's config folder. Saving keeps a backup; Undo puts it back.
import { api } from '../../api.js';
import { h } from '../../components/dom.js';
import { icon } from '../../components/icons.js';
import { openDialog } from '../../components/dialog.js';
import { emptyNote } from '../../components/lightbox.js';
import { formatBytes } from '../../components/format.js';
import { toast } from '../../components/toast.js';
import { t } from '../../i18n.js';

async function edit(instance, file) {
  let doc;
  try { doc = await api.horizon_config_read(instance.id, file); } catch (e) { toast.error(e.message); return; }
  const area = h('textarea', { class: 'input hconfig-text', spellcheck: 'false', 'aria-label': file });
  area.value = doc.text;
  const save = async () => {
    try {
      const done = await api.horizon_config_write(instance.id, file, area.value, doc.sha);
      dlg.close();
      toast.success(t('hmods.config_saved', { file }), { label: t('common.undo'), onclick: () => api.horizon_config_undo(instance.id, file, done.backup).catch((e) => toast.error(e.message)) });
    } catch (e) { toast.error(e.message); }
  };
  const dlg = openDialog({ title: file, wide: true, body: area,
    actions: [h('button', { class: 'btn', type: 'button', onclick: () => dlg.close() }, t('common.cancel')), h('button', { class: 'btn btn-primary', type: 'button', onclick: save }, t('common.save'))] });
}

export function configCard(instance) {
  const list = h('div', { class: 'stack' });
  const row = (c) => h('li', { class: 'list-row' },
    h('div', { class: 'list-main' }, h('strong', { class: 'mono' }, c.file), h('div', { class: 'dim' }, formatBytes(c.size))),
    h('button', { class: 'btn btn-sm', type: 'button', disabled: !c.editable || null, onclick: () => edit(instance, c.file) }, icon('settings'), t(c.editable ? 'common.edit' : 'hmods.config_too_big')));
  const reload = async () => {
    try {
      const files = await api.horizon_configs(instance.id);
      list.replaceChildren(files.length ? h('ul', { class: 'list' }, files.map(row)) : emptyNote('settings', t('hmods.no_configs')));
    } catch (e) { toast.error(e.message); }
  };
  return { el: h('section', { class: 'card stack' }, h('h2', { class: 'section-title' }, t('hmods.configs')), h('p', { class: 'dim' }, t('hmods.configs_note')), list), reload };
}
