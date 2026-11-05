// Mock Packs page data for UI work (?mock=1). Names are invented. &packs=empty starts with nothing; a Horizon instance gets .hshader rows.
const q = new URLSearchParams(location.search);
const state = {};
const VERIFIED = { state: 'verified', source: 'modrinth', source_name: 'Modrinth', reason: "The hash matched the site's when it was installed, and still does." };
const MODIFIED = { state: 'modified', source: 'modrinth', source_name: 'Modrinth', reason: "The file's hash differs from the one checked when it was installed." };
const MANUAL = { state: 'manual', source: '', source_name: '', reason: 'Not installed by VortexMC, so it was never checked against a site\'s hash.' };
const PNG = 'data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAIAAAACCAYAAABytg0kAAAAFElEQVR4nGNkYGD4z8DAwMCAAwAAEQAB9nXWPAAAAABJRU5ErkJggg==';   // i18n-ok

const row = (id, title, extra = {}) => ({ id, file: id.split('/')[1], folder: false, title, description: '', size: 4_200_000, problem: '', icon: true, compat: 'ok', formats: '97',
  tracked: false, source: 'manual', project_id: '', version_id: '', version: '', prov: MANUAL, enabled: false, active: false, ...extra });
const tracked = (extra) => ({ tracked: true, source: 'modrinth', project_id: 'mockpack', version_id: 'v1', version: '1.0', prov: VERIFIED, ...extra });

function seed(instance) {
  if (q.get('packs') === 'empty') return { resource: [], shader: [] };
  const resource = [
    row('resourcepacks/Soft Stones.zip', 'Soft Stones', tracked({ description: 'Gentle stone textures, 32x. Long descriptions are cut with an ellipsis so the row keeps its height at every width.', enabled: true })),
    row('resourcepacks/Quiet GUI.zip', 'Quiet GUI', { description: 'A calmer interface.', enabled: true, compat: 'old', formats: '34' }),
    row('resourcepacks/Warm Leaves.zip', 'Warm Leaves', tracked({ description: 'Autumn all year.', enabled: true, prov: MODIFIED })),
    row('resourcepacks/Tiny Fonts.zip', 'Tiny Fonts', { description: 'Smaller letters.', compat: 'new', formats: '99-101' }),
    row('resourcepacks/Old Sounds', 'Old Sounds', { folder: true, icon: false, description: 'Unpacked folder pack.' }),
    row('resourcepacks/broken.zip', 'broken', { problem: 'No pack.mcmeta at the top of the zip', icon: false, compat: 'unknown', formats: '' }),
  ];
  const horizon = instance.type === 'horizon';
  const shader = horizon
    ? [row('shaderpacks/golden_hour.hshader', 'Golden Hour', { source: 'registry', tracked: true, prov: { ...VERIFIED, source: 'registry', source_name: 'Horizon registry' }, version: '1.0.0', description: 'A warm sky.', icon: false, active: true }),
      row('shaderpacks/cold_light.hshader', 'Cold Light', { version: '0.2.0', icon: false })]
    : [row('shaderpacks/Lumen Shaders.zip', 'Lumen Shaders', tracked({ icon: false, active: !instance.loader })), row('shaderpacks/Dusk.zip', 'Dusk', { icon: false })];
  return { resource, shader };
}

function of(instance) {
  state[instance.id] ??= { ...seed(instance), presets: [], previous: '', history: [], engine: instance.type === 'horizon' ? 'horizon' : (q.get('engine') ?? ''), n: 0, updated: false };
  return state[instance.id];
}

const engineOf = (i, s) => (s.engine ? { engine: s.engine, state: 'ready', offer: 'none' } : { engine: '', state: 'missing', offer: !i.loader ? 'loader' : i.loader === 'forge' ? 'optifine' : 'iris' });

