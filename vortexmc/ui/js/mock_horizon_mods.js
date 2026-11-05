// Mock of Horizon's registry, updates, sets, packs and config files (?mock=1). Invented names. `&registry=hostile` lists a project
// with hostile text and `&registry=down` fails, so those states can be seen.
const q = new URLSearchParams(location.search);
const HOSTILE = { id: 'evil', kind: 'mod', source: 'horizon', title: '<img src=x onerror=alert(1)>', summary: '<script>alert(1)</script>', author: '"><b>x', version: '1', license: 'MIT', downloads: 1, signed: false, official: false, permission: 'May add blocks, items, mob effects and entity types to your worlds.', page: 'https://github.com/horizon-rust/horizon-mods', commit: '' };
const hit = (h, mods) => ({ categories: h.kind === 'shader' ? ['shadows'] : ['utility'], icon: '', published: '2026-11-03', hooks: null, cannot: '', installed: mods.some((m) => m.id === h.id), has_update: false, ...h });

export function mockHorizonMods({ ok, fail, mockTask, mods, hits, row, setState }) {
  const all = () => [...hits, ...(q.get('registry') === 'hostile' ? [HOSTILE] : []), { id: 'cozy', kind: 'modpack', source: 'horizon', title: 'Cozy', summary: 'A calm starter set.', author: 'Someone', version: '1.0.0', license: 'MIT', downloads: 57, signed: false, official: false, permission: 'Installs the registry mods it lists into this instance.', page: 'https://github.com/horizon-rust/horizon-mods', commit: '' }].map((h) => hit(h, mods));
  const history = [];
  let sets = [{ id: 'a1b2c3d4', name: 'Building', mods: ['lumen_hud', 'glow_blocks'] }];
  let previous = null;
  const on = () => mods.filter((m) => m.enabled && m.toggle).map((m) => m.id);
  const view = () => [{ id: 'vanilla', name: 'Vanilla Horizon', mods: [], builtin: true }, ...sets].map((s) => ({ ...s, count: s.mods.length, missing: [], built: s.builtin === true, active: [...s.mods].sort().join() === [...on()].sort().join() }));
  const apply = (ids) => { for (const m of mods) if (m.toggle) m.enabled = ids.includes(m.id); };
  const review = { kind: 'modpack', handle: 'h1', name: 'Cozy', version: '1.0.0', author: 'Someone', source: 'horizon', source_name: '', mc_version: '26.3', loader: '', loader_label: '', loader_version: '', files: 2, download_bytes: 90000,
    overrides: { files: 1, bytes: 2048, jars: 0 }, total_files: 3, total_bytes: 92048, hosts: ['github.com'], summary: 'A calm starter set.', problems: [{ code: 'note', level: 'warning', message: '1 of these mods is native code. Nothing compiles now: you review them again before the game is prepared.' }], server_only: 0, skipped: [], programs: [], program_count: 0, jvm_args: '', args: [], launch_commands: [], optional: [], needs_version: false, fixed_name: true };
  const configs = [{ file: 'lumen_hud.json', size: 62, editable: true, changed: 0 }, { file: 'huge.json', size: 900000, editable: false, changed: 0 }];
  let text = '{\n  "scale": 2\n}\n';
  return {
    history: () => structuredClone(history),
    methods: {
      horizon_registry_search: (id, query, kind, category, sort) => {
        if (q.get('registry') === 'down') return fail('network', 'Horizon\'s registry could not be reached.');
        const list = all().filter((h) => (!kind || h.kind === kind) && (!category || h.categories.includes(category)) && h.title.toLowerCase().includes(query.toLowerCase()));
        if (sort === 'name') list.sort((a, b) => a.title.localeCompare(b.title));
        return ok({ hits: list, categories: [...new Set(all().flatMap((h) => h.categories))].sort() });
      },
      horizon_registry_project: (id, pid) => {
        const h = all().find((x) => x.id === pid);
        if (!h) return fail('not_found', 'Horizon\'s registry does not list that project');
        return ok({ ...h, channel: 'native', description: '# About\n\nA **made-up** project.\n\n- One thing\n- [A link](https://github.com/horizon-rust/horizon-mods)\n- [Bad link](javascript:alert(1))', screenshots: [], source_url: h.page, tags: ['hud'], owners: ['someone'], installed_version: '', game: '26.3', game_ok: true, capabilities: h.kind === 'mod' ? ['registries'] : [], side: 'client', requires: h.kind === 'modpack' ? [{ id: 'lumen_hud', version: '2.0.0' }] : [], revoked: '',
          versions: [{ version: h.version, published: '2026-11-03', changelog: 'First **release**.', game: '26.3', size: 48000, fits: true, revoked: false }] });
      },
      horizon_registry_install: (id, ids) => mockTask('Installing Horizon mods', () => { for (const pid of ids) { const h = all().find((x) => x.id === pid); mods.push(row(h.kind === 'mod' ? 'content' : 'native', pid, h.title)); } setState('not_built'); return { installed: ids, natives: 1, ready: false }; }),
      horizon_check_updates: () => ok({ updates: mods.filter((m) => m.update).map((m) => ({ file: m.file, id: m.id, name: m.name, kind: m.kind, from: m.version, ...m.update })) }),
      horizon_update_mods: () => mockTask('Updating Horizon mods', () => { const list = mods.filter((m) => m.update); for (const m of list) { m.version = m.update.version; m.update = null; } history.unshift({ id: '1-abcd', label: `Updated ${list.length} mods`, time: 0, files: list.length }); return { updated: list.map((m) => m.id), change_id: '1-abcd', natives: 0, ready: true }; }),
      horizon_rollback_mods: () => { history.shift(); return ok({ label: 'Updated' }); },
      horizon_reveal_mod: () => ok(true),
      horizon_sets: () => ok({ sets: view(), can_undo: previous !== null }),
      horizon_set_save: (id, name) => { const set = { id: String(sets.length).padStart(8, 'b'), name, mods: on() }; sets.push(set); return ok(set); },
      horizon_set_remove: (id, sid) => { sets = sets.filter((s) => s.id !== sid); return ok(true); },
      horizon_set_switch: (id, sid) => { previous = on(); const set = view().find((s) => s.id === sid); apply(set.mods); return ok({ name: set.name, built: Boolean(set.builtin), missing: [] }); },
      horizon_set_undo: () => { apply(previous ?? []); previous = null; return ok({ built: true, missing: [] }); },
      horizon_pack_review: () => mockTask('Reading a modpack', () => review),
      horizon_pack_install: () => mockTask('Installing a modpack', () => { setState('not_built'); return { id: 'cozy', mods: 2, ready: false }; }),
      horizon_pack_discard: () => ok(true),
      horizon_pack_export_plan: () => ok({ mods: mods.filter((m) => m.source === 'registry' && m.toggle), left_out: mods.filter((m) => m.source === 'local'), game: '26.3', name: 'Mock' }),
      horizon_pack_export: () => ok({ file: 'mock-1.0.0.hpack', mods: 2, left_out: [] }),
      horizon_configs: () => ok(structuredClone(configs)),
      horizon_config_read: (id, file) => ok({ file, text, sha: 'sha' }),
      horizon_config_write: (id, file, value) => { text = value; return ok({ backup: '1', sha: 'sha' }); },
      horizon_config_undo: () => ok(true),
    },
  };
}
