// Compatibility checker pieces shared by pages: severity labels, the badge, the launch-anyway dialog, running a fix.
import { api, on } from '../api.js';
import { store } from '../store.js';
import { h } from './dom.js';
import { icon } from './icons.js';
import { openDialog } from './dialog.js';
import { toast } from './toast.js';
import { waitTask } from './waittask.js';
import { startSafeMode } from './safemode.js';
import { t } from '../i18n.js';

// red = will not launch, amber = likely problem, blue = tip
export const SEV = {
  red: { label: t('health.will_not_launch'), kind: 'bad', banner: 'danger', icon: 'circle-x' },
  amber: { label: t('health.likely_problem'), kind: 'warn', banner: 'warning', icon: 'triangle-alert' },
  blue: { label: t('health.tip'), kind: 'info', banner: 'info', icon: 'info' },
};
export const EVIDENCE = { declared: t('health.declared_by_the_mod_or_by'), heuristic: t('health.our_own_guess_it_may_be') };

export const worst = (instanceId) => store.get().health[instanceId]?.worst ?? '';

// A finished job can change an instance's answer (a repair, a loader reinstall, a Horizon build). The backend re-checks after
// the jobs it knows (repairs, builds); this covers the rest: when a job ends (launches excepted: the launch gate already
// checks), ask for a fresh check of the instances it names AND of every instance that is showing an alert right now, since
// those are the badges that can go stale. Several jobs ending together become one round. The answer comes back through the
// same 'health' event.
const ENDED = new Set(['done', 'error', 'cancelled']);
const seenEnd = new Set();
let timer = null;
const pendingNames = [];

async function recheckRound() {
  timer = null;
  const named = pendingNames.splice(0);
  let list = [];
  try { list = (await api.list_instances()).instances; } catch { return; }
  const alerting = (id) => ['red', 'amber'].includes(store.get().health[id]?.worst);
  for (const i of list) {
    if (alerting(i.id) || named.some((n) => i.name && n.includes(i.name))) api.check_health(i.id).catch(() => {});
  }
}

export function initHealth() {
  on('health', ({ instance_id: id, summary }) => store.set((s) => ({ health: { ...s.health, [id]: summary } })));
  on('task', (task) => {
    if (!ENDED.has(task.state) || seenEnd.has(task.id) || String(task.name).startsWith('Launching ')) return;   // i18n-ok: backend task name
    seenEnd.add(task.id);
    pendingNames.push(String(task.name));
    timer ??= setTimeout(recheckRound, 800);
  });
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
    const dlg = openDialog({ title: t('health.name_will_probably_not_start', { name }), wide: true,
      body: h('div', { class: 'stack' },
        h('p', { class: 'dim' }, t('health.these_problems_usually_stop_the_game')),
        h('ul', { class: 'health-list' }, list), more > 0 ? h('p', { class: 'dim' }, t('health.and_more_more', { more })) : null),
      actions: [
        h('a', { class: 'btn btn-primary', href: '#/instance?id=' + encodeURIComponent(details.instance_id ?? ''), onclick: () => dlg.close() }, t('health.show_the_issues')),
        h('button', { class: 'btn', type: 'button', onclick: () => { dlg.close(); startSafeMode({ id: details.instance_id, name, type: details.type }); } }, icon('shield-check'), t('common.start_in_safe_mode')),
        h('button', { class: 'btn btn-danger', type: 'button', onclick: () => { answer = true; dlg.close(); } }, t('health.launch_anyway'))] });
    dlg.el.addEventListener('close', () => resolve(answer));
  });
}

// --- fixes ---
async function undo(u) {
  const id = u.instance_id;
  if (u.kind === 'enable' || u.kind === 'disable') for (const p of u.paths) await api.set_mod_enabled(id, p, u.kind === 'enable');
  else if (u.kind === 'change') for (const c of [...u.change_ids].reverse()) await api.undo_mod_change(id, c);
  else if (u.kind === 'horizon_on') for (const f of u.files) await api.horizon_native_toggle(id, f, true);
  else if (u.kind === 'trash') for (const t_ of u.ids) await api.restore_trash(t_);
  else if (u.kind === 'patch') await api.update_instance(id, u.patch, true);   // an undo restores an earlier value, so no new question
  else if (u.kind === 'history') {
    const last = (await api.list_mods(id)).history[0];
    if (last) await api.undo_mod_change(id, last.id);
  }
}

// Applies fix number `index` of `finding`. Resolves true when something changed (the caller then reloads).
export async function runFix(instanceId, finding, index, { onChanged }) {
  const fix = finding.fixes[index];
  if (fix.type === 'find') { location.hash = `#/discover?instance=${encodeURIComponent(instanceId)}&q=${encodeURIComponent(fix.query ?? '')}`; return; }
  if (fix.type === 'horizon_prepare') { location.hash = `#/instance?id=${encodeURIComponent(instanceId)}&tab=mods`; return; }   // the trust prompt lives there
  try {
    const res = await api.fix_health_issue(instanceId, finding.id, index);
    if (res.task) {
      toast.info(`${res.message}…`);
      const { state, error } = await waitTask(res.task.id);
      if (state === 'error') { toast.error(error || t('common.that_did_not_work')); onChanged(); return; }
      if (state !== 'done') { onChanged(); return; }
    }
    const action = res.undo ? { label: t('common.undo'), onclick: async () => {
      try { await undo({ instance_id: instanceId, ...res.undo }); toast.info(t('health.change_undone')); } catch (e) { toast.error(e.message); }
      onChanged();
    } } : null;
    toast.success(res.message || t('health.done'), action);
  } catch (e) { toast.error(e.message); }
  onChanged();
}
