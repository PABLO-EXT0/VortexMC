// Mock launcher-level features for UI work (?mock=1): Discord status, tray, updates. Names are invented stand-ins.
// Mock only: &update=available|current|error|unconfigured  &discord=unconfigured|unavailable|connected  &tray=1
const q = new URLSearchParams(location.search);
const NOTES = 'Faster instance list on big libraries.\nFixes a crash when a world name had an emoji.\nThe mod manager remembers its filters.';

export function mockApp({ ok, mockTask, config }) {
  const discord = q.get('discord') ?? 'idle';
  const update = q.get('update') ?? 'available';
  const view = () => {
    const rpc = config.launcher.discord_rpc;
    const configured = discord !== 'unconfigured';
    return {
      discord: { configured, enabled: rpc, state: !configured ? 'not_configured' : !rpc ? 'off' : discord === 'idle' ? 'idle' : discord, message: '' },
      tray: { supported: q.get('tray') === '1', active: q.get('tray') === '1' && config.launcher.tray },
      update: updateStatus(),
    };
  };
  let checked = update === 'unconfigured' ? null : Date.now() / 1000 - 3600;
  const updateStatus = () => {
    const base = { state: update, current: '0.1.0', latest: null, released: '', notes: '', asset: null, can_install: false, checked_at: checked, message: '' };
    if (update === 'available') return { ...base, latest: '0.2.0', released: '2026-11-20', notes: NOTES, can_install: true, asset: { name: 'VortexMC-0.2.0-setup.exe', size: 61_400_000, kind: 'installer' } };
    if (update === 'current') return { ...base, latest: '0.1.0' };
    if (update === 'error') return { ...base, message: 'Could not reach the update server: could not connect (check your internet connection)' };
    return { ...base, message: 'Updates are not set up in this copy of VortexMC.' };
  };
  return {
    get_integrations: () => ok(view()),
    check_for_updates: () => {
      if (update !== 'unconfigured') checked = Date.now() / 1000;
      const s = updateStatus();
      if (s.state === 'available') window.__vx_emit('update', s);
      return new Promise((r) => setTimeout(() => r({ ok: true, data: s }), 600));
    },
    install_update: () => mockTask('Updating VortexMC', () => window.__vx_emit('update_result', { result: 'installer_started', version: '0.2.0' })),
    quit_app: () => ok(true),
  };
}
