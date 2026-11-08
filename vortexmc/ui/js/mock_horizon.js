// Mock Horizon mods and native build for UI work (?mock=1). `&native=mismatch|failed|prereq|empty|anyway` picks a state (`anyway` = built with a mod left out). Invented names.
import { mockHorizonMods } from './mock_horizon_mods.js';

const A = 'a1b2c3d4e5f60718293a4b5c6d7e8f9012345678', B = 'b7c8d9e0f1a2b3c4d5e6f7a8b9c0d1e2f3a4b5c6';
const sha = (n) => String(n).repeat(64).slice(0, 64);
const row = (kind, id, name, over = {}) => ({ author: 'Someone', description: 'An invented mod for trying the screens.', capabilities: [], permissions: [], side: 'client', api: '', game: '26.3', icon: '', listed: true, update: null, compat: { state: 'ok', text: 'Fits this game' },  file: `${kind === 'native' ? 'horizon-native-mods' : 'horizon-mods'}/${id}.${kind === 'native' ? 'hnmod' : 'hmod'}`, kind, id, name, version: '1.2.0', sha256: sha(id.length), size: 4096,
  enabled: true, toggle: true, source: 'registry', horizon: kind === 'native' ? A : '', mixins: '', hooks: null, error: null, signature: 'registry', revoked: null, ...over });
const estimate = { minutes_low: 20, minutes_high: 30, bytes: 6 * 1024 ** 3, free_bytes: 92 * 1024 ** 3 };
const HITS = [
  { id: 'lumen_hud', kind: 'native-mod', source: 'horizon', title: 'Lumen HUD', summary: 'A clean status overlay.', author: 'Horizon', version: '2.0.0', license: 'MIT', downloads: 8123, signed: true, official: true, permission: 'Compiled into the game. It runs with your account\'s full access to this computer.', page: 'https://github.com/horizon-rust/horizon-mods', commit: 'a1b2c3d' },
  { id: 'glow_blocks', kind: 'mod', source: 'horizon', title: 'Glow Blocks', summary: 'Twelve lamps in new colors.', author: 'Someone', version: '0.3.1', license: 'CC0-1.0', downloads: 412, signed: false, official: false, permission: 'May add blocks, items, mob effects and entity types to your worlds.', page: 'https://github.com/horizon-rust/horizon-mods', commit: '' },
  { id: 'dusk', kind: 'shader', source: 'horizon', title: 'Dusk', summary: 'Long shadows and warm light.', author: 'Someone', version: '1.0.0', license: 'MIT', downloads: 96, signed: true, official: false, permission: 'Changes how the game draws. Shader packs run on your graphics card.', page: 'https://github.com/horizon-rust/horizon-mods', commit: '' },
];

