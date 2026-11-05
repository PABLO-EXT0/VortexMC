// Import review for a modpack or an instance zip: what it is, what it will download and unpack, the launch arguments it
// carries, the programs inside it, and what must be confirmed first. Resolves with the install options, or null when
// cancelled. Every string from the pack is shown as plain text.
import { h } from './dom.js';
import { icon } from './icons.js';
import { openDialog } from './dialog.js';
import { banner } from './ui.js';
import { checkbox, formField } from './controls.js';
import { openPage } from './external.js';
import { formatBytes } from './format.js';
import { t } from '../i18n.js';

const SHOWN = 8;
const SOURCE = { modrinth: t('common.modrinth'), curseforge: t('common.curseforge'), file: t('packreview.a_file_on_this_computer'), horizon: t('common.horizon'), launcher: t('packreview.another_launcher') };

const kv = (rows) => h('dl', { class: 'kv' }, rows.filter(Boolean).flatMap(([k, v]) => [h('dt', {}, k), h('dd', {}, v)]));
const more = (list, n) => (list.length > n ? h('li', { class: 'dim' }, t('common.and_value1_more', { value1: list.length - n })) : null);

function skippedBlock(skipped) {
  if (!skipped.length) return null;
  return h('div', { class: 'stack' },
    banner({ kind: 'warning', title: t('packreview.cannot_install', { count: skipped.length }),
      body: t('packreview.they_are_left_out_download_them') }),
    h('ul', { class: 'problem-list pack-list' }, skipped.slice(0, SHOWN).map((s) => h('li', {}, h('strong', {}, s.title), h('span', { class: 'dim' }, ` · ${s.reason} `),
      s.page ? h('button', { class: 'btn btn-sm btn-ghost', type: 'button', onclick: () => openPage(s.page) }, icon('external-link'), t('packreview.open_page')) : null)),
    more(skipped, SHOWN)));
}

function programsBlock(r, what) {
  if (!r.program_count) return null;
  return h('div', { class: 'stack' },
    banner({ kind: 'danger', title: t('packreview.this_what_contains_programs_or_scripts', { what }), body: t('packreview.they_would_be_copied_next_to') }),
    h('ul', { class: 'problem-list pack-list' }, r.programs.map((p) => h('li', { class: 'mono' }, p)), r.program_count > r.programs.length ? h('li', { class: 'dim' }, t('common.and_value1_more', { value1: r.program_count - r.programs.length })) : null));
}

// The JVM arguments the file carries are shown as written; they are applied only when the box is ticked.
function argsBlock(r, st) {
  if (!r.jvm_args && !r.launch_commands.length) return h('p', { class: 'dim' }, t('packreview.it_does_not_change_how_the'));
  const risky = r.args.some((a) => a.level === 'red');
  return h('div', { class: 'stack' },
    r.jvm_args ? banner({ kind: risky ? 'danger' : 'warning', title: t('packreview.it_carries_its_own_jvm_arguments'),
      body: h('div', { class: 'stack' }, h('code', { class: 'risk-value' }, r.jvm_args),
        r.args.length ? h('ul', { class: 'health-list' }, r.args.map((a) => h('li', {}, h('code', {}, a.arg), h('span', { class: 'dim' }, ` ${a.reason}`)))) : null) }) : null,
    r.jvm_args ? checkbox({ name: 'use-args', label: t('packreview.use_these_jvm_arguments_for_the'), checked: false, onChange: (on) => { st.useArgs = on; } }) : null,
    r.launch_commands.length ? banner({ kind: 'info', title: t('packreview.commands_before_or_after_the_game'),
      body: r.launch_commands.map((c) => `${c.name}: ${c.value}`).join(' · ') }) : null);
}

