// Export dialog: turn an instance into a .mrpack or CurseForge zip, with a live preview of what goes in and what is left out.
import { api } from '../../api.js';
import { h } from '../../components/dom.js';
import { openDialog } from '../../components/dialog.js';
import { banner } from '../../components/ui.js';
import { checkbox, formField, segmented } from '../../components/controls.js';
import { toast } from '../../components/toast.js';
import { waitTask } from '../../components/waittask.js';
import { formatBytes } from '../../components/format.js';
import { intlLocale, t } from '../../i18n.js';

const SHOWN = 8;

export function exportDialog(instance) {
  const st = { format: 'mrpack', name: instance.name, version: '1.0.0', include_other: false, include_configs: true };
  const preview = h('div', { class: 'stack' }, h('div', { class: 'skeleton dialog-sk' }));
  const exportBtn = h('button', { class: 'btn btn-primary', type: 'button', disabled: true, onclick: () => run() }, t('common.export'));
  let timer = null, token = 0;

  const options = () => ({ format: st.format, name: st.name.trim(), version: st.version.trim(), include_other: st.include_other, include_configs: st.include_configs });
  async function refresh() {
    const mine = ++token;
    exportBtn.disabled = true;
    let p;
    try { p = await api.preview_modpack_export(instance.id, options()); } catch (e) {
      if (mine === token) preview.replaceChildren(banner({ kind: 'danger', body: e.message }));
      return;
    }
    if (mine !== token) return;
    const out = [h('p', {}, new Intl.ListFormat(intlLocale(), { type: 'unit' }).format([t('export.files_by_link', { count: p.listed }), ...(p.bundled ? [t('export.bundled', { count: p.bundled })] : []), ...(p.config_files ? [t('export.config_files', { count: p.config_files, size: formatBytes(p.config_bytes) })] : [])])),
      p.disabled ? h('p', { class: 'dim' }, t('export.disabled_files', { count: p.disabled })) : null];
    if (p.left_out_count) {
      out.push(banner({ kind: 'warning', title: t('export.left_out', { count: p.left_out_count }), body: st.format === 'mrpack'
        ? t('instance_export.only_files_modrinth_knows_by_their') : t('instance_export.only_files_installed_from_curseforge_are') }),
      h('ul', { class: 'problem-list pack-list' }, p.left_out.slice(0, SHOWN).map((o) => h('li', {}, h('strong', {}, o.title), h('span', { class: 'dim' }, ` · ${o.reason}`))),
        p.left_out_count > SHOWN ? h('li', { class: 'dim' }, t('common.and_value1_more', { value1: p.left_out_count - SHOWN })) : null));
    }
    if (st.include_other) out.push(banner({ kind: 'warning', body: t('instance_export.bundled_files_are_copied_into_the') }));
    out.push(h('p', { class: 'dim' }, t('instance_export.saved_as_file_name_in_the', { file_name: p.file_name })));
    preview.replaceChildren(...out.filter(Boolean));
    exportBtn.disabled = !st.name.trim() || !st.version.trim();
  }
  const changed = () => { clearTimeout(timer); timer = setTimeout(refresh, 250); };

  async function run() {
    exportBtn.disabled = true;
    try {
      const task = await api.export_modpack(instance.id, options());
      dlg.close();
      toast.info(t('instance_export.exporting_the_modpack'));
      const { state, error } = await waitTask(task.id);
      if (state === 'done') toast.success(t('instance_export.modpack_exported'), { label: t('instance_export.show_folder'), onclick: () => api.open_folder('exports').catch((e) => toast.error(e.message)) });
      else if (state === 'error') toast.error(error || t('instance_export.the_export_failed'));
    } catch (e) { toast.error(e.message); exportBtn.disabled = false; }
  }

  const input = (key, label, max) => formField({ label, id: `exp-${key}`, control: h('input', { class: 'input', type: 'text', value: st[key], maxlength: max, 'aria-label': label,
    oninput: (e) => { st[key] = e.target.value; exportBtn.disabled = true; changed(); } }) });
  const body = h('div', { class: 'stack' },
    segmented({ name: 'exp-format', label: t('instance_export.format'), options: [['mrpack', t('instance_export.modrinth_mrpack')], ['curseforge', 'CurseForge (.zip)']], value: st.format, onChange: (v) => { st.format = v; refresh(); } }),
    input('name', t('instance_export.pack_name'), 64), input('version', t('common.version'), 32),
    checkbox({ name: 'exp-configs', label: t('instance_export.include_config_files'), checked: true, onChange: (on) => { st.include_configs = on; refresh(); } }),
    checkbox({ name: 'exp-other', label: t('instance_export.bundle_files_that_cannot_be_listed'), checked: false, onChange: (on) => { st.include_other = on; refresh(); } }),
    preview);
  const dlg = openDialog({ title: t('instance_export.export_name', { name: instance.name }), body, wide: true, actions: [h('button', { class: 'btn', type: 'button', onclick: () => dlg.close() }, t('common.cancel')), exportBtn] });
  dlg.el.addEventListener('close', () => clearTimeout(timer));
  refresh();
}
