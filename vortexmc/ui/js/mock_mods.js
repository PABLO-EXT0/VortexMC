// Mock mod manager data for UI work (?mock=1). Names are invented. State lives per instance until reload.
const state = {};

const seed = () => [
  { title: 'Lumen Tweaks', id: 'lumen', version: '1.4.0', source: 'modrinth', size: 220_000, latest: '1.5.0' },
  { title: 'Pathfinder Lib', id: 'pathfinder', version: '2.1.0', source: 'modrinth', size: 880_000, role: 'dependency' },
  { title: 'Quiet Caves', id: 'quiet', version: '0.9.2', source: 'curseforge', size: 140_000, latest: '1.0.0' },
  { title: 'Tidy Inventory', id: 'tidy', version: '3.0.1', source: 'modrinth', size: 95_000 },
  { title: 'Skyline Maps', id: 'skyline', version: '1.2.0', source: 'modrinth', size: 410_000 },
  { title: 'Hearth & Home', id: 'hearth', version: '1.0.0', source: 'curseforge', size: 330_000, off: true },
  { title: 'Tidy Inventory', id: 'tidy', version: '2.9.0', source: 'manual', size: 90_000, tracked: false },
  { title: 'Cartography Lib', id: 'cartolib', version: '0.3.0', source: 'manual', size: 70_000, off: true, tracked: false },
];

function of(i) {
  state[i.id] ??= { mods: seed().map((m) => ({ ...m, file: `${m.id}-${m.version}.jar` })), history: [], n: 0 };
  return state[i.id];
}

function view(i) {
  const s = of(i);
  const issues = [];
  const live = s.mods.filter((m) => !m.off);
  for (const m of live) {   // only the same mod twice is reported
    const twin = live.find((x) => x !== m && x.id === m.id && x.file < m.file);
    if (twin) issues.push({ level: 'warning', code: 'duplicate', message: `${twin.title} ${twin.version} and ${m.title} ${m.version} are the same mod (${m.id}), so the game may refuse to start.`,
      paths: [`mods/${twin.file}`, `mods/${m.file}`], fix: { type: 'disable', path: `mods/${twin.file}` }, basis: 'declared' });
  }
  const level = (m) => (issues.some((x) => x.paths.includes(`mods/${m.file}`)) ? 'warning' : '');
  const mods = s.mods.map((m) => ({ path: `mods/${m.file}`, file: m.file, enabled: !m.off, size: m.size, title: m.title, version: m.version, mod_id: m.id,
    loaders: [i.loader], source: m.source, project_id: m.tracked === false ? '' : m.id, version_id: `${m.id}-v${m.version}`, role: m.role ?? '',
    tracked: m.tracked !== false, damaged: false, level: level(m) }));
  issues.forEach((x, n) => { x.id = n; });
  return { mods, issues, history: s.history.map(({ snap, ...h }) => h), loader: i.loader, mc_version: i.mc_version };
}

const find = (s, path) => {
  const m = s.mods.find((x) => `mods/${x.file}` === path);
  if (!m) throw new Error('That mod is no longer in the mods folder');
  return m;
};
const push = (s, label, snap) => { s.history.unshift({ id: `c${++s.n}`, label, time: Date.now() / 1000, files: snap.length, snap }); s.history.length = Math.min(s.history.length, 10); };

export const mockMods = {
  list: view,
  note(i, label) { push(of(i), label, []); },
  toggle(i, path, on) { find(of(i), path).off = !on; return on; },
  remove(i, path) { const s = of(i); const m = find(s, path); s.mods = s.mods.filter((x) => x !== m); push(s, `Removed ${m.file}`, [m]); return s.history[0].id; },
  undo(i, id) {
    const s = of(i);
    const c = s.history.find((x) => x.id === id);
    if (!c) throw new Error('That change can no longer be undone');
    s.mods = c.snap.map((m) => ({ ...m })).concat(s.mods.filter((m) => !c.snap.some((x) => x.id === m.id)));
    s.history = s.history.filter((x) => x !== c);
    return c.label;
  },
  check(i) {
    const found = of(i).mods.filter((m) => m.latest && m.tracked !== false).map((m) => ({ path: `mods/${m.file}`, title: m.title, source: m.source, project_id: m.id, version_id: `${m.id}-v${m.latest}`, version: m.latest, current: m.version, channel: 'release', downloadable: true }));
    return { updates: found, checked: of(i).mods.filter((m) => m.tracked !== false).length, failed: location.search.includes('cferror') ? [{ path: 'mods/quiet-0.9.2.jar', message: 'CurseForge is not configured' }] : [] };
  },
  update(i, paths) {
    const s = of(i);
    const todo = s.mods.filter((m) => m.latest && (!paths.length || paths.includes(`mods/${m.file}`)));
    push(s, todo.length === 1 ? `Updated ${todo[0].title}` : `Updated ${todo.length} mods`, todo.map((m) => ({ ...m })));
    for (const m of todo) { m.version = m.latest; m.file = `${m.id}-${m.latest}.jar`; delete m.latest; }
  },
  switch(i, path, versionId) {
    const s = of(i);
    const m = find(s, path);
    push(s, `Changed version of ${m.title}`, [{ ...m }]);
    m.version = versionId.split('-v1.')[1] ? `1.${versionId.split('-v1.')[1]}` : m.version;
  },
};