// The review itself, without its frame: the modpack and zip dialog and the import wizard both show this. `extra` adds what
// only that flow has, above the confirmations. `onChange` runs when the answer's validity may have changed.
export function reviewForm(r, { extra = null, onChange = () => {} } = {}) {
  const inst = r.kind === 'instance';
  const folder = r.format === 'launcher';
  const what = folder ? t('packreview.folder') : inst ? 'zip' : 'pack';
  const st = { name: r.name, version: '', optional: new Set(), skipped: r.skipped.length === 0, programs: r.program_count === 0, useArgs: false };
  const valid = () => Boolean((r.fixed_name || st.name.trim()) && st.skipped && st.programs && (!r.needs_version || st.version.trim()));
  const answer = () => ({ name: st.name.trim(), optional: [...st.optional], accept_skipped: r.skipped.length > 0, accept_programs: r.program_count > 0, use_args: st.useArgs, mc_version: st.version.trim() });
  const nameInput = h('input', { class: 'input', type: 'text', value: r.name, maxlength: 64, 'aria-label': t('common.instance_name'), oninput: (e) => { st.name = e.target.value; onChange(); } });
  const versionInput = r.needs_version ? h('input', { class: 'input', type: 'text', maxlength: 64, placeholder: t('packreview.for_example_1_21_1'), 'aria-label': t('common.minecraft_version'), oninput: (e) => { st.version = e.target.value; onChange(); } }) : null;
  const optional = r.optional.length ? h('div', { class: 'stack' }, h('h3', {}, t('packreview.optional_files')), h('p', { class: 'dim' }, t('packreview.the_pack_marks_these_as_optional')),
    ...r.optional.slice(0, 60).map((o) => checkbox({ name: `opt-${o.path}`, label: o.size ? `${o.title} (${formatBytes(o.size)})` : o.title, checked: false,
      onChange: (on) => { on ? st.optional.add(o.path) : st.optional.delete(o.path); } }))) : null;
  const contacts = r.hosts.join(', ') || (folder ? t('packreview.nothing_unless_lookup') : inst ? t('packreview.nothing_everything_is_inside_the_file') : t('packreview.no_download_sites'));
  const body = h('div', { class: 'pack-review stack' },
    kv([[inst ? t('common.instance') : t('packreview.pack'), r.version ? `${r.name} ${r.version}` : r.name], r.author ? [t('packreview.author'), r.author] : null, [t('packreview.from'), r.source_name ? `${SOURCE[r.source] ?? r.source}: ${r.source_name}` : (SOURCE[r.source] ?? r.source)],
      r.source_path ? [t('packreview.folder_path'), r.source_path] : null,
      [t('common.minecraft'), r.mc_version || t('packreview.not_stated')], [t('packreview.loader'), r.loader ? `${r.loader_label} ${r.loader_version}` : t('packreview.none_vanilla')],
      folder ? null : [t('common.downloads'), r.files ? [t('common.files', { count: r.files }), r.download_bytes ? formatBytes(r.download_bytes) : ''].filter(Boolean).join(' · ') : t('packreview.none')],
      [folder ? t('packreview.in_the_folder') : t('packreview.in_the_file'), `${t('common.files', { count: r.overrides.files })} · ${formatBytes(r.overrides.bytes)}`],
      folder ? null : [t('packreview.total'), t('packreview.total_unpacked', { files: t('common.files', { count: r.total_files }), size: formatBytes(r.total_bytes) })],
      [t('packreview.contacts'), contacts]]),
    r.summary ? h('p', { class: 'dim' }, r.summary) : null,
    ...r.problems.filter((p) => p.code === 'loader' || p.code === 'note').map((p) => banner({ kind: p.level === 'warning' ? 'warning' : 'info', body: p.message })),
    r.overrides.jars ? banner({ kind: 'info', title: t('packreview.mods_inside_pack', { count: r.overrides.jars, what }), body: t('packreview.they_are_not_downloaded_from_modrinth') }) : null,
    r.server_only ? h('p', { class: 'dim' }, t('packreview.server_only', { count: r.server_only })) : null,
    skippedBlock(r.skipped), programsBlock(r, what), h('h3', {}, t('packreview.launch_arguments')), argsBlock(r, st), optional, extra,
    versionInput ? formField({ label: t('common.minecraft_version'), control: versionInput, id: 'pack-version', hint: t('packreview.the_file_does_not_say_which') }) : null,
    r.fixed_name ? null : formField({ label: t('common.instance_name'), control: nameInput, id: 'pack-name' }),
    r.skipped.length ? checkbox({ name: 'ok-skipped', label: t('packreview.install_without', { count: r.skipped.length }), checked: false, onChange: (on) => { st.skipped = on; onChange(); } }) : null,
    r.program_count ? checkbox({ name: 'ok-programs', label: t('packreview.i_trust_this_what_and_want', { what }), checked: false, onChange: (on) => { st.programs = on; onChange(); } }) : null);
  return { body, valid, answer };
}

export function reviewDialog(r) {
  const inst = r.kind === 'instance';
  return new Promise((resolve) => {
    let answer = null;
    const form = reviewForm(r, { onChange: () => sync() });
    const go = h('button', { class: 'btn btn-primary', type: 'button', onclick: () => { answer = form.answer(); dlg.close(); } }, inst ? t('packreview.import') : t('common.install'));
    const sync = () => { go.disabled = !form.valid(); };
    const dlg = openDialog({ title: `${inst ? t('packreview.import') : t('common.install')} ${r.name}`, body: form.body, wide: true, actions: [
      h('button', { class: 'btn', type: 'button', onclick: () => dlg.close() }, t('common.cancel')), go] });
    dlg.el.addEventListener('close', () => resolve(answer));
    sync();
  });
}
