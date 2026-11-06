// Mock worlds, backups, screenshots and servers for UI work (?mock=1). Names are invented stand-ins.
const WORLDS = [
  { folder: 'New World', title: 'Cozy Hills', damaged: false, last_played: 0, mode: 'Survival', hardcore: false, version: '1.21.4', size: 184_000_000, size_exact: true, icon: '' },
  { folder: 'Creative Plot', title: 'Build Plot', damaged: false, last_played: -3, mode: 'Creative', hardcore: false, version: '1.21.4', size: 2_300_000_000, size_exact: false, icon: '' },
  { folder: 'Iron Run', title: 'Iron Run', damaged: false, last_played: -12, mode: 'Survival', hardcore: true, version: '1.21.1', size: 41_000_000, size_exact: true, icon: '' },
  { folder: 'Old Save', title: 'Old Save', damaged: true, last_played: null, mode: '', hardcore: false, version: '', size: 12_000, size_exact: true, icon: '' },
];
const SERVERS = [{ name: 'Friends', address: 'play.example.com', hidden: false, icon: '' }, { name: 'Local test', address: '192.168.1.20:25566', hidden: false, icon: '' },
  { name: 'Retired', address: 'old.example.net', hidden: false, icon: '' }];
const RESULTS = [
  { ok: true, error: '', latency_ms: 38, motd: 'Welcome to the example server\nBe kind, build big', version: 'Paper 1.21.4', online: 7, max: 40, favicon: '' },
  { ok: true, error: '', latency_ms: 4, motd: 'A quiet server', version: '1.21.4', online: 0, max: 10, favicon: '' },
  { ok: false, error: 'No answer within 3 seconds.', latency_ms: null, motd: '', version: '', online: null, max: null, favicon: '' },
];
const day = 86400;
const tile = (n) => `data:image/svg+xml;utf8,${encodeURIComponent(`<svg xmlns="http://www.w3.org/2000/svg" width="640" height="360"><defs><linearGradient id="g" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="hsl(${(n * 47) % 360} 55% 42%)"/><stop offset="1" stop-color="hsl(${(n * 47 + 60) % 360} 60% 24%)"/></linearGradient></defs><rect width="640" height="360" fill="url(#g)"/><circle cx="${120 + n * 37 % 400}" cy="110" r="46" fill="hsl(48 90% 70%)"/></svg>`)}`;
// Mock only: &worlds=fixtures adds the P10 transfer fixtures (newer, older, modded, huge, a link inside, an unreadable level.dat).
const FIXTURES = [
  { folder: 'Future Peaks', title: 'Future Peaks', damaged: false, last_played: -1, mode: 'Survival', hardcore: false, version: '27.1', data_version: 5200, size: 96_000_000, size_exact: true, icon: '' },
  { folder: 'Classic Days', title: 'Classic Days', damaged: false, last_played: -400, mode: 'Survival', hardcore: false, version: '1.8.9', data_version: 0, size: 22_000_000, size_exact: true, icon: '' },
  { folder: 'Tech Base', title: 'Tech Base', damaged: false, last_played: -2, mode: 'Survival', hardcore: false, version: '1.21.4', modded: true, size: 640_000_000, size_exact: true, icon: '' },
  { folder: 'Mega Map', title: 'Mega Map', damaged: false, last_played: -30, mode: 'Creative', hardcore: false, version: '1.21.4', size: 48_000_000_000, size_exact: false, icon: '' },
  { folder: 'Linked Save', title: 'Linked Save', damaged: false, last_played: -9, mode: 'Survival', hardcore: false, version: '1.21.4', problem: 'links', size: 3_000_000, size_exact: true, icon: '' },
];
// Horizon instances (Minecraft 26.3) keep the same save format; their stand-in worlds carry Horizon's data version.
const HORIZON_WORLDS = [
  { folder: 'Rust Valley', title: 'Rust Valley', damaged: false, last_played: -1, mode: 'Survival', hardcore: false, version: '26.3', data_version: 5023, size: 61_000_000, size_exact: true, icon: '' },
  { folder: 'Quiet Shore', title: 'Quiet Shore', damaged: false, last_played: -6, mode: 'Creative', hardcore: false, version: '26.3', data_version: 5023, size: 18_000_000, size_exact: true, icon: '' },
];
const state = {};   // instance id -> { backups, shots, servers }
const startWorlds = (horizon) => (horizon ? HORIZON_WORLDS : new URLSearchParams(location.search).get('worlds') === 'fixtures' ? [...WORLDS, ...FIXTURES] : WORLDS);
let isHorizon = () => false;
const of = (id) => (state[id] ??= {
  backups: [], servers: structuredClone(SERVERS), worlds: structuredClone(startWorlds(isHorizon(id))),
  shots: (new URLSearchParams(location.search).get('shots') === 'empty' ? [] : Array.from({ length: 30 }, (_, k) => k)).map((k) => ({ id: String(k).padStart(24, 'a'), thumb: false, thumb_url: '', hdr: k === 0, name: `2026-11-0${(k % 4) + 1}_20.${String(10 + k).padStart(2, '0')}.12.png`, taken: Date.now() / 1000 - k * 3600 * 7, size: 1_400_000 + k * 9000, width: 1920, height: 1080, url: tile(k) })),
});

