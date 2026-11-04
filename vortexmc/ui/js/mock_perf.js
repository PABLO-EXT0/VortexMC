// Mock performance + Fast mode for UI work (?mock=1). Names are invented stand-ins; the real list comes from the backend.
const PRESETS = [
  { id: 'low', label: 'Low memory', hint: 'For 3 GB or less: shorter pauses, small regions.', args: ['-XX:+UseG1GC', '-XX:G1HeapRegionSize=4M'] },
  { id: 'balanced', label: 'Balanced', hint: 'A good default for 3 to 8 GB and most mod lists.', args: ['-XX:+UseG1GC', '-XX:G1HeapRegionSize=8M'] },
  { id: 'big', label: 'Big heap', hint: 'For 8 GB or more: larger regions and a larger young generation.', args: ['-XX:+UseG1GC', '-XX:G1HeapRegionSize=16M'] },
];
const MODS = [['sodium', 'Sodium', 'Faster, smoother rendering', 'core'], ['lithium', 'Lithium', 'Faster game logic, same behavior', 'core'],
  ['ferrite-core', 'FerriteCore', 'Uses less memory', 'core'], ['modernfix', 'ModernFix', 'Quicker startup, less memory', 'core'],
  ['immediatelyfast', 'ImmediatelyFast', 'Faster text and menu drawing', 'extra'], ['entityculling', 'Entity Culling', 'Skips drawing what you cannot see', 'extra']];
const installed = {};   // instance id -> Set of slugs
const forPreset = (mb) => (mb <= 3072 ? 'low' : mb <= 8192 ? 'balanced' : 'big');
const recommend = (count) => Math.min(8192, Math.max(2048, Math.ceil((2048 + 35 * count) / 512) * 512));
const detect = (args) => { const p = PRESETS.find((x) => x.args.every((a) => args.split(' ').includes(a))); return p ? p.id : args.trim() ? 'custom' : 'none'; };
const missing = (mc) => (mc.startsWith('26.4') ? new Set(['modernfix', 'entityculling']) : /snapshot/.test(mc) ? new Set(MODS.map((m) => m[0])) : new Set());

export const mockPerf = {
  view(i) {
    const mods = 6 + (installed[i.id]?.size ?? 0);
    const rec = recommend(mods);
    const preset = detect(i.jvm_args);
    return { memory_mb: i.memory_mb, recommended_mb: rec, system_mb: 16384, max_mb: 12288, mod_count: mods, preset,
      extra_args: preset === 'custom' ? [] : i.jvm_args.split(' ').filter((a) => a && !PRESETS.some((p) => p.args.includes(a))),
      recommended_preset: forPreset(rec), presets: structuredClone(PRESETS) };
  },
  preset(i, id) {
    const keep = i.jvm_args.split(' ').filter((a) => a && !PRESETS.some((p) => p.args.includes(a)));
    i.jvm_args = [...(id === 'none' ? [] : PRESETS.find((p) => p.id === id).args), ...keep].join(' ');
    return mockPerf.view(i);
  },
  catalog(mc, i) {
    const off = missing(mc);
    const mods = MODS.map(([slug, title, does, tier]) => ({ slug, title, does, tier, available: !off.has(slug), version: '1.0.0', installed: Boolean(i && installed[i.id]?.has(slug)),
      reason: off.has(slug) ? `No Fabric build for Minecraft ${mc} yet.` : '' }));
    const rec = recommend(mods.filter((m) => m.available).length);
    return { mods, memory_mb: rec, jvm_preset: forPreset(rec) };
  },
  add(i, slugs) {
    const off = missing(i.mc_version);
    const set = (installed[i.id] ??= new Set());
    for (const s of slugs ?? MODS.map((m) => m[0])) if (!off.has(s)) set.add(s);
  },
};
