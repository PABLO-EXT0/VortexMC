// Mock compatibility checker for UI work (?mock=1). Names are invented.
// Instances get the duplicate mod from the mock list, except the seeded ones: only Old School has it, so a seeded
// Home shows the usual mix and not a wall of Needs repair. An instance whose name contains "broken" also gets a
// red, amber and blue problem of every kind, so the Issues panel, row marks, badges and the Launch gate can be tried.
const state = {};   // instance id -> { fixed: Set, ignored: {id: {reason}} }
const of = (i) => (state[i.id] ??= { fixed: new Set(), ignored: {} });
const isBroken = (i) => /broken/i.test(i.name);
const isClean = (i) => /^seed-/.test(i.id) && i.id !== 'seed-3';

export function findingsFor(i, mods) {
  const s = of(i);
  const out = [];
  const live = mods.filter((m) => !m.off);
  for (const m of isClean(i) ? [] : live) {
    const twin = live.find((x) => x !== m && x.id === m.id && x.file < m.file);
    if (twin) out.push({ id: `dup-${m.id}`, severity: 'red', rule_id: 'duplicate', title: `${twin.title} ${twin.version} and ${m.title} ${m.version} are the same mod`,
      detail: `Both files declare the id "${m.id}". The loader stops when it finds the same mod twice.`, evidence: 'declared',
      mods_involved: [{ path: `mods/${twin.file}`, title: twin.title }, { path: `mods/${m.file}`, title: m.title }],
      fixes: [{ type: 'disable', label: `Turn off ${twin.title} ${twin.version}`, paths: [`mods/${twin.file}`] }] });
  }
  if (isBroken(i)) {
    const quiet = live.find((m) => m.id === 'quiet');
    const items = [
      { id: 'wrongmc', severity: 'red', rule_id: 'wrong_mc', title: `Made for Minecraft ~1.19, this instance is ${i.mc_version}`, evidence: 'declared',
        detail: 'Quiet Caves says it only works with Minecraft ~1.19. The loader refuses to start with it.',
        mods_involved: quiet ? [{ path: `mods/${quiet.file}`, title: quiet.title }] : [],
        fixes: [{ type: 'find', label: 'Find a matching version', query: 'Quiet Caves' }, ...(quiet ? [{ type: 'disable', label: 'Turn off Quiet Caves', paths: [`mods/${quiet.file}`] }] : [])] },
      { id: 'dep', severity: 'red', rule_id: 'missing_dependency', title: 'Missing dependency: Cartography Lib', evidence: 'declared',
        detail: 'Skyline Maps needs Cartography Lib, which is not installed.', mods_involved: [{ path: 'mods/skyline-1.2.0.jar', title: 'Skyline Maps' }],
        fixes: [{ type: 'find', label: 'Find Cartography Lib', query: 'Cartography Lib' }] },
      ...(i.memory_mb < 4096 ? [{ id: 'ram', severity: 'amber', rule_id: 'ram_low', title: `${i.memory_mb} MB of memory is low for 8 mods`, evidence: 'heuristic',
        detail: 'Packs this size usually run better with about 4096 MB. This is a rule of thumb, not a measurement.', mods_involved: [],
        fixes: [{ type: 'set_memory', label: 'Use 4096 MB', mb: 4096 }] }] : []),
      { id: 'srv', severity: 'amber', rule_id: 'sides_server_only', title: 'Hearth & Home is for servers only', evidence: 'declared',
        detail: 'Its metadata says it runs on servers only, so it does nothing on a client and may print errors.', mods_involved: [{ path: 'mods/hearth-1.0.0.jar', title: 'Hearth & Home' }],
        fixes: [{ type: 'disable', label: 'Turn off Hearth & Home', paths: ['mods/hearth-1.0.0.jar'] }] },
      { id: 'crash', severity: 'blue', rule_id: 'last_crash', title: 'The last launch crashed: NullPointerException', evidence: 'heuristic',
        detail: 'The game stopped with exit code 1. Checking the game files is a cheap first step.', mods_involved: [],
        fixes: [{ type: 'repair', label: 'Check the game files' }] }];
    out.push(...items);
  }
  return out.filter((f) => !s.fixed.has(f.id));
}

const rank = { red: 0, amber: 1, blue: 2 };
export function report(i, mods) {
  const s = of(i);
  const all = findingsFor(i, mods).sort((a, b) => rank[a.severity] - rank[b.severity]);
  const shown = all.filter((f) => !s.ignored[f.id]);
  const counts = { red: 0, amber: 0, blue: 0 };
  shown.forEach((f) => { counts[f.severity] += 1; });
  const summary = { worst: ['red', 'amber', 'blue'].find((k) => counts[k]) ?? '', counts, checked: Date.now() / 1000 };
  return { instance_id: i.id, findings: shown, ignored: all.filter((f) => s.ignored[f.id]).map((f) => ({ ...f, reason: s.ignored[f.id].reason })),
    summary, mods: mods.length, projects: {}, last_crash: null };
}

export const mockHealth = {
  report,
  problemsFor(i, mods) {
    const out = {};
    for (const f of report(i, mods).findings) for (const m of f.mods_involved) (out[m.path] ??= []).push({ id: f.id, severity: f.severity, title: f.title });
    return out;
  },
  ignore(i, mods, id, reason) {
    if (!reason?.trim()) throw new Error('Say why you are ignoring it, so you remember later');
    of(i).ignored[id] = { reason };
    return report(i, mods);
  },
  unignore(i, mods, id) { delete of(i).ignored[id]; return report(i, mods); },
  // Returns { message, undo, task? }. `act` does the work for fixes that change mods or settings.
  fix(i, mods, id, n, store) {
    const f = report(i, mods).findings.find((x) => x.id === id);
    if (!f) throw new Error('That problem is already gone. Check again.');
    const fx = f.fixes[n];
    if (!fx) throw new Error('Unknown fix');
    const s = of(i);
    if (fx.type === 'disable') { fx.paths.forEach((p) => store.toggle(i, p, false)); return { message: `Turned ${fx.paths.length} mod off`, undo: { kind: 'enable', paths: fx.paths } }; }
    if (fx.type === 'set_memory') { const old = i.memory_mb; i.memory_mb = fx.mb; return { message: `Memory set to ${fx.mb} MB`, undo: { kind: 'patch', patch: { memory_mb: old } } }; }
    if (fx.type === 'repair') { s.fixed.add(id); return { message: 'Repairing', task: true, undo: null }; }
    return { message: '', undo: null };
  },
};
