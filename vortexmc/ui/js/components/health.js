// Compatibility checker pieces shared by pages: severity labels, the badge, the launch-anyway dialog, running a fix.
import { api, on } from '../api.js';
import { store } from '../store.js';
import { h } from './dom.js';
import { icon } from './icons.js';
import { openDialog } from './dialog.js';
import { toast } from './toast.js';
import { waitTask } from './waittask.js';

// red = will not launch, amber = likely problem, blue = tip
export const SEV = {
  red: { label: 'Will not launch', kind: 'bad', banner: 'danger', icon: 'circle-x' },
  amber: { label: 'Likely problem', kind: 'warn', banner: 'warning', icon: 'triangle-alert' },
  blue: { label: 'Tip', kind: 'info', banner: 'info', icon: 'info' },
};
export const EVIDENCE = { declared: 'Declared by the mod or by Mojang', heuristic: 'Our own guess, it may be wrong' };

export const worst = (instanceId) => store.get().health[instanceId]?.worst ?? '';

export function initHealth() {
  on('health', ({ instance_id: id, summary }) => store.set((s) => ({ health: { ...s.health, [id]: summary } })));
}

// The last known answer for a list of instances (cards, Home). Instances never checked get scanned in the background
// and arrive later through the 'health' event.
export async function loadSummaries(instances) {
  if (!instances.length) return;
  try {
    const found = await api.health_summaries(instances.map((i) => i.id));
    store.set((s) => ({ health: { ...s.health, ...Object.fromEntries(Object.entries(found).filter(([, v]) => v)) } }));
  } catch { /* badges are a convenience: the page works without them */ }
}

const countText = (s) => {
  const parts = ['red', 'amber', 'blue'].filter((k) => s.counts[k]).map((k) => `${s.counts[k]} ${SEV[k].label.toLowerCase()}`);
  return parts.join(', ');
};

// A badge that follows the instance's worst severity. Empty when there is nothing to show.
export function healthBadge(instance) {
  const el = h('span', { class: 'health-badge' });
  const draw = () => {
    const s = store.get().health[instance.id];
    if (!s?.worst) { el.replaceChildren(); el.hidden = true; return; }
    const sev = SEV[s.worst];
    el.hidden = false;
    el.className = `badge badge-${sev.kind} health-badge`;
    el.title = countText(s);
    el.replaceChildren(icon(sev.icon), h('span', {}, sev.label));
  };
  let seen = false;   // the page may still be detached while the first answer arrives
  const off = store.select((s) => s.health[instance.id], () => { if (el.isConnected) seen = true; if (el.isConnected || !seen) draw(); else off(); });
  draw();
  return el;
}

// Resolves true when the person chooses to launch despite red findings.
export function launchAnywayDialog(details, name) {
  return new Promise((resolve) => {
    let answer = false;
    const list = (details.findings ?? []).map((f) => h('li', {}, h('strong', {}, f.title), h('span', { class: 'dim' }, ` ${f.detail}`)));
    const more = details.total - list.length;
    const dlg = openDialog({ title: `${name} will probably not start`, wide: true,
      body: h('div', { class: 'stack' },
        h('p', { class: 'dim' }, 'These problems usually stop the game before the main menu. Fix them on the instance page, or start anyway.'),
        h('ul', { class: 'health-list' }, list), more > 0 ? h('p', { class: 'dim' }, `and ${more} more`) : null),
      actions: [
        h('a', { class: 'btn btn-primary', href: '#/instance?id=' + encodeURIComponent(details.instance_id ?? ''), onclick: () => dlg.close() }, 'Show the issues'),
        h('button', { class: 'btn btn-danger', type: 'button', onclick: () => { answer = true; dlg.close(); } }, 'Launch anyway')] });
    dlg.el.addEventListener('close', () => resolve(answer));
  });
}

// --- fixes ---
async function undo(u) {
  const id = u.instance_id;
  if (u.kind === 'enable' || u.kind === 'disable') for (const p of u.paths) await api.set_mod_enabled(id, p, u.kind === 'enable');
  else if (u.kind === 'change') for (const c of [...u.change_ids].reverse()) await api.undo_mod_change(id, c);
  else if (u.kind === 'patch') await api.update_instance(id, u.patch);
  else if (u.kind === 'history') {
    const last = (await api.list_mods(id)).history[0];
    if (last) await api.undo_mod_change(id, last.id);
  }
}

// Applies fix number `index` of `finding`. Resolves true when something changed (the caller then reloads).
export async function runFix(instanceId, finding, index, { onChanged }) {
  const fix = finding.fixes[index];
  if (fix.type === 'find') { location.hash = `#/discover?instance=${encodeURIComponent(instanceId)}&q=${encodeURIComponent(fix.query ?? '')}`; return; }
  try {
    const res = await api.fix_health_issue(instanceId, finding.id, index);
    if (res.task) {
      toast.info(`${res.message}…`);
      const { state, error } = await waitTask(res.task.id);
      if (state === 'error') { toast.error(error || 'That did not work'); onChanged(); return; }
      if (state !== 'done') { onChanged(); return; }
    }
    const action = res.undo ? { label: 'Undo', onclick: async () => {
      try { await undo({ instance_id: instanceId, ...res.undo }); toast.info('Change undone'); } catch (e) { toast.error(e.message); }
      onChanged();
    } } : null;
    toast.success(res.message || 'Done', action);
  } catch (e) { toast.error(e.message); }
  onChanged();
}
