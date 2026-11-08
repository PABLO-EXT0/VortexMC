// Mock import from other launchers for UI work (?mock=1). Invented data.
// &import=empty: nothing found. &import=error: the lookup fails. &import=blocked: the version cannot be installed.
// &import=fail: the copy fails. &import=full: not enough disk.
const q = new URLSearchParams(location.search).get('import') ?? '';
const GB = 1024 ** 3;
const SOURCES = [
  { id: 'a000000000000001', kind: 'official', launcher: 'Minecraft Launcher', name: 'Forge survival', path: '/home/player/.minecraft', mc_version: '1.20.1', loader: 'forge', loader_label: 'Forge', loader_version: '47.3.0', unsupported: [], problem: '' },
  { id: 'a000000000000002', kind: 'official', launcher: 'Minecraft Launcher', name: 'Latest release', path: '/home/player/.minecraft', mc_version: 'latest release', loader: '', loader_label: '', loader_version: '', unsupported: [], problem: '' },
  { id: 'a000000000000003', kind: 'prism', launcher: 'Prism Launcher', name: 'Create pack with a rather long name to test wrapping', path: '/home/player/.local/share/PrismLauncher/instances/create/minecraft', mc_version: '1.21.1', loader: 'neoforge', loader_label: 'NeoForge', loader_version: '21.1.72', unsupported: [], problem: '' },
  { id: 'a000000000000004', kind: 'prism', launcher: 'Prism Launcher', name: 'Old LiteLoader', path: '/home/player/.local/share/PrismLauncher/instances/lite/minecraft', mc_version: '1.12.2', loader: '', loader_label: '', loader_version: '', unsupported: ['LiteLoader'], problem: '' },
  { id: 'a000000000000005', kind: 'prism', launcher: 'Prism Launcher', name: 'Never started', path: '', mc_version: '1.21.4', loader: '', loader_label: '', loader_version: '', unsupported: [], problem: 'It was never started, so it has no game files.' },
  { id: 'a000000000000011', kind: 'sklauncher', launcher: 'SKLauncher', name: 'Fabric_1.21.4', path: '/home/player/.sklauncher/instances/Fabric_1.21.4', mc_version: '1.21.4', loader: 'fabric', loader_label: 'Fabric', loader_version: '0.16.9', unsupported: [], problem: '' },
  { id: 'a000000000000012', kind: 'tlauncher', launcher: 'TLauncher', name: 'Forge 1.20.1', path: '/home/player/.minecraft/versions/Forge 1.20.1', mc_version: '1.20.1', loader: 'forge', loader_label: 'Forge', loader_version: '47.3.0', unsupported: [], problem: '' },
  { id: 'a000000000000013', kind: 'crit', launcher: 'Crit Launcher', name: 'Client Test', path: '/home/player/.local/share/crit-launcher/instances/Client Test/game', mc_version: '1.21.11', loader: 'fabric', loader_label: 'Fabric', loader_version: '0.18.1', unsupported: [], problem: '' },
  { id: 'a000000000000014', kind: 'lunar', launcher: 'Lunar Client', name: 'Lunar Client 1.21', path: '/home/player/.lunarclient/profiles/lunar/1.21', mc_version: '1.21', loader: 'fabric', loader_label: 'Fabric', loader_version: '', unsupported: [], problem: '' },
  { id: 'a000000000000015', kind: 'fastclient', launcher: 'FastClient', name: 'FastClient', path: '/home/player/.fastclient', mc_version: '26.3', loader: 'fabric', loader_label: 'Fabric', loader_version: '0.20.1', unsupported: [], problem: '' },
];
const review = (s) => ({ handle: s.id, kind: 'instance', format: 'launcher', launcher_kind: s.kind, launcher: s.launcher, name: s.name, version: '', summary: '', author: '',
  mc_version: q === 'blocked' ? '0.0.1' : s.mc_version.replace('latest release', '1.21.10'), needs_version: false, loader: s.loader, loader_label: s.loader_label || 'Vanilla', loader_version: s.loader_version,
  source: 'launcher', source_name: s.launcher, source_path: s.path, files: 0, download_bytes: 0, hosts: [], optional: [], skipped: [], server_only: 0,
  overrides: { files: 1840, bytes: 3.4 * GB, jars: 42 }, total_files: 1840, total_bytes: 3.4 * GB, programs: ['config/tools/setup.bat'], program_count: 1,
  args: [{ arg: '-javaagent:agent.jar', level: 'red', reason: 'loads an agent that can rewrite any code in the game' }], jvm_args: '-Xss4M -javaagent:agent.jar', launch_commands: [{ name: 'PreLaunchCommand', value: 'run.sh' }],
  problems: [{ level: 'warning', code: 'note', message: '2 linked items are left out: links are never followed.' }, { level: 'info', code: 'note', message: 'Libraries, assets and game versions are not copied: they download the first time you press Play. Accounts are never read.' }],
  categories: [{ id: 'mods', files: 42, bytes: 0.4 * GB, on: true }, { id: 'config', files: 310, bytes: 0.01 * GB, on: true }, { id: 'saves', files: 1400, bytes: 2.8 * GB, on: true }, { id: 'resourcepacks', files: 3, bytes: 0.1 * GB, on: true }, { id: 'options', files: 2, bytes: 8000, on: true }, { id: 'servers', files: 1, bytes: 900, on: true }, { id: 'screenshots', files: 82, bytes: 0.09 * GB, on: false }],
  left_out: ['journeymap', 'XaeroWorldMap', 'tools'], links: ['saves/shared-world', 'mods/linked.jar'], link_count: 2,
  java: { path: '/usr/lib/jvm/java-21/bin/java', ok: true, reason: '' }, memory_mb: 6144, memory_stated: true, width: 1280, height: 720,
  disk: { free: q === 'full' ? 2 * GB : 80 * GB, margin: 256 * 1024 ** 2, ok: q !== 'full' }, identify: { host: 'api.modrinth.com', mods: 42 },
  blocked: q === 'blocked' ? 'Minecraft 0.0.1 is not in Mojang\'s version list VortexMC cannot install this version.' : '' });