export function mockPlay({ ok, fail, mockTask, find }) {
  const inst = (id) => find(id);
  isHorizon = (id) => inst(id)?.type === 'horizon';
  // Worlds: Horizon shares the saves folder. Servers: Horizon keeps its own list.
  const guard = (id, what) => {
    const i = inst(id);
    if (!i) return fail('not_found', 'That instance no longer exists');
    if (i.type === 'horizon' && what !== 'worlds') return fail('validation', `Horizon keeps its ${what} in its own folder, so VortexMC does not list them here.`);
    return null;
  };
  const running = (id) => ['preparing', 'running'].includes(inst(id).state);
  const stop = () => fail('validation', 'Stop the game first. It keeps writing its files while it runs, so a copy now could be broken.');
  let seq = 0;
  const addBackup = (id, kind, world, label, size) => of(id).backups.unshift({ id: `20261104-1${String(seq++).padStart(2, '0')}000-ab${seq}`.slice(0, 20), kind, label, world, created: Date.now() / 1000, size, files: kind === 'world' ? 1200 : 4300, mc_version: inst(id).mc_version });
  return {
    worlds: (id) => guard(id, 'worlds') ?? ok(of(id).worlds.map((w) => ({ ...w, last_played: w.last_played === null ? null : Date.now() / 1000 + w.last_played * day }))),
    backupWorld: (id, folder) => {
      const bad = guard(id, 'worlds'); if (bad) return bad;
      if (running(id)) return stop();
      const w = of(id).worlds.find((x) => x.folder === folder);
      return w ? mockTask(`Backing up ${w.folder}`, () => addBackup(id, 'world', w.folder, w.folder, Math.round(w.size * 0.6))) : fail('validation', 'That world is no longer there');
    },
    backupInstance: (id) => (running(id) ? stop() : mockTask(`Backing up ${inst(id).name}`, () => addBackup(id, 'instance', '', inst(id).name, 96_000_000))),
    backups: (id) => ok(structuredClone(of(id).backups)),
    restore: (id, bid) => {
      const b = of(id).backups.find((x) => x.id === bid);
      if (!b) return fail('not_found', 'That backup is no longer there');
      const name = b.kind === 'world' ? `${b.world} (restored)` : `${b.label} (restored)`;
      if (b.kind === 'world') of(id).worlds.push({ ...WORLDS[0], folder: name, title: name, last_played: -1 });
      return mockTask(`Restoring ${name}`, () => {}).then((t) => ok({ kind: b.kind, name, new_instance_id: b.kind === 'instance' ? id : null, task: t.data }));
    },
    deleteBackup: (id, bid) => { of(id).backups = of(id).backups.filter((x) => x.id !== bid); return ok(true); },
    shots: (id, limit = 0) => ok(structuredClone(limit ? of(id).shots.slice(0, limit) : of(id).shots)),
    latestShot: (id) => ok(structuredClone(of(id).shots[0] ?? null)),
    wallpaper: (id, shot) => { if (shot !== undefined) of(id).wallpaper = shot; return ok(structuredClone(of(id).shots.find((s) => s.id === of(id).wallpaper) ?? null)); },
    signature: (id) => ok(String(of(id).shots.length)),
    addShot: (id) => { const k = of(id).shots.length; of(id).shots.unshift({ ...of(id).shots[0], id: `live${k}`.padEnd(24, '0'), name: `2026-11-05_21.00.${String(k).padStart(2, '0')}.png`, taken: Date.now() / 1000 }); },
    deleteShot: (id, shot) => { const gone = of(id).shots.find((s) => s.id === shot); of(id).shots = of(id).shots.filter((s) => s.id !== shot); return gone; },
    servers: (id) => guard(id, 'server list') ?? ok(of(id).servers.map((s, index) => ({ ...s, index }))),
    mutate: (id, fn) => {
      if (running(id)) return fail('validation', 'Stop the game first. It rewrites the server list when it exits.');
      try { fn(of(id).servers); } catch (e) { return fail('validation', e.message); }
      return ok(of(id).servers.map((s, index) => ({ ...s, index })));
    },
    address(text) {
      const v = String(text ?? '').trim();
      if (!v) throw new Error('Type the server address, like play.example.com or 192.168.1.20:25566');
      if (/\s|\//.test(v)) throw new Error('That address has characters a server name cannot have');
      return v;
    },
    ping: (id, indices) => {
      const list = of(id).servers;
      const out = {};
      list.forEach((s, k) => { if (!indices || indices.includes(k)) out[String(k)] = RESULTS[k % RESULTS.length]; });
      return new Promise((resolve) => setTimeout(() => resolve(ok(out)), 700));
    },
  };
}

// The world list of one mock instance, shared with the P10 transfer and world trash mock.
export const worldsOf = (id) => of(id).worlds;
export const WORLD_TEMPLATE = WORLDS[0];
