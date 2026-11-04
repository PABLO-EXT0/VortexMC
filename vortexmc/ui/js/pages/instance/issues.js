// Issues panel: what the pre-launch checker found, in plain words, with one-click fixes and a way to ignore a warning.
import { api } from '../../api.js';
import { h } from '../../components/dom.js';
import { icon } from '../../components/icons.js';
import { button, banner, badge, skeletonLines } from '../../components/ui.js';
import { openDialog } from '../../components/dialog.js';
import { toast } from '../../components/toast.js';
import { EVIDENCE, SEV, runFix } from '../../components/health.js';
import { gameState, isActive } from '../../components/play.js';
import { store } from '../../store.js';

const ago = (t) => {
  const s = Math.max(0, Date.now() / 1000 - t);
  return s < 60 ? 'just now' : s < 3600 ? `${Math.floor(s / 60)} min ago` : s < 86400 ? `${Math.floor(s / 3600)} h ago` : `${Math.floor(s / 86400)} d ago`;
};
const FIX_ICON = { disable: 'eye-off', enable: 'eye', remove: 'trash-2', update: 'download', find: 'search', repair: 'hard-drive', set_memory: 'cpu' };

function askReason(finding) {
  return new Promise((resolve) => {
    let value = null;
    const input = h('input', { class: 'input wide', type: 'text', maxlength: '200', placeholder: 'For example: this pack always shows it and runs fine', 'aria-label': 'Why are you ignoring this?' });
    const ok = h('button', { class: 'btn btn-primary', type: 'button', onclick: () => { if (input.value.trim()) { value = input.value.trim(); dlg.close(); } else input.focus(); } }, 'Ignore this warning');
    const dlg = openDialog({ title: 'Ignore this warning?', body: h('div', { class: 'stack' },
      h('p', { class: 'dim' }, `"${finding.title}" will stop counting for this instance. The reason is saved so you remember why. You can bring it back later.`), input),
      actions: [h('button', { class: 'btn', type: 'button', onclick: () => dlg.close() }, 'Cancel'), ok] });
    input.addEventListener('keydown', (e) => { if (e.key === 'Enter') ok.click(); });
    dlg.el.addEventListener('close', () => resolve(value));
  });
}

export function issuesCard(instance, { onChanged }) {
  const st = { report: null, error: null, busy: false, showIgnored: false };
  const body = h('div', { class: 'stack' }, skeletonLines(3));
  const card = h('section', { class: 'card issues-card stack' }, body);
  const running = () => isActive(gameState(instance));

  const load = async () => {
    try { st.report = await api.check_health(instance.id); st.error = null; } catch (e) { st.error = e; }
    draw();
  };
  const changed = async () => { await load(); onChanged?.(); };
  const act = async (fn) => { st.busy = true; draw(); try { await fn(); } catch (e) { toast.error(e.message); } st.busy = false; };
  const ignore = async (f) => {
    const reason = await askReason(f);
    if (reason) await act(async () => { st.report = await api.ignore_health_issue(instance.id, f.id, reason); toast.info('Ignored. It stays listed under "Ignored warnings".'); });
    draw();
  };
  const unignore = (f) => act(async () => { st.report = await api.unignore_health_issue(instance.id, f.id); });

  function finding(f, { ignored = false } = {}) {
    const sev = SEV[f.severity];
    const mods = f.mods_involved ?? [];
    const names = mods.slice(0, 4).map((m) => m.title).join(', ') + (mods.length > 4 ? ` and ${mods.length - 4} more` : '');
    const off = st.busy || running();
    const actions = ignored
      ? [button({ label: 'Stop ignoring', size: 'sm', disabled: st.busy, onclick: () => unignore(f) })]
      : [...f.fixes.map((fx, n) => button({ label: fx.label, icon: FIX_ICON[fx.type], size: 'sm', variant: n === 0 ? 'primary' : 'secondary',
        disabled: fx.type !== 'find' && off, onclick: () => act(() => runFix(instance.id, f, n, { onChanged: changed })) })),
      button({ label: 'Ignore', size: 'sm', variant: 'ghost', disabled: st.busy, onclick: () => ignore(f) })];
    return banner({ kind: sev.banner, title: f.title,
      body: h('div', { class: 'finding-body' },
        h('span', {}, f.detail),
        names ? h('span', { class: 'finding-mods' }, icon('puzzle', 16), names) : null,
        h('span', { class: 'finding-meta' }, badge(sev.label, sev.kind), h('span', { class: 'dim' }, EVIDENCE[f.evidence] ?? ''),
          ignored ? h('span', { class: 'dim' }, `Ignored: ${f.reason}`) : null)),
      actions });
  }

  function draw() {
    if (st.error) {
      body.replaceChildren(h('h3', {}, 'Issues'), h('p', { class: 'badge-bad' }, st.error.message), button({ label: 'Try again', icon: 'refresh-cw', onclick: () => { st.error = null; body.replaceChildren(skeletonLines(3)); load(); } }));
      return;
    }
    const r = st.report;
    if (!r) return;
    const empty = !r.findings.length;
    const checked = r.summary.checked ? `Last checked ${ago(r.summary.checked)}` : '';
    const kids = [
      h('div', { class: 'mods-head' },
        h('div', {}, h('h3', {}, 'Issues'), h('p', { class: 'dim' }, empty ? 'Nothing to fix' : `${r.findings.length} to look at · ${checked}`)),
        button({ label: 'Check again', icon: 'refresh-cw', disabled: st.busy, onclick: () => act(load) })),
      running() ? h('p', { class: 'dim' }, 'Stop the game to apply fixes.') : null,
      empty ? h('div', { class: 'issues-empty' }, icon('shield-check', 24),
        h('div', {}, h('strong', {}, 'No issues found'), h('p', { class: 'dim' }, instance.type === 'horizon' ? `${checked}.` : `${checked}. ${r.mods} mod${r.mods === 1 ? '' : 's'} checked against ${instance.loader ? instance.loader[0].toUpperCase() + instance.loader.slice(1) : 'vanilla'} and Minecraft ${instance.mc_version}.`)))
        : h('div', { class: 'stack' }, r.findings.map((f) => finding(f))),
      r.ignored.length ? h('div', { class: 'stack' },
        button({ label: `${st.showIgnored ? 'Hide' : 'Show'} ${r.ignored.length} ignored warning${r.ignored.length === 1 ? '' : 's'}`, size: 'sm', variant: 'ghost', onclick: () => { st.showIgnored = !st.showIgnored; draw(); } }),
        ...(st.showIgnored ? r.ignored.map((f) => finding(f, { ignored: true })) : [])) : null];
    body.replaceChildren(...kids.filter(Boolean));
  }

  const unwatch = store.select((s) => s.games[instance.id]?.state, () => { if (card.isConnected && st.report) draw(); });
  load();
  return { el: card, reload: load, stop: unwatch };
}
