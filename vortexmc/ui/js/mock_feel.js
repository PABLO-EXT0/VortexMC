// Mock downloads, trash, prefetch and session for UI work (?mock=1). Names are invented stand-ins.
// Mock only: &downloads=stopped shows the "Resume N downloads" banner, &trash=empty starts with an empty trash.
const q = new URLSearchParams(location.search);
const DAY = 86400;

export function mockFeel({ ok, fail, mockTask, find }) {
  const now = () => Date.now() / 1000;
  let groups = q.get('downloads') === 'stopped' ? [
    { group: 'g1', owner: 'Installing 26.3', files: 412, bytes_done: 61_000_000, bytes_total: 180_000_000, state: 'interrupted', resumable: true, errors: [] },
    { group: 'g2', owner: 'Installing Fabric 0.16.9', files: 14, bytes_done: 2_000_000, bytes_total: 4_100_000, state: 'error', resumable: true, errors: [{ name: 'fabric-loader.jar', error: 'The server answered 503. Try again later.' }] },
    { group: 'g3', owner: 'Updating Quiet Adventure', files: 9, bytes_done: 0, bytes_total: 0, state: 'interrupted', resumable: false, errors: [] },
  ] : [];
  let items = q.get('trash') === 'empty' ? [] : [
    { id: 'a1b2c3d4e5f6', kind: 'mod', label: 'Lithium', original: 'instances/survival/minecraft/mods/lithium.jar', size: 640_000, trashed_at: now() - 3600, instance_id: 'survival', is_dir: false },
    { id: 'b1b2c3d4e5f6', kind: 'screenshot', label: '2026-11-02_20.14.12.png', original: 'instances/survival/minecraft/screenshots/2026-11-02_20.14.12.png', size: 1_400_000, trashed_at: now() - 2 * DAY, instance_id: 'survival', is_dir: false },
    { id: 'c1b2c3d4e5f6', kind: 'world', label: 'New World', original: 'instances/survival/minecraft/saves/New World', size: 84_000_000, trashed_at: now() - 5 * DAY, instance_id: 'survival', is_dir: true },
  ];
  const policy = { resume: 'ask' };
  const view = () => ({ groups: structuredClone(groups), resumable: groups.filter((g) => g.resumable).length, policy: policy.resume });
  const stats = () => ({ count: items.length, size: items.reduce((n, i) => n + i.size, 0), keep_days: 7, max_bytes: 2048 * 1048576 });
  const listed = () => items.map((i) => ({ ...i, expires_at: i.trashed_at + 7 * DAY }));
  const emitTrash = () => window.__vx_emit('trash', stats());
  const emitDownloads = () => window.__vx_emit('downloads', view());
  const taken = new Set(['a1b2c3d4e5f6']);   // mock: restoring the first item hits a name clash once
  return {
    list_downloads: () => ok(view()),
    resume_downloads: (group = null) => {
      const hit = groups.filter((g) => g.resumable && (group === null || g.group === group));
      if (group !== null && !groups.some((g) => g.group === group)) return fail('not_found', 'Those downloads are no longer listed');
      if (!hit.length) return group === null ? ok(null) : fail('validation', 'These downloads cannot continue on their own. Start the install again to finish them.');
      return mockTask('Resuming downloads', () => { groups = groups.filter((g) => !hit.includes(g)); emitDownloads(); }).then((r) => r);
    },
    pause_download: () => ok(true),
    dismiss_downloads: (group) => { groups = groups.filter((g) => g.group !== group); emitDownloads(); return ok(true); },
    list_trash: () => ok({ items: listed(), stats: stats() }),
    restore_trash: (id, onConflict = 'ask') => {
      const it = items.find((i) => i.id === id);
      if (!it) return fail('not_found', 'That item is no longer in the trash');
      if (taken.has(id) && onConflict === 'ask') return fail('trash_conflict', `${it.label} already exists. Restore it under a new name?`);
      const renamed = taken.delete(id);
      items = items.filter((i) => i.id !== id);
      emitTrash();
      return ok({ id, label: it.label, renamed, name: renamed ? `${it.label} (restored)` : it.label, instance_id: it.instance_id, kind: it.kind });
    },
    purge_trash: (id) => { items = items.filter((i) => i.id !== id); emitTrash(); return ok(true); },
    empty_trash: () => { const n = items.length; items = []; emitTrash(); return ok(n); },
    prefetch: (kind, ref) => (kind && ref ? ok({ state: 'queued' }) : fail('validation', 'Nothing to prefetch')),
    cancel_prefetch: () => ok(true),
    save_session: (session) => { window.__vx_session = session; return ok(true); },
    instance_delete_info: (id) => {
      const i = find(id);
      return i ? ok({ name: i.name, size: 412_000_000, fits: true, backups: id === 'survival' ? 1 : 0, needs_confirm: id !== 'survival', keep_days: 7 }) : fail('not_found', 'Instance not found');
    },
    world_delete_info: (id, world) => ok({ name: world, size: 84_000_000, fits: true, backups: 0, needs_confirm: true, keep_days: 7 }),
    delete_world: (id, world, mode = 'trash') => {
      if (mode === 'trash') { const t = `w${Date.now()}`.slice(0, 12); items.unshift({ id: t, kind: 'world', label: world, original: `instances/${id}/minecraft/saves/${world}`, size: 84_000_000, trashed_at: now(), instance_id: id, is_dir: true }); emitTrash(); return ok({ mode, trash_id: t }); }
      return ok({ mode, trash_id: '' });
    },
    trashed: (kind, label, id) => { const t = `s${items.length}${Date.now()}`.slice(0, 12); items.unshift({ id: t, kind, label, original: `instances/${id}/minecraft/${kind}s/${label}`, size: 1_400_000, trashed_at: now(), instance_id: id, is_dir: false }); emitTrash(); return t; },
    untrash: (t) => { items = items.filter((i) => i.id !== t); emitTrash(); },
  };
}
