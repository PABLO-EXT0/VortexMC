// Mock Security & privacy, safe mode, file verification and instance import for UI work (?mock=1). Invented data.
const REDACT = (text) => text.replace(/[A-Za-z0-9_-]{32,}/g, '<redacted>');
let audit = [
  { t: Date.now() / 1000 - 3600, action: 'install', instance: 'Mock Survival', title: 'Lumen Tweaks', source: 'modrinth' },
  { t: Date.now() / 1000 - 1800, action: 'launch', instance: 'Mock Survival', safe: false },
  { t: Date.now() / 1000 - 600, action: 'jvm_args_change', instance: 'Mock Survival', value: '-XX:+UseZGC' },
];
const verified = {};
const previews = {};
let caches = 3_400_000;
let n = 0;

export function mockSecurity({ ok, fail, mockTask, find, setGame, consoleLine, api }) {
  const status = () => ({
    items: [
      { id: 'hashes', label: 'Downloads are hash-checked', state: 'ok', detail: 'Every file is downloaded into a staging folder, compared with the hash the site published, and only then moved into place.' },
      { id: 'hosts', label: 'Trusted download sites only', state: 'ok', detail: 'Downloads must use HTTPS and come from a short list of sites. Other addresses are refused.' },
      { id: 'paths', label: 'Archives and paths are checked', state: 'ok', detail: 'Modpacks, backups and imports are refused if they try to leave their folder or unpack to too much data.' },
      { id: 'csp', label: 'The app page runs only its own code', state: 'ok', detail: 'A strict content security policy blocks inline and remote scripts, frames and forms.' },
      { id: 'redaction', label: 'Logs hide secrets', state: 'ok', detail: 'Tokens, keys, e-mail addresses and your user name inside file paths are masked.' },
      { id: 'keys', label: 'Sign-in tokens', state: 'off', detail: 'Microsoft sign-in is switched off, so no sign-in tokens are stored. Offline profiles hold no secrets.' },
      { id: 'updates', label: 'Verified updates', state: 'off', detail: 'Update checks are not set up in this build.' },
    ],
    worst: location.search.includes('secwarn') ? 'warn' : 'ok',
    privacy: ['VortexMC sends no telemetry and no analytics.', 'It contacts only the sites it needs: Mojang, Modrinth, CurseForge, Adoptium, the loaders\' own sites and GitHub for updates.',
      'Discord presence is off unless you turn it on.', 'Diagnostics are written to a file on this computer. Nothing is uploaded.'],
    stats: { cache_bytes: caches, audit_entries: audit.length, tokens: 0, microsoft_login: false },
  });
  const review = (handle) => ({ handle, kind: 'instance', format: 'instance', name: 'Imported Survival', version: '', summary: '', author: '', mc_version: '', loader: 'fabric', loader_label: 'Fabric', loader_version: '0.16.9',
    source: 'file', source_name: 'imported-survival.zip', files: 0, download_bytes: 0, hosts: [], optional: [], skipped: [], server_only: 0, overrides: { files: 214, bytes: 48_000_000, jars: 6 },
    programs: ['tools/setup.bat', 'mods/loose-helper.jar'], program_count: 2, problems: [], total_files: 214, total_bytes: 48_000_000,
    jvm_args: '-Xss4M -javaagent:agent.jar', args: [{ arg: '-javaagent:agent.jar', level: 'red', reason: 'Loads a program into the game before it starts.' }], launch_commands: [{ name: 'pre-launch', value: 'sync.sh' }],
    needs_version: location.search.includes('needsversion') });
  return {
    get_security_status: () => ok(status()),
    clear_caches: () => { const freed = caches; caches = 0; audit.unshift({ t: Date.now() / 1000, action: 'clear_caches', freed }); return ok({ freed, temp_files: 2 }); },
    clear_stored_tokens: () => { audit.unshift({ t: Date.now() / 1000, action: 'clear_tokens', count: 0 }); return ok({ cleared: 0 }); },
    preview_diagnostics: () => {
      const handle = `d${String(++n).padStart(15, '0')}`;
      previews[handle] = true;
      return ok({ handle, redactions: 7, notes: [], files: [{ name: 'system.txt', size: 640, redactions: 0 }, { name: 'launcher.log', size: 18_400, redactions: 5 }, { name: 'audit.log', size: 1_200, redactions: 2 }],
        system: REDACT('VortexMC 0.17.0\nPlatform: Windows 11\nPython: 3.12\nUser folder: C:\\Users\\<user>\nMicrosoft sign-in: off') });
    },
    save_diagnostics: (handle) => (previews[handle] ? (audit.unshift({ t: Date.now() / 1000, action: 'export_diagnostics' }), ok({ name: 'vortexmc-diagnostics-20261105-101500.zip', size: 20_000, folder: 'exports' })) : fail('not_found', 'That preview has expired. Preview the diagnostics again.')),
    list_audit_log: (limit = 200) => ok(structuredClone(audit.slice(0, limit))),
    clear_audit_log: () => { const c = audit.length; audit = [{ t: Date.now() / 1000, action: 'clear_audit', entries: c }]; return ok(c); },
    launch_safe_mode: (id) => {
      const i = find(id);
      if (!i) return fail('not_found', 'Instance not found');
      if (i.type === 'horizon') return fail('validation', 'Safe mode is for Java instances.');
      audit.unshift({ t: Date.now() / 1000, action: 'launch', instance: i.name, safe: true });
      setGame(id, 'launching');
      consoleLine(id, 'INFO', 'Safe mode: every mod is off for this run and comes back when the game closes.');
      setTimeout(() => setGame(id, 'running'), 600);
      return ok({ id: `t${++n}` });
    },
    verify_instance_files: (id) => mockTask(`Verifying ${find(id)?.name ?? 'instance'}`, () => {
      const broken = /broken/i.test(find(id)?.name ?? '');
      verified[id] = { at: Date.now() / 1000, files: { installed: true, checked: 1840, damaged: broken ? [{ name: 'libraries/example/lib-1.0.jar', kind: 'library', reason: 'The hash does not match.' }] : [], damaged_count: broken ? 1 : 0 },
        mods: { checked: 6, modified: [{ path: 'mods/skyline-1.2.0.jar', title: 'Skyline Maps', reason: "The file's hash differs from the one checked when it was installed." }], modified_count: 1, unverified: 1 }, ok: false };
    }),
    get_verify_report: (id) => ok(verified[id] ? structuredClone(verified[id]) : null),
    pick_instance_zip: () => ok({ handle: `z${String(++n).padStart(15, '0')}`, name: 'imported-survival.zip', size: 48_000_000 }),
    review_instance_import: (handle) => ok(review(handle)),
    install_instance_import: async (handle, options) => {
      if (options.use_args === undefined) return fail('validation', 'Bad options');
      const inst = (await api.create_instance({ name: options.name || 'Imported Survival', mc_version: options.mc_version || '1.21.1', loader: 'fabric', loader_version: '0.16.9' })).data;
      audit.unshift({ t: Date.now() / 1000, action: 'import', instance: inst.name });
      const t = await mockTask(`Importing ${inst.name}`, () => {});
      return ok({ instance: { ...inst, state: 'idle' }, task: t.data });
    },
  };
}

// What the backend would ask about before saving this patch: a custom Java path, replaced JVM arguments.
export function mockRisks(i, patch) {
  const risks = [];
  if (patch.java_path && patch.java_path !== i.java_path) risks.push({ field: 'java_path', level: 'amber', title: 'Use a custom Java program', detail: 'Every start of this instance will run that file with your user rights.', value: patch.java_path });
  if (patch.jvm_args && patch.jvm_args !== i.jvm_args) {
    const agent = /javaagent/.test(patch.jvm_args);
    risks.push({ field: 'jvm_args', level: agent ? 'red' : 'amber', title: 'Replace the JVM arguments', detail: 'These replace the tuning flags the game version asks for.', value: patch.jvm_args,
      args: agent ? [{ arg: '-javaagent', level: 'red', reason: 'Loads a program into the game before it starts.' }] : [] });
  }
  return risks;
}