export const mockPacks = ({ ok, fail, mockTask, find }) => {
  const use = (id, fn) => { const i = find(id); if (!i) return fail('not_found', 'Instance not found'); try { return ok(fn(i, of(i))); } catch (e) { return fail('validation', e.message); } };
  const view = (i, s) => {
    const active = s.shader.find((p) => p.active);
    return structuredClone({ type: i.type, mc_version: i.mc_version, loader: i.loader ?? '', format: 97, resource: [...s.resource.filter((r) => r.enabled), ...s.resource.filter((r) => !r.enabled)], shader: s.shader,
      engine: engineOf(i, s), active: active?.file ?? '', active_listed: true, presets: s.presets, previous: s.previous, history: s.history.slice(0, 5) });
  };
  const pack = (s, id) => { const p = [...s.resource, ...s.shader].find((x) => x.id === id); if (!p) throw new Error('That pack is no longer in this instance'); return p; };
  const change = (s, label) => { const c = { id: `c${++s.n}`, label, time: Date.now() / 1000, files: 2, scope: 'packs' }; s.history.unshift(c); return c; };
  const add = (s, kind, name) => {
    const list = kind === 'shader' ? s.shader : s.resource;
    const id = `${kind === 'shader' ? 'shaderpacks' : 'resourcepacks'}/${name}`;
    if (list.some((p) => p.id === id)) throw new Error(`This pack is already installed as ${name}`);
    list.push(row(id, name.replace(/\.[^.]+$/, ''), { icon: false }));
    return { id, title: name };
  };
  return {
    packs_view: (id) => use(id, view),
    pack_thumbnail: (id, p) => use(id, (_i, s) => (pack(s, p).icon ? PNG : null)),
    set_pack_enabled: (id, p, on) => use(id, (_i, s) => { pack(s, p).enabled = on; return on; }),
    reorder_packs: (id, ids) => use(id, (_i, s) => { s.resource = [...ids.map((x) => pack(s, x)), ...s.resource.filter((r) => !r.enabled)]; return true; }),
    remove_pack: (id, p) => use(id, (_i, s) => { const gone = pack(s, p); s.resource = s.resource.filter((x) => x !== gone); s.shader = s.shader.filter((x) => x !== gone); s.trash = gone; return `trash-${++s.n}`; }),
    undo_pack_change: (id) => use(id, (_i, s) => { if (s.trash) { (s.trash.id.startsWith('shader') ? s.shader : s.resource).push(s.trash); s.trash = null; } else { s.history.shift(); s.updated = false; } return 'Undone'; }),
    check_pack_updates: (id) => use(id, (_i, s) => { const p = s.updated ? null : s.resource.find((r) => r.tracked); return { updates: p ? [{ path: p.id, kind: 'resourcepack', title: p.title, version: '2.0', current: '1.0', downloadable: true }] : [], checked: 1, failed: [] }; }),
    update_packs: (id) => { const s = of(find(id)); s.updated = true; const c = change(s, 'Updated Soft Stones'); return mockTask('Updating packs', () => ({ updated: 1, skipped: [], change_id: c.id })); },   // i18n-ok
    switch_pack_version: (id) => { const c = change(of(find(id)), 'Changed version of Soft Stones'); return mockTask('Changing version', () => ({ change_id: c.id })); },   // i18n-ok
    add_pack_file: (id, kind) => use(id, (_i, s) => add(s, kind, `Picked ${++s.n}.zip`)),
    add_pack_dropped: (id, kind, name) => use(id, (_i, s) => add(s, kind, name)),
    set_active_shader: (id, p) => use(id, (_i, s) => { s.shader.forEach((x) => { x.active = x.id === p; }); return p; }),
    save_shader_preset: (id, name) => use(id, (_i, s) => { const pack_ = s.shader.find((x) => x.active); s.presets.push({ id: `p${++s.n}`, name, pack: pack_.file, time: Date.now() / 1000 }); return s.presets.at(-1); }),
    apply_shader_preset: (id, p) => use(id, (_i, s) => { const cur = s.shader.find((x) => x.active); s.previous = cur?.file ?? 'off'; const want = s.presets.find((x) => x.id === p); s.shader.forEach((x) => { x.active = x.file === want.pack; }); return { pack: want.pack }; }),
    restore_shader_preset: (id) => use(id, (_i, s) => { s.shader.forEach((x) => { x.active = x.file === s.previous; }); s.previous = ''; return {}; }),
    delete_shader_preset: (id, p) => use(id, (_i, s) => { s.presets = s.presets.filter((x) => x.id !== p); return true; }),
    shader_engine_offer: (id) => use(id, (i) => ({ available: i.loader !== 'quilt', version: '1.8.2', reason: i.loader === 'quilt' ? 'Iris has no quilt build for this Minecraft yet.' : '', optifine_url: 'https://optifine.net/downloads' })),   // i18n-ok
    install_shader_engine: (id) => mockTask('Adding Iris', () => { of(find(id)).engine = 'iris'; return { added: 2 }; }),   // i18n-ok
  };
};
