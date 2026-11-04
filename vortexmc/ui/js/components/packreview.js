// Import review for a modpack: what it is, what it will download and unpack, and what must be confirmed first.
// Resolves with the install options, or null when cancelled. Every string from the pack is shown as plain text.
import { api } from '../api.js';
import { h } from './dom.js';
import { icon } from './icons.js';
import { openDialog } from './dialog.js';
import { banner } from './ui.js';
import { checkbox, formField } from './controls.js';
import { toast } from './toast.js';
import { formatSize } from '../pages/instance/mods_row.js';

const SHOWN = 8;
const SOURCE = { modrinth: 'Modrinth', curseforge: 'CurseForge', file: 'A file on this computer' };

const kv = (rows) => h('dl', { class: 'kv' }, rows.filter(Boolean).flatMap(([k, v]) => [h('dt', {}, k), h('dd', {}, v)]));
const more = (list, n) => (list.length > n ? h('li', { class: 'dim' }, `and ${list.length - n} more`) : null);

function skippedBlock(skipped) {
  if (!skipped.length) return null;
  return h('div', { class: 'stack' },
    banner({ kind: 'warning', title: `${skipped.length} file${skipped.length === 1 ? '' : 's'} cannot be installed automatically`,
      body: 'They are left out. Download them yourself from their pages if the pack needs them.' }),
    h('ul', { class: 'problem-list pack-list' }, skipped.slice(0, SHOWN).map((s) => h('li', {}, h('strong', {}, s.title), h('span', { class: 'dim' }, ` · ${s.reason} `),
      s.page ? h('button', { class: 'btn btn-sm btn-ghost', type: 'button', onclick: () => api.open_content_page(s.page).catch((e) => toast.error(e.message)) }, icon('external-link'), 'Open page') : null)),
    more(skipped, SHOWN)));
}

function programsBlock(r) {
  if (!r.program_count) return null;
  return h('div', { class: 'stack' },
    banner({ kind: 'danger', title: 'This pack contains programs or scripts', body: 'They would be copied next to the game but VortexMC never runs them. Only continue if you trust where this pack came from.' }),
    h('ul', { class: 'problem-list pack-list' }, r.programs.map((p) => h('li', { class: 'mono' }, p)), r.program_count > r.programs.length ? h('li', { class: 'dim' }, `and ${r.program_count - r.programs.length} more`) : null));
}

export function reviewDialog(r) {
  return new Promise((resolve) => {
    const st = { name: r.name, optional: new Set(), skipped: r.skipped.length === 0, programs: r.program_count === 0 };
    let answer = null;
    const nameInput = h('input', { class: 'input', type: 'text', value: r.name, maxlength: 64, 'aria-label': 'Instance name', oninput: (e) => { st.name = e.target.value; sync(); } });
    const go = h('button', { class: 'btn btn-primary', type: 'button', onclick: () => {
      answer = { name: st.name.trim(), optional: [...st.optional], accept_skipped: r.skipped.length > 0, accept_programs: r.program_count > 0 };
      dlg.close();
    } }, 'Install');
    const sync = () => { go.disabled = !(st.name.trim() && st.skipped && st.programs); };
    const optional = r.optional.length ? h('div', { class: 'stack' }, h('h3', {}, 'Optional files'), h('p', { class: 'dim' }, 'The pack marks these as optional. Pick the ones you want.'),
      ...r.optional.slice(0, 60).map((o) => checkbox({ name: `opt-${o.path}`, label: `${o.title}${o.size ? ` (${formatSize(o.size)})` : ''}`, checked: false,
        onChange: (on) => { on ? st.optional.add(o.path) : st.optional.delete(o.path); } }))) : null;
    const body = h('div', { class: 'pack-review stack' },
      kv([['Pack', `${r.name}${r.version ? ` ${r.version}` : ''}`], r.author ? ['Author', r.author] : null, ['From', r.source_name ? `${SOURCE[r.source] ?? r.source}: ${r.source_name}` : (SOURCE[r.source] ?? r.source)],
        ['Minecraft', r.mc_version], ['Loader', r.loader ? `${r.loader_label} ${r.loader_version}` : 'None (vanilla)'],
        ['Downloads', `${r.files} file${r.files === 1 ? '' : 's'}${r.download_bytes ? ` · ${formatSize(r.download_bytes)}` : ''}`],
        ['In the pack', `${r.overrides.files} file${r.overrides.files === 1 ? '' : 's'} · ${formatSize(r.overrides.bytes) || '0 KB'}`],
        ['Contacts', r.hosts.join(', ') || 'No download sites']]),
      r.summary ? h('p', { class: 'dim' }, r.summary) : null,
      ...r.problems.filter((p) => p.code === 'loader' || p.code === 'note').map((p) => banner({ kind: p.level === 'warning' ? 'warning' : 'info', body: p.message })),
      r.overrides.jars ? banner({ kind: 'info', title: `${r.overrides.jars} mod file${r.overrides.jars === 1 ? '' : 's'} come inside the pack`, body: 'They are not downloaded from Modrinth or CurseForge, so VortexMC cannot check them against a site.' }) : null,
      r.server_only ? h('p', { class: 'dim' }, `${r.server_only} server-only file${r.server_only === 1 ? ' is' : 's are'} skipped.`) : null,
      skippedBlock(r.skipped), programsBlock(r), optional,
      formField({ label: 'Instance name', control: nameInput, id: 'pack-name' }),
      r.skipped.length ? checkbox({ name: 'ok-skipped', label: `Install without the ${r.skipped.length} file${r.skipped.length === 1 ? '' : 's'} listed above`, checked: false, onChange: (on) => { st.skipped = on; sync(); } }) : null,
      r.program_count ? checkbox({ name: 'ok-programs', label: 'I trust this pack and want to copy these files', checked: false, onChange: (on) => { st.programs = on; sync(); } }) : null);
    const dlg = openDialog({ title: `Install ${r.name}`, body, wide: true, actions: [
      h('button', { class: 'btn', type: 'button', onclick: () => dlg.close() }, 'Cancel'), go] });
    dlg.el.addEventListener('close', () => resolve(answer));
    sync();
  });
}
