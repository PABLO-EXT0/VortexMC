// Mock modpack flow for UI work (?mock=1). Names are invented. `deps` are the mock backend's own helpers.
const packs = {};       // handle -> review
const installed = {};   // instance id -> info
let n = 0;

const REVIEW = (handle, name, version, extra = {}) => ({
  handle, format: 'mrpack', name, version, summary: 'An invented pack for previewing the review dialog.', author: 'Mock Author',
  mc_version: '1.21.1', loader: 'fabric', loader_label: 'Fabric', loader_version: '0.16.9', source: 'file', source_name: `${name}.mrpack`,
  files: 42, download_bytes: 58_000_000, hosts: ['cdn.modrinth.com'],
  optional: [{ path: 'mods/lumen-shaders.jar', title: 'Lumen Shaders Bridge', size: 310_000 }, { path: 'resourcepacks/soft-light.zip', title: 'Soft Light', size: 4_200_000 }],
  kind: 'modpack', args: [], jvm_args: '', launch_commands: [], needs_version: false, total_files: 60, total_bytes: 58_096_000,
  skipped: [], server_only: 2, overrides: { files: 18, bytes: 96_000, jars: 0 }, programs: [], program_count: 0, problems: [], ...extra });

const stamp = (r, p) => ({ ...r, ...p });

export function mockModpacks({ ok, fail, mockTask, api, mockMods, find }) {
  const take = (handle) => (packs[handle] ? packs[handle] : null);
  const gone = () => fail('not_found', 'That modpack is no longer available. Pick or download it again.');
  return {
    pick: () => { const handle = `f${String(++n).padStart(15, '0')}`; packs[handle] = REVIEW(handle, 'Quiet Adventure', '1.2.0', { skipped: [{ path: 'mods/closed-source.jar', title: 'Closed Source Mod', code: 'manual_download', page: '', reason: 'The author only allows downloads from their own site.' }],
      problems: [{ level: 'warning', code: 'skipped', message: '1 file cannot be installed automatically.' }] });
      return ok({ handle, name: 'quiet-adventure-1.2.0.mrpack', size: 58_000_000 }); },
    fetch: (source, projectId, versionId) => {
      const handle = `s${String(++n).padStart(15, '0')}`;
      packs[handle] = stamp(REVIEW(handle, projectId.replace(/-/g, ' '), versionId), { source, source_name: projectId, format: source === 'curseforge' ? 'curseforge' : 'mrpack', project_id: projectId, version_id: versionId });
      return mockTask('Downloading the modpack', () => {}).then((r) => ok({ handle, task: r.data }));
    },
    review: (handle) => (take(handle) ? ok(structuredClone(take(handle))) : gone()),
    discard: (handle) => { delete packs[handle]; return ok(true); },
    install: async (handle, options) => {
      const r = take(handle);
      if (!r) return gone();
      if (r.skipped.length && !options.accept_skipped) return fail('validation', 'Some files in this pack cannot be installed automatically. Confirm to install without them.');
      const inst = (await api.create_instance({ name: options.name || r.name, mc_version: r.mc_version, loader: r.loader, loader_version: r.loader_version })).data;
      const t = await mockTask(`Installing ${inst.name}`, () => {
        delete packs[handle];
        installed[inst.id] = { name: r.name, version: r.version, format: r.format, source: r.source, project_id: r.project_id ?? '', version_id: r.version_id ?? '', installed: Date.now() / 1000, files: r.files, can_update: r.source !== 'file' };
      });
      return ok({ instance: { ...inst, state: 'idle' }, task: t.data });
    },
    info: (id) => ok(installed[id] ? structuredClone(installed[id]) : null),
    check: (id) => (installed[id]?.can_update
      ? ok({ current: { id: installed[id].version_id, version: installed[id].version }, latest: { id: 'next', name: 'Version 1.3.0', number: '1.3.0', channel: 'release', date: '2026-10-01T10:00:00Z' }, available: installed[id].version !== '1.3.0' })
      : fail('validation', 'This pack was installed from a file, so it cannot be updated automatically. Install the newer file as a new instance.')),
    update: (id, versionId) => mockTask('Updating the modpack', () => {
      installed[id].version = versionId === 'next' ? '1.3.0' : versionId; installed[id].version_id = versionId;
      mockMods.note(find(id), `Updated ${installed[id].name} to ${installed[id].version}`);
    }),
    preview: (id, o) => ok({ format: o.format, file_name: `${(o.name || 'my-modpack').toLowerCase().replace(/\W+/g, '-')}-${o.version || '1.0.0'}${o.format === 'curseforge' ? '.zip' : '.mrpack'}`,
      listed: 5, bundled: o.include_other ? 2 : 0, disabled: 1, left_out_count: o.include_other ? 0 : 2,
      left_out: o.include_other ? [] : [{ title: 'Tidy Inventory', reason: 'Not listed on this site, so it is not shared by reference.' }, { title: 'Cartography Lib', reason: 'Modrinth does not know this exact file (it was changed or came from elsewhere).' }],
      config_files: o.include_configs ? 12 : 0, config_bytes: o.include_configs ? 48_000 : 0 }),
    export: (id, o) => mockTask('Exporting the modpack', () => {}),
  };
}
