// Issues panel: what the pre-launch checker found, in plain words, with one-click fixes and a way to ignore a warning.
import { api } from '../../api.js';
import { h } from '../../components/dom.js';
import { timeAgo } from '../../components/format.js';
import { loaderName } from '../../components/loaderpicker.js';
import { icon } from '../../components/icons.js';
import { button, banner, badge, skeletonLines } from '../../components/ui.js';
import { openDialog } from '../../components/dialog.js';
import { toast } from '../../components/toast.js';
import { EVIDENCE, SEV, runFix } from '../../components/health.js';
import { gameState, isActive } from '../../components/play.js';
import { store } from '../../store.js';
import { startSafeMode } from '../../components/safemode.js';
import { t as tr } from '../../i18n.js';

const FIX_ICON = { disable: 'eye-off', enable: 'eye', remove: 'trash-2', update: 'download', find: 'search', repair: 'hard-drive', set_memory: 'cpu' };

function askReason(finding) {
  return new Promise((resolve) => {
    let value = null;
    const input = h('input', { class: 'input wide', type: 'text', maxlength: '200', placeholder: tr('instance_issues.for_example_this_pack_always_shows'), 'aria-label': tr('instance_issues.why_are_you_ignoring_this') });
    const ok = h('button', { class: 'btn btn-primary', type: 'button', onclick: () => { if (input.value.trim()) { value = input.value.trim(); dlg.close(); } else input.focus(); } }, tr('instance_issues.ignore_this_warning'));
    const dlg = openDialog({ title: tr('instance_issues.ignore_this_warning_2'), body: h('div', { class: 'stack' },
      h('p', { class: 'dim' }, tr('instance_issues.title_will_stop_counting_for_this', { title: finding.title })), input),
      actions: [h('button', { class: 'btn', type: 'button', onclick: () => dlg.close() }, tr('common.cancel')), ok] });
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
    if (reason) await act(async () => { st.report = await api.ignore_health_issue(instance.id, f.id, reason); toast.info(tr('instance_issues.ignored_it_stays_listed_under_ignored')); });
    draw();
  };
  const unignore = (f) => act(async () => { st.report = await api.unignore_health_issue(instance.id, f.id); });

  function finding(f, { ignored = false } = {}) {
    const sev = SEV[f.severity];
    const mods = f.mods_involved ?? [];
    const names = mods.length > 4 ? tr('issues.and_more', { names: mods.slice(0, 4).map((m) => m.title).join(', '), count: mods.length - 4 }) : mods.map((m) => m.title).join(', ');
    const off = st.busy || running();
    const actions = ignored
      ? [button({ label: tr('instance_issues.stop_ignoring'), size: 'sm', disabled: st.busy, onclick: () => unignore(f) })]
      : [...f.fixes.map((fx, n) => button({ label: fx.label, icon: FIX_ICON[fx.type], size: 'sm', variant: n === 0 ? 'primary' : 'secondary',
        disabled: fx.type !== 'find' && off, onclick: () => act(() => runFix(instance.id, f, n, { onChanged: changed })) })),
      button({ label: tr('instance_issues.ignore'), size: 'sm', variant: 'ghost', disabled: st.busy, onclick: () => ignore(f) })];
    return banner({ kind: sev.banner, title: f.title,
      body: h('div', { class: 'finding-body' },
        h('span', {}, f.detail),
        names ? h('span', { class: 'finding-mods' }, icon('puzzle', 16), names) : null,
        h('span', { class: 'finding-meta' }, badge(sev.label, sev.kind), h('span', { class: 'dim' }, EVIDENCE[f.evidence] ?? ''),
          ignored ? h('span', { class: 'dim' }, tr('instance_issues.ignored_reason', { reason: f.reason })) : null)),
      actions });
  }

  function draw() {
    if (st.error) {
      body.replaceChildren(h('h3', {}, tr('instance_issues.issues')), h('p', { class: 'badge-bad' }, st.error.message), button({ label: tr('common.try_again'), icon: 'refresh-cw', onclick: () => { st.error = null; body.replaceChildren(skeletonLines(3)); load(); } }));
      return;
    }
    const r = st.report;
    if (!r) return;
    const empty = !r.findings.length;
    const checked = r.summary.checked ? tr('instance_issues.last_checked_ago', { ago: timeAgo(r.summary.checked) }) : '';
    const kids = [
      h('div', { class: 'mods-head' },
        h('div', {}, h('h3', {}, tr('instance_issues.issues')), h('p', { class: 'dim' }, empty ? tr('instance_issues.nothing_to_fix') : tr('instance_issues.length_to_look_at_checked', { length: r.findings.length, checked }))),
        h('div', { class: 'row' },
          instance.type === 'horizon' ? null : button({ label: tr('common.start_in_safe_mode'), icon: 'shield-check', disabled: st.busy || running(), onclick: () => startSafeMode(instance) }),
          button({ label: tr('instance_issues.check_again'), icon: 'refresh-cw', disabled: st.busy, onclick: () => act(load) }))),
      running() ? h('p', { class: 'dim' }, tr('instance_issues.stop_the_game_to_apply_fixes')) : null,
      empty ? h('div', { class: 'issues-empty' }, icon('shield-check', 24),
        h('div', {}, h('strong', {}, tr('instance_issues.no_issues_found')), h('p', { class: 'dim' }, instance.type === 'horizon' ? `${checked}.` : tr('issues.checked_loader', { checked, count: r.mods, loader: instance.loader ? loaderName(instance.loader) : 'vanilla', mc: instance.mc_version }))))
        : h('div', { class: 'stack' }, r.findings.map((f) => finding(f))),
      r.ignored.length ? h('div', { class: 'stack' },
        button({ label: tr(st.showIgnored ? 'issues.hide_ignored' : 'issues.show_ignored', { count: r.ignored.length }), size: 'sm', variant: 'ghost', onclick: () => { st.showIgnored = !st.showIgnored; draw(); } }),
        ...(st.showIgnored ? r.ignored.map((f) => finding(f, { ignored: true })) : [])) : null];
    body.replaceChildren(...kids.filter(Boolean));
  }

  const unwatch = store.select((s) => s.games[instance.id]?.state, () => { if (card.isConnected && st.report) draw(); });
  load();
  return { el: card, reload: load, stop: unwatch };
}
