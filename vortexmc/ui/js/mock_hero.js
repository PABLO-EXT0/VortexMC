// Mock launch steps, "Your servers" and start-up timings for UI work (?mock=1).
// Mock only: &fail=1 makes the next launch fail (a readable reason + Repair)  &servers=seed starts with two servers  &slow=1 slows the steps.
const q = new URLSearchParams(location.search);
const STEPS = [['files', 'Checking game files', 0.2], ['java', 'Preparing Java 21', 0.45], ['command', 'Building the command line', 0.8], ['start', 'Starting', 1]];

export function mockHero({ ok, fail, findInstance, setGame, consoleLine }) {
  let servers = q.get('servers') === 'seed' ? [{ id: 's1', name: 'Mock Survival', address: 'play.example.test' }, { id: 's2', name: 'Creative plots', address: '192.0.2.20:25566' }] : [];
  const view = () => structuredClone(servers);
  const pings = () => Object.fromEntries(servers.map((s, i) => [s.id, i % 2
    ? { ok: false, error: 'No answer from this server', latency_ms: null, motd: '', version: '', online: null, max: null, favicon: '' }
    : { ok: true, error: '', latency_ms: 38, motd: 'A mock server. Welcome!', version: '1.21.11', online: 12, max: 100, favicon: '' }]));
  const step = Number(q.get('slow') ? 900 : 260);

  function launchSteps(id) {
    const name = findInstance(id)?.name ?? 'Instance';
    const t = { id: `launch-${id}-${Date.now()}`, name: `Launching ${name}`, state: 'running', progress: 0, message: '', step: '', error: null, cancellable: true, started: Date.now() / 1000, finished: null };
    const emit = () => window.__vx_emit('task', { ...t });
    setGame(id, 'preparing');
    emit();
    STEPS.forEach(([s, text, p], i) => setTimeout(() => {
      Object.assign(t, { step: s, message: text, progress: p }); emit();
      if (i === STEPS.length - 1) setTimeout(() => {
        if (q.get('fail') === '1') {
          Object.assign(t, { state: 'error', error: 'File error: a game file could not be read (mock)', finished: Date.now() / 1000 }); emit();
          setGame(id, 'crashed', 1);
          return;
        }
        Object.assign(t, { state: 'done', progress: 1, finished: Date.now() / 1000 }); emit();
        setGame(id, 'running');
        consoleLine(id, 'INFO', '[Render thread/INFO] Setting user: mock');
      }, step);
    }, step * (i + 1)));
  }
  return {
    launchSteps,
    list_home_servers: () => ok(view()),
    add_home_server: (name, address) => {
      if (!String(name).trim()) return fail('validation', 'Give the server a name of up to 64 characters');
      if (!String(address).trim()) return fail('validation', 'Type the server address, like play.example.com or 192.168.1.20:25566');
      if (servers.length >= 12) return fail('validation', 'Home keeps up to 12 servers. Remove one first.');
      servers = [...servers, { id: `s${Date.now()}`, name: String(name).trim(), address: String(address).trim() }];
      return ok(view());
    },
    remove_home_server: (id) => { servers = servers.filter((s) => s.id !== id); return ok(view()); },
    ping_home_servers: () => ok(pings()),
    report_startup: (marks) => { window.__vxReported = marks; return ok(marks); },
  };
}