export function mockImport({ ok, fail, mockTask, create }) {
  const live = {};
  return {
    list_import_sources: () => {
      if (q === 'error') return fail('filesystem', 'The folder list could not be read.');
      return ok({ sources: q === 'empty' ? [] : structuredClone(SOURCES) });
    },
    pick_import_folder: () => ok({ sources: [{ id: 'a000000000000006', kind: 'folder', launcher: 'Folder', name: 'my-old-game', path: '/home/player/my-old-game', mc_version: '', loader: '', loader_label: '', loader_version: '', unsupported: [], problem: '' }] }),
    review_source_import: (id) => {
      const s = SOURCES.find((x) => x.id === id) ?? { id, kind: 'folder', launcher: 'Folder', name: 'my-old-game', path: '/home/player/my-old-game', mc_version: '', loader: '', loader_label: '', loader_version: '' };
      live[id] = review(s);
      if (!s.loader && s.id.endsWith('6')) Object.assign(live[id], { mc_version: '1.20.1', loader: 'fabric', loader_label: 'Fabric', loader_version: '0.16.9', loader_from: 'mods', mc_from: 'mods', detected: { mods_read: 42, counts: { fabric: 40, forge: 2 } } });
      else if (!s.mc_version) Object.assign(live[id], { needs_version: true, mc_version: '', java: { path: '', ok: false, reason: '' }, jvm_args: '', args: [], launch_commands: [] });
      return ok(structuredClone(live[id]));
    },
    install_source_import: async (id, options) => {
      const r = live[id];
      if (!r) return fail('validation', 'Review this import first.');
      if (!options.confirmed) return fail('confirm_required', 'Confirm the import first.');
      const loader = 'loader' in options ? options.loader : r.loader;
      const inst = (await create({ name: options.name || r.name, mc_version: options.mc_version || r.mc_version, loader, loader_version: ('loader' in options ? options.loader_version : r.loader_version) || (loader ? '0.16.9' : '') })).data;
      const task = await mockTask(`Importing ${inst.name}`, () => ({ instance_id: inst.id, files: 1758, bytes: 3.3 * GB, missing: 0, identified: options.identify ? 31 : 0, checked: options.identify ? 42 : 0, lookup_failed: false, moved: options.move ? 1758 : 0, kept: 0, prepared: options.prepare === true, prepare_error: '' }));
      return ok({ instance: { ...inst, state: 'idle' }, task: task.data });
    },
    discard_source_import: (id) => { delete live[id]; return ok(true); },
  };
}
