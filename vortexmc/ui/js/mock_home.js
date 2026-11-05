// Mock first-run setup, data folder and notifications for UI work (?mock=1).
// Mock only: &firstrun=1 starts with the setup open (&step=folder resumes there)  &notifications=seed  &datafolder=pending|locked
const q = new URLSearchParams(location.search);
const STEPS = ['welcome', 'look', 'folder', 'profile', 'import', 'instance', 'done'];
const ago = (s) => Date.now() / 1000 - s;

const SEED = [
  { kind: 'crash', title: 'Skyblock crashed', body: 'Mixin apply failed. Likely: sodium.', tone: 'danger', action: { type: 'analyze', instance_id: 'mock-1' }, time: ago(300) },
  { kind: 'update', title: 'VortexMC 0.2.0 is available', body: 'Faster instance list on big libraries.', tone: 'info', action: { type: 'view_update' }, time: ago(5400) },
  { kind: 'download', title: 'Download finished', body: 'Installing Java 21', tone: 'success', action: null, time: ago(9000), read: true },
  { kind: 'repair', title: 'Repair suggested for Survival', body: '3 game files missing or damaged', tone: 'warning', action: { type: 'repair', instance_id: 'mock-2' }, time: ago(90000), read: true },
];

export function mockHome({ ok }) {
  const ob = { state: q.get('firstrun') ? 'running' : 'done', step: q.get('step') ?? 'welcome', skipped: false };
  const folder = { path: '/mock/VortexMC', default_path: '/mock/VortexMC', locked: q.get('datafolder') === 'locked', pending: q.get('datafolder') === 'pending' ? '/mock/Games/VortexMC' : null };
  const folderView = () => ({ ...folder, is_default: folder.path === folder.default_path });
  let items = q.get('notifications') === 'seed' ? SEED.map((n, i) => ({ id: `n${i}`, key: '', read: false, ...n })) : [];
  const view = () => ({ items: structuredClone(items), unread: items.filter((n) => !n.read).length });
  const publish = () => { window.__vx_emit('notifications', view()); return ok(view()); };
  const onboarding = () => ({ ...ob, steps: STEPS, show: ob.state !== 'done' });
  return {
    get_onboarding: () => ok(onboarding()),
    set_onboarding_step: (step) => { Object.assign(ob, { state: 'running', step, skipped: false }); return ok(onboarding()); },
    finish_onboarding: (skipped = false) => { Object.assign(ob, { state: 'done', step: 'welcome', skipped }); return ok(onboarding()); },
    restart_onboarding: () => { Object.assign(ob, { state: 'running', step: 'welcome', skipped: false }); return ok(onboarding()); },
    get_data_folder: () => ok(folderView()),
    choose_data_folder: () => { folder.pending = '/mock/Games/VortexMC'; return ok(folderView()); },
    reset_data_folder: () => { folder.pending = null; return ok(folderView()); },
    restart_app: () => ok(true),
    list_notifications: () => ok(view()),
    mark_notification_read: (id) => { items.find((n) => n.id === id && (n.read = true)); return publish(); },
    mark_all_notifications_read: () => { items.forEach((n) => { n.read = true; }); return publish(); },
    dismiss_notification: (id) => { items = items.filter((n) => n.id !== id); return publish(); },
    clear_notifications: () => { items = []; return publish(); },
  };
}