// &seed=1: one profile and three instances (Fabric, vanilla, Horizon) so Home shows the hero straight away.
export function seedData() {
  if (q.get('seed') !== '1' && q.get('seed') !== 'many') return { instances: [], account: null };
  const base = { horizon_build: '', created: 1.7e9, last_played: null, playtime_s: 7200, memory_mb: 4096, width: 0, height: 0, java_path: '', jvm_args: '', loader_version: '', state: 'idle' };
  // &seed=many: a player's real shelf, for the Instances page. &seed=1 stays three instances: tests count on it.
  const more = q.get('seed') !== 'many' ? [] : [
    { ...base, id: 'seed-4', name: 'Create: Above and Beyond', type: 'vanilla', mc_version: '1.20.1', loader: 'forge', loader_version: '47.3.0', playtime_s: 412000, sessions: 96, last_played: 1.792e9 },
    { ...base, id: 'seed-5', name: 'Hardcore with Lena', type: 'vanilla', mc_version: '1.21.4', loader: '', playtime_s: 58200, sessions: 21, last_played: 1.791e9 },
    { ...base, id: 'seed-6', name: 'Quilted Skies', type: 'vanilla', mc_version: '1.21.1', loader: 'quilt', loader_version: '0.26.4', playtime_s: 9600, sessions: 7, last_played: 1.78e9 },
    { ...base, id: 'seed-7', name: 'NeoForge Tech', type: 'vanilla', mc_version: '1.21.1', loader: 'neoforge', loader_version: '21.1.77', playtime_s: 131000, sessions: 40, last_played: 1.7905e9 },
    { ...base, id: 'seed-8', name: 'Beta Nostalgia', type: 'vanilla', mc_version: 'b1.7.3', loader: '', playtime_s: 1800, sessions: 2, last_played: 1.75e9 },
    { ...base, id: 'seed-9', name: 'Horizon Nightly', type: 'horizon', mc_version: '26.3', loader: '', horizon_channel: 'nightly', playtime_s: 3000, sessions: 4, last_played: 1.77e9 },
    { ...base, id: 'seed-10', name: 'Horizon Native', type: 'horizon', mc_version: '26.3', loader: '', horizon_channel: 'native', playtime_s: 0, sessions: 0 },
  ];
  return {
    account: { id: 'seed-a', type: 'offline', name: 'Steve_Mock', uuid: '0'.repeat(32) },
    instances: [
      { ...base, id: 'seed-1', name: 'Fabric Daily', type: 'vanilla', mc_version: '1.21.11', loader: 'fabric', loader_version: '0.16.9', last_played: 1.79e9 },
      { ...base, id: 'seed-2', name: 'Plain Survival', type: 'vanilla', mc_version: '26.3', loader: '' },
      { ...base, id: 'seed-3', name: 'Old School', type: 'vanilla', mc_version: '1.12.2', loader: 'forge', loader_version: '52.0.2' },
      ...more,
    ],
  };
}

// Custom skins of offline profiles, kept in memory (the real app keeps them in skins_local/). Same checks as the backend.
export function mockLocalSkins({ ok, fail, account, publish }) {
  const saved = new Map();   // id -> base64 png
  const profile = (a) => ok({ name: a.name, skin: saved.get(a.id) ?? null, variant: saved.has(a.id) ? (a.variant ?? 'classic') : 'classic', capes: [], cape_id: a.cape ?? null, stale: false, local: true });
  const pngSize = (b64) => { try { const s = atob(b64.slice(0, 44)); return s.startsWith('\x89PNG') && s.slice(12, 16) === 'IHDR' ? [16, 20].map((o) => [...s.slice(o, o + 4)].reduce((n, c) => n * 256 + c.charCodeAt(0), 0)) : null; } catch { return null; } };
  return {
    head: (id) => ok(saved.has(id) ? { data: saved.get(id), variant: account(id).variant ?? 'classic' } : null),
    profile: (id) => profile(account(id)),
    upload(id, data, variant) {
      const size = pngSize(String(data));
      if (!size) return fail('validation', 'A skin must be a PNG image');
      if (size[0] !== 64 || (size[1] !== 64 && size[1] !== 32)) return fail('validation', `A skin must be 64x64 or 64x32 pixels; this one is ${size[0]}x${size[1]}`);
      const a = account(id);
      saved.set(id, data); a.variant = variant; a.skin_url = `local:${Date.now()}`;
      publish();
      return profile(a);
    },
    setVariant(id, variant) {
      if (!saved.has(id)) return fail('validation', 'Choose a skin first');
      account(id).variant = variant; publish(); return profile(account(id));
    },
    setCape(id, capeId) { account(id).cape = capeId; return profile(account(id)); },
    reset(id) { const a = account(id); saved.delete(id); a.skin_url = null; a.variant = 'classic'; publish(); return profile(a); },
  };
}
