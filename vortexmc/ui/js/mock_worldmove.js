// Mock world transfer and world trash for UI work (?mock=1). Same rules and error codes as the backend, invented names.
// Mock only: &worldtrash=empty starts with an empty world trash; &transfer=fail makes the next transfer's check fail.
import { worldsOf } from './mock_play.js';

const q = new URLSearchParams(location.search);
const DAY = 86400;
const KEEP = 7 * DAY;
const key = (v) => { const m = /^(\d+)\.(\d+)(?:\.(\d+))?$/.exec(v || ''); return m ? [+m[1], +m[2], +(m[3] || 0)] : null; };
const cmp = (a, b) => { for (let i = 0; i < 3; i++) if (a[i] !== b[i]) return a[i] > b[i] ? 1 : -1; return 0; };
const human = (n) => (n > 1e9 ? `${(n / 1073741824).toFixed(1)} GB` : `${(n / 1048576).toFixed(1)} MB`);   // i18n-ok: mirrors the backend's English task text

export function mockWorldMove({ ok, fail, find, tasks, config }) {
  const now = () => Date.now() / 1000;
  const keep = () => (config().world_trash?.keep_days ?? 7) * DAY;
  let items = q.get('worldtrash') === 'empty' ? [] : [
    { id: 'a0a0a0a0a0a1', world_name: 'Seaside Village', folder: 'Seaside Village', instance_id: 'seed-2', instance_name: 'Plain Survival', size: 412_000_000, version: '26.3', data_version: 4600, deleted_at: now() - KEEP + 2 * 3600, reason: 'delete', icon: '' },
    { id: 'a0a0a0a0a0a2', world_name: 'Skyblock Run', folder: 'Skyblock Run', instance_id: 'seed-1', instance_name: 'Fabric Daily', size: 38_000_000, version: '1.21.11', data_version: 4500, deleted_at: now() - 3 * DAY - 4 * 3600, reason: 'replace', icon: '' },
    { id: 'a0a0a0a0a0a3', world_name: 'Test Flat', folder: 'Test Flat', instance_id: 'seed-1', instance_name: 'Fabric Daily', size: 2_400_000, version: '1.21.11', data_version: 4500, deleted_at: now() - 3600, reason: 'move', icon: '' },
    { id: 'a0a0a0a0a0a4', world_name: 'Old Server Map', folder: 'Old Server Map', instance_id: 'gone-1', instance_name: 'Retired Pack', size: 1_900_000_000, version: '1.20.1', data_version: 3465, deleted_at: now() - 5 * DAY, reason: 'delete', icon: '' },
  ];
  const undos = {};
  const exists = (id) => Boolean(find(id));
  const view = (i) => {
    const left = Math.min(KEEP, Math.max(0, i.deleted_at + keep() - now()));
    return { ...i, instance_exists: exists(i.instance_id), seconds_left: left, purge_at: now() + left };
  };
  const stats = () => {
    const size = items.reduce((n, i) => n + i.size, 0), max = (config().world_trash?.max_gb ?? 50) * 1073741824;
    let over = size - max; const early = [];
    for (const i of [...items].sort((a, b) => a.deleted_at - b.deleted_at)) { if (over <= 0) break; early.push(i.id); over -= i.size; }
    return { count: items.length, size, max_bytes: max, keep_days: keep() / DAY, retention_s: keep(), over_by: Math.max(0, size - max), early };
  };
  const emit = () => window.__vx_emit('world_trash', stats());
  const put = (instanceId, w, reason) => {
    const id = Math.random().toString(16).slice(2, 14).padEnd(12, '0');
    items.unshift({ id, world_name: w.title, folder: w.folder, instance_id: instanceId, instance_name: find(instanceId)?.name ?? '', size: w.size, version: w.version, data_version: w.data_version ?? null, deleted_at: now(), reason, icon: w.icon, world: w });
    emit();
    return id;
  };
  const running = (id) => ['preparing', 'running'].includes(find(id)?.state);
  const freeName = (list, name) => { let n = 2; let out = name; while (list.some((w) => w.folder.toLowerCase() === out.toLowerCase())) out = `${name} (${n++})`; return out; };
  const flags = (w, target, source) => {
    const out = [];
    const a = key(w.version), b = key(target.mc_version);
    const order = !a || !b ? 'unknown' : ['older', 'same', 'newer'][cmp(a, b) + 1];
    if (order === 'newer') out.push({ level: 'red', code: 'newer' });
    if (order === 'older') out.push({ level: 'amber', code: 'older' });
    if (order === 'unknown') out.push({ level: 'blue', code: 'unknown' });
    if (w.modded || source.loader) out.push({ level: 'blue', code: source.loader && source.loader === target.loader ? 'modded_same' : 'modded', loader: source.loader || '' });
    if (target.type !== 'horizon') return out;
    // Horizon: newer is a hard stop, Java mods are left behind (same as world_transfer._horizon_flags).
    return out.map((f) => (f.code === 'newer' ? { level: 'red', code: 'horizon_newer' } : f.code.startsWith('modded') ? { level: 'blue', code: 'horizon_mods', loader: f.loader } : f));
  };
  const worst = (f) => ['red', 'amber', 'blue'].find((l) => f.some((x) => x.level === l)) ?? '';

  function plan(sourceId, folders, targetIds, mode) {
    const src = find(sourceId);
    if (!src) return { error: ['not_found', 'That instance no longer exists'] };
    if (mode === 'move' && targetIds.length !== 1) return { error: ['validation', 'A world can move to one instance at a time'] };
    const worlds = folders.map((f) => worldsOf(sourceId).find((w) => w.folder === f)).filter(Boolean);
    if (worlds.length !== folders.length) return { error: ['validation', 'That world is no longer there'] };
    const blocked = [];
    if (running(sourceId)) blocked.push({ code: 'source_running', instance_id: sourceId });
    for (const w of worlds) if (w.problem === 'links') blocked.push({ code: 'links', world: w.folder, message: `The world contains a link (region/escape). Links are never followed out of a world, so it was not moved.` });   // i18n-ok: backend text
    const targets = targetIds.map((id) => {
      const t = find(id);
      const out = { id, name: t.name, mc_version: t.mc_version, loader: t.loader || '', blocked: [], worlds: {}, need: 0, free: 120_000_000_000, enough: true };
      if (running(id)) out.blocked.push('target_running');
      for (const w of worlds) {
        const f = flags(w, t, src);
        const taken = worldsOf(id).some((x) => x.folder.toLowerCase() === w.folder.toLowerCase());
        out.worlds[w.folder] = { flags: f, worst: worst(f), conflict: taken, name: freeName(worldsOf(id), w.folder) };
        out.need += mode === 'move' ? 0 : w.size;
      }
      if (Object.values(out.worlds).some((r) => r.flags.some((f) => f.code === 'horizon_newer'))) out.blocked.push('horizon_newer');
      out.enough = out.free - out.need > 268_435_456 || !out.need;
      if (!out.enough) out.blocked.push('no_space');
      blocked.push(...out.blocked.map((code) => ({ code, instance_id: id })));
      return out;
    });
    return { mode, source: { id: sourceId, name: src.name, mc_version: src.mc_version, loader: src.loader || '' }, total: worlds.reduce((n, w) => n + w.size, 0) * (mode === 'copy' ? targets.length : 1),
      worlds: worlds.map((w) => ({ folder: w.folder, title: w.title, version: w.version, data_version: w.data_version ?? null, last_played: null, modded: Boolean(w.modded), damaged: w.damaged, icon: w.icon, size: w.size, files: 1200, problem: w.problem ?? '' })), targets, blocked };
  }

  // A task that reports bytes, speed and time left like the backend's, and applies the change at the end.
  function startTask(name, total, apply) {
    const t = { id: `x${Date.now()}`, name, state: 'running', progress: 0, message: '', error: null, cancellable: true, started: now(), finished: null, public: { pausable: false } };
    tasks.push(t);
    const steps = 30, rate = Math.max(total / 3, 1);
    let i = 0;
    const timer = setInterval(() => {
      i += 1;
      if (t.state === 'cancelled') { t.finished = now(); clearInterval(timer); window.__vx_emit('task', { ...t }); return; }
      const done = Math.min(total, (total * i) / steps);
      t.progress = i / steps;
      t.message = `${name}: ${human(done)} of ${human(total)} · ${human(rate)}/s · ${Math.ceil((total - done) / rate) + 1}s left`;   // i18n-ok: backend text
      if (i >= steps) {
        try { t.public = apply(); t.state = 'done'; } catch (e) { t.state = 'error'; t.error = e.message; }
        t.finished = now(); clearInterval(timer);
      }
      window.__vx_emit('task', { ...t });
    }, 100);
    return ok({ ...t });
  }

  function apply(p, sourceId, mode, opts) {
    if (q.get('transfer') === 'fail') throw new Error('The copy does not match the original, so nothing was replaced. Check the free space and try again.');
    const done = [], skipped = [], ops = [];
    for (const t of p.targets) {
      for (const w of p.worlds) {
        const info = t.worlds[w.folder];
        const row = { folder: w.folder, title: w.title, target_id: t.id, target_name: t.name };
        if (info.conflict && opts.conflict === 'skip') { skipped.push({ ...row, reason: 'exists' }); continue; }
        const list = worldsOf(t.id), src = worldsOf(sourceId);
        const orig = src.find((x) => x.folder === w.folder);
        let name = w.folder, replaced = '';
        if (info.conflict && opts.conflict === 'replace') { const old = list.find((x) => x.folder.toLowerCase() === name.toLowerCase()); list.splice(list.indexOf(old), 1); replaced = put(t.id, old, 'replace'); }
        else if (info.conflict) name = freeName(list, w.folder);
        list.push({ ...orig, folder: name, title: orig.title });
        let trashId = '';
        if (mode === 'move') { src.splice(src.indexOf(orig), 1); trashId = q.get('volumes') === 'two' ? put(sourceId, orig, 'move') : ''; }
        ops.push({ target: t.id, name, mode, source: sourceId, orig, trashId, replaced });
        done.push({ ...row, name, how: mode === 'copy' ? 'copy' : trashId ? 'move_copy' : 'rename' });
      }
    }
    const undoId = ops.length ? `u${Date.now()}`.slice(0, 12) : '';
    if (undoId) undos[undoId] = ops;
    return { mode, done, skipped, failed: [], undo_id: undoId };
  }

  return {
    plan_world_transfer: (sourceId, folders, targetIds, mode = 'copy') => { const p = plan(sourceId, folders, targetIds, mode); return p.error ? fail(...p.error) : ok(p); },
    start_world_transfer: (sourceId, folders, targetIds, mode = 'copy', options = {}) => {
      const p = plan(sourceId, folders, targetIds, mode);
      if (p.error) return fail(...p.error);
      if (p.blocked.length) return fail('transfer_blocked', 'This transfer cannot run right now.', { blocked: p.blocked });
      if (!options.accept_risk && p.targets.some((t) => Object.values(t.worlds).some((r) => r.worst === 'red'))) return fail('transfer_blocked', 'A world is newer than its target\'s Minecraft version. Confirm to transfer it anyway.');
      const n = folders.length;
      return startTask(`${mode === 'copy' ? 'Copying' : 'Moving'} ${n} world${n === 1 ? '' : 's'}`, Math.max(p.total, 1), () => apply(p, sourceId, mode, options));   // i18n-ok: backend text
    },
    undo_world_transfer: (undoId) => {
      const ops = undos[undoId];
      if (!ops) return startTask('Undoing the world transfer', 1, () => { throw new Error('That transfer can no longer be undone from here.'); });   // i18n-ok: backend text
      return startTask('Undoing the world transfer', 1, () => {   // i18n-ok: backend text
        for (const o of [...ops].reverse()) {
          const list = worldsOf(o.target);
          const copy = list.find((x) => x.folder === o.name);
          if (copy) { list.splice(list.indexOf(copy), 1); if (o.mode === 'copy' || o.trashId) put(o.target, copy, 'undo'); }
          if (o.mode === 'move') { worldsOf(o.source).push(o.orig); items = items.filter((i) => i.id !== o.trashId); }
          if (o.replaced) { const r = items.find((i) => i.id === o.replaced); if (r) { list.push(r.world); items = items.filter((i) => i !== r); } }
        }
        delete undos[undoId]; emit();
        return { undone: ops.length };
      });
    },
    list_world_trash: () => ok({ items: items.map(view), stats: stats() }),
    restore_world_trash: (id, instanceId = '', onConflict = 'ask') => {
      const it = items.find((i) => i.id === id);
      if (!it) return fail('not_found', 'That world is no longer in the trash');
      const target = instanceId || it.instance_id;
      if (!exists(target)) return fail('world_trash_no_instance', 'The instance this world came from no longer exists. Choose one to restore it into.');
      if (running(target)) return fail('validation', 'Stop the game first');
      const list = worldsOf(target);
      let name = it.folder, replaced = '';
      const taken = list.find((w) => w.folder.toLowerCase() === name.toLowerCase());
      if (taken && onConflict === 'ask') return fail('world_conflict', `A world named ${name} already exists there.`, { name });   // i18n-ok: backend text
      if (taken && onConflict === 'rename') name = freeName(list, name);
      if (taken && onConflict === 'replace') { list.splice(list.indexOf(taken), 1); replaced = put(target, taken, 'replace'); }
      list.push({ ...(it.world ?? { folder: name, title: it.world_name, damaged: false, last_played: -1, mode: 'Survival', hardcore: false, version: it.version, size: it.size, size_exact: true, icon: '' }), folder: name });
      items = items.filter((i) => i !== it); emit();
      return ok({ id, name, world_name: it.world_name, instance_id: target, renamed: name !== it.folder, replaced_trash_id: replaced });
    },
    purge_world_trash: (ids) => { const before = items.length; items = items.filter((i) => !ids.includes(i.id)); emit(); return ok(before - items.length); },
    empty_world_trash: () => { const n = items.length; items = []; emit(); return ok(n); },
    world_delete_info: (id, folder) => {
      const w = worldsOf(id).find((x) => x.folder === folder);
      if (!w) return fail('validation', 'That world is no longer there');
      const s = stats(); const over = s.size + w.size - s.max_bytes;
      const room = []; let left = over;
      for (const i of [...items].sort((a, b) => a.deleted_at - b.deleted_at)) { if (left <= 0) break; room.push(i); left -= i.size; }
      return ok({ name: folder, size: w.size, fits: true, backups: 0, needs_confirm: true, keep_days: s.keep_days, world_trash: true, over_cap: over > 0, make_room: room.map((i) => i.id), make_room_names: room.map((i) => i.world_name) });
    },
    delete_world: (id, folder) => {
      if (running(id)) return fail('validation', 'Stop the game first');
      const list = worldsOf(id); const w = list.find((x) => x.folder === folder);
      if (!w) return fail('validation', 'That world is no longer there');
      list.splice(list.indexOf(w), 1);
      return ok({ mode: 'trash', trash_id: put(id, w, 'delete'), world_trash: true });
    },
  };
}
