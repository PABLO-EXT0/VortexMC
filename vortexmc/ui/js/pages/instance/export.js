// Export dialog: turn an instance into a .mrpack or CurseForge zip, with a live preview of what goes in and what is left out.
import { api } from '../../api.js';
import { h } from '../../components/dom.js';
import { openDialog } from '../../components/dialog.js';
import { banner } from '../../components/ui.js';
import { checkbox, formField, segmented } from '../../components/controls.js';
import { toast } from '../../components/toast.js';
import { waitTask } from '../../components/waittask.js';
import { formatSize } from './mods_row.js';

const SHOWN = 8;

export function exportDialog(instance) {
  const st = { format: 'mrpack', name: instance.name, version: '1.0.0', include_other: false, include_configs: true };
  const preview = h('div', { class: 'stack' }, h('div', { class: 'skeleton dialog-sk' }));
  const exportBtn = h('button', { class: 'btn btn-primary', type: 'button', disabled: true, onclick: () => run() }, 'Export');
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
    const out = [h('p', {}, `${p.listed} file${p.listed === 1 ? '' : 's'} listed by link${p.bundled ? `, ${p.bundled} bundled` : ''}${p.config_files ? `, ${p.config_files} config file${p.config_files === 1 ? '' : 's'} (${formatSize(p.config_bytes)})` : ''}.`),
      p.disabled ? h('p', { class: 'dim' }, `${p.disabled} turned-off file${p.disabled === 1 ? ' is' : 's are'} not included.`) : null];
    if (p.left_out_count) {
      out.push(banner({ kind: 'warning', title: `${p.left_out_count} file${p.left_out_count === 1 ? '' : 's'} left out`, body: st.format === 'mrpack'
        ? 'Only files Modrinth knows by their exact hash are listed. Others are not shared unless you bundle them.' : 'Only files installed from CurseForge are listed. Others are not shared unless you bundle them.' }),
      h('ul', { class: 'problem-list pack-list' }, p.left_out.slice(0, SHOWN).map((o) => h('li', {}, h('strong', {}, o.title), h('span', { class: 'dim' }, ` · ${o.reason}`))),
        p.left_out_count > SHOWN ? h('li', { class: 'dim' }, `and ${p.left_out_count - SHOWN} more`) : null));
    }
    if (st.include_other) out.push(banner({ kind: 'warning', body: 'Bundled files are copied into the pack. Only include files you have the right to share.' }));
    out.push(h('p', { class: 'dim' }, `Saved as ${p.file_name} in the exports folder. Check the config files for private values before you share the pack.`));
    preview.replaceChildren(...out.filter(Boolean));
    exportBtn.disabled = !st.name.trim() || !st.version.trim();
  }
  const changed = () => { clearTimeout(timer); timer = setTimeout(refresh, 250); };

  async function run() {
    exportBtn.disabled = true;
    try {
      const task = await api.export_modpack(instance.id, options());
      dlg.close();
      toast.info('Exporting the modpack');
      const { state, error } = await waitTask(task.id);
      if (state === 'done') toast.success('Modpack exported', { label: 'Show folder', onclick: () => api.open_folder('exports').catch((e) => toast.error(e.message)) });
      else if (state === 'error') toast.error(error || 'The export failed');
    } catch (e) { toast.error(e.message); exportBtn.disabled = false; }
  }

  const input = (key, label, max) => formField({ label, id: `exp-${key}`, control: h('input', { class: 'input', type: 'text', value: st[key], maxlength: max, 'aria-label': label,
    oninput: (e) => { st[key] = e.target.value; exportBtn.disabled = true; changed(); } }) });
  const body = h('div', { class: 'stack' },
    segmented({ name: 'exp-format', label: 'Format', options: [['mrpack', 'Modrinth (.mrpack)'], ['curseforge', 'CurseForge (.zip)']], value: st.format, onChange: (v) => { st.format = v; refresh(); } }),
    input('name', 'Pack name', 64), input('version', 'Version', 32),
    checkbox({ name: 'exp-configs', label: 'Include config files', checked: true, onChange: (on) => { st.include_configs = on; refresh(); } }),
    checkbox({ name: 'exp-other', label: 'Bundle files that cannot be listed by link', checked: false, onChange: (on) => { st.include_other = on; refresh(); } }),
    preview);
  const dlg = openDialog({ title: `Export ${instance.name}`, body, wide: true, actions: [h('button', { class: 'btn', type: 'button', onclick: () => dlg.close() }, 'Cancel'), exportBtn] });
  dlg.el.addEventListener('close', () => clearTimeout(timer));
  refresh();
}