export function mockHorizon({ ok, fail, mockTask, instances = [] }) {
  const find = (id) => instances.find((i) => i.id === id);
  const mode = new URLSearchParams(location.search).get('native') ?? '';
  const mods = mode === 'empty' ? [] : [
    row('native', 'lumen_hud', 'lumen_hud', { signature: 'minisign' }),
    row('native', 'pocket_map', 'pocket_map', { source: 'local', signature: 'unsigned', ...(mode === 'mismatch' ? { horizon: B } : {}) }),
    row('native', 'fast_climb', 'fast_climb', { enabled: false, hooks: 2 }),
    row('content', 'glow_blocks', 'Glow Blocks', { update: { version: '0.4.0', published: '2026-11-04', changelog: '**New lamps** and a fix.\n\n- Two more colors', blocked: null }, capabilities: ['registries'], permissions: ['May add blocks, items, mob effects and entity types to your worlds.'] }),
    row('shader', 'dusk', 'Dusk', { kind: 'shader', file: 'shaderpacks/dusk.hshader', toggle: false, enabled: false }),
  ];
  let state = mode === 'failed' ? 'failed' : mode === 'anyway' ? 'up_to_date' : 'not_built';
  let profile = 'performance', built = { profile: 'performance', seconds: 57, first: true, strategy: mode === 'anyway' ? 'newest' : '' };
  let log = ['$ Compiling the game'];
  const on = () => mods.filter((m) => m.kind === 'native' && m.enabled);
  const status = () => {
    if (!on().length) return { state: 'plain' };
    const pins = [...new Set(on().filter((m) => m.hooks === null).map((m) => m.horizon))];
    if (state === 'up_to_date' && built.profile !== profile) return { state: 'needs_rebuild', why: 'profile', built_profile: built.profile };
    if (state !== 'up_to_date' && pins.length > 1) return { state: 'mismatch', groups: pins.map((p) => ({ commit: p.slice(0, 7), mods: on().filter((m) => m.horizon === p).map((m) => m.id) })) };
    if (state === 'failed') return { state, error: 'Compiling the game failed. error[E0308]: mismatched types | --> game/hud.rs:14:9' };
    if (state === 'up_to_date') {
      const other = built.strategy === 'newest' || mode === 'anyway';
      return { state, version: `native-${(other ? B : pins[0] ?? A).slice(0, 7)}-0a1b2c3d4e5f`, base: 'Nightly 2026-11-03', commit: (other ? B : pins[0] ?? A).slice(0, 7), ...built,
        foreign: other ? [{ id: 'lumen_hud', commit: A.slice(0, 7) }] : [], left_out: other ? [{ id: 'pocket_map', reason: 'stopped' }] : [] };
    }
    return { state };
  };
  const prerequisites = mode === 'prereq' ? { missing: ['pkg-config', 'ALSA\'s development files'], command: 'sudo apt install build-essential pkg-config libasound2-dev libudev-dev', message: 'Native mods need pkg-config, ALSA\'s development files to build the game. Run this in a terminal, then try again.' } : null;
  const review = (id, options = {}) => {
    const s = status();
    if (s.state === 'mismatch' && !options?.strategy) return fail('commit_mismatch', 'These mods were made for different Horizon commits.');
    const foreign = options?.strategy ? on().filter((m) => m.hooks === null && m.horizon !== B).map((m) => ({ id: m.id, commit: m.horizon.slice(0, 7) })) : [];
    const list = on().map(({ id, version, sha256, signature, source }) => ({ id, version, sha256, signature, source: signature === 'unsigned' ? 'local' : source }));
    return ok({ review_id: 'review', fingerprint: 'print', mods: list, sentence: 'This compiles and runs code from these mods on your computer.', commit: (options?.strategy === 'newest' ? B : options?.strategy === 'pin' ? options.commit : A).slice(0, 7), case: 'first', estimate, base: 'Nightly 2026-11-03',
      profile: options?.profile || profile, strategy: options?.strategy || '', isolate: options?.isolate === true, foreign,
      try_warning: foreign.length ? 'These mods were made for other Horizon versions and will be built on a different one. Nobody has tested this combination: it may not build, or the game may crash. Mods that stop the build are left out when that option is on.' : '',
      warning: list.some((m) => m.signature === 'unsigned') ? 'Some of these mods are unsigned and did not come from Horizon\'s registry. Nobody has reviewed them. Only continue if you trust their author and have read the source.' : '',
      note: 'A listing is not an endorsement: the registry reviews a project once, and later releases are only machine-checked.' });
  };
  const add = (name) => { const id = name.replace(/\.\w+$/, '').replace(/\W/g, '_').toLowerCase(); mods.push(row('native', id, id, { source: 'local', signature: 'unsigned' })); return ok({ id, kind: 'native', version: '1.0.0' }); };
  const extra = mockHorizonMods({ ok, fail, mockTask, mods, hits: HITS, row, setState: (v) => { state = v; } });
  return {
    ...extra.methods,
    horizon_instance_builds: (id) => { const native = find(id)?.horizon_channel === 'native'; return ok({ channel: native ? 'native' : 'nightly', value: find(id)?.horizon_build ?? '', newest: native ? 'Built on Nightly 2026-11-03' : 'Nightly 2026-11-04 · 6475f62',
      options: native ? [{ value: 'native-a1b2c3d-0a1b2c3d4e5f', label: 'Built on Nightly 2026-11-03', version: 'native-a1b2c3d-0a1b2c3d4e5f', commit: 'a1b2c3d', prepared: true }]
        : [{ value: 'nightly-2026-11-04-6475f62', label: 'Nightly 2026-11-04 · 6475f62', version: '0.2.41', commit: '6475f62', prepared: true }, { value: 'nightly-2026-11-02-1a2b3c4', label: 'Nightly 2026-11-02 · 1a2b3c4', version: '0.2.40', commit: '1a2b3c4', prepared: false }] }); },
    horizon_channel_status: (id) => ok({ channel: find(id)?.horizon_channel ?? 'nightly', auto_update: Boolean(find(id)?.horizon_auto_update), update_available: mode !== 'current', latest: { id: 'nightly-2026-11-05-9f8e7d6', title: 'Nightly 2026-11-05 · 9f8e7d6' }, current: { id: 'nightly-2026-11-04-6475f62', title: 'Nightly 2026-11-04 · 6475f62' }, error: '' }),
    horizon_update_instance: () => mockTask('Updating Horizon', () => {}),
    horizon_native_base_status: () => ok({ base: { id: 'a', title: 'Nightly 2026-11-03' }, latest: { id: 'b', title: 'Nightly 2026-11-05' }, newer: true }),
    horizon_native_move_base: () => mockTask('Updating Horizon', () => {}),
    horizon_convert_instance: (id) => mockTask('Converting the instance', () => { const i = find(id); instances.push({ ...i, id: `${id}-c`, name: `${i.name} (${i.horizon_channel === 'native' ? 'Nightly' : 'Native'})`, horizon_channel: i.horizon_channel === 'native' ? 'nightly' : 'native' }); }),
    horizon_native_view: () => ok({ mods: structuredClone(mods), status: status(), prerequisites, channel: 'native', rust_ready: false, profile, base_title: 'Nightly 2026-11-03', java_mods: mode === 'failed' ? ['sodium-0.6.jar'] : [], building: false, estimate, history: extra.history() }),
    horizon_native_add_file: () => ok(null),
    horizon_native_add_folder: () => ok(null),
    horizon_native_add_dropped: (id, name) => add(name),
    horizon_native_toggle: (id, file, value) => { mods.find((m) => m.file === file).enabled = value; if (state === 'up_to_date') state = 'not_built'; return ok(true); },
    horizon_native_remove: (id, file) => { mods.splice(mods.findIndex((m) => m.file === file), 1); return ok({ id: 'trash-1' }); },
    horizon_native_set_profile: (id, value) => { if (!['performance', 'dev', 'release'].includes(value)) return fail('validation', 'Unknown build profile.'); profile = value; return ok({ profile, ready: state === 'up_to_date' && built.profile === value }); },
    horizon_native_review: review,
    horizon_native_confirm: (r, s, accepted) => (accepted === true ? ok('token') : fail('trust_required', 'Review the mods again before building.')),
    horizon_native_build: (id, token, options = {}) => (token === 'token' ? mockTask('Preparing the modded game', () => {
      profile = options?.profile || profile;
      built = { profile, seconds: profile === 'dev' ? 57 : 412, first: state === 'not_built', strategy: options?.strategy || '' };
      state = 'up_to_date'; log = [...log, '   Compiling tokio v1.0.0', '    Finished `fast` profile'];
    }) : fail('trust_required', 'Review the mods again before building.')),
    horizon_native_log: () => ok({ lines: log, live: false }),
  };
}
