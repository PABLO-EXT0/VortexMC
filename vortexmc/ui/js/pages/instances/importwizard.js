// Instances > Import: bring an instance over from another launcher. Sources, what to take, review, progress, done.
// The review is the same one modpacks and instance zips use (components/packreview.js). The page only holds source ids.
import { api } from '../../api.js';
import { store } from '../../store.js';
import { h } from '../../components/dom.js';
import { icon } from '../../components/icons.js';
import { openDialog } from '../../components/dialog.js';
import { banner, badge, progressBar, setProgress, skeletonLines } from '../../components/ui.js';
import { emptyState } from '../../components/states.js';
import { checkbox } from '../../components/controls.js';
import { reviewForm } from '../../components/packreview.js';
import { skyline } from '../../components/skyline.js';
import { formatBytes, formatMemory } from '../../components/format.js';
import { waitTask } from '../../components/waittask.js';
import { swapContent } from '../../motion.js';
import { importInstanceZip } from '../modpacks/flow.js';
import { loaderSection } from './import_loader.js';
import { t } from '../../i18n.js';

const btn = (label, onclick, variant = '', iconName = null) => h('button', { class: `btn${variant ? ` btn-${variant}` : ''}`, type: 'button', onclick }, iconName ? icon(iconName) : null, label);
const CATEGORY = () => ({ mods: t('import.cat_mods'), config: t('import.cat_config'), saves: t('import.cat_saves'), resourcepacks: t('import.cat_resourcepacks'),
  shaderpacks: t('import.cat_shaderpacks'), options: t('import.cat_options'), servers: t('import.cat_servers'), screenshots: t('import.cat_screenshots') });

function sourceRow(s, pick) {
  const line = [s.mc_version || t('import.version_not_stated'), s.loader ? `${s.loader_label} ${s.loader_version}` : null].filter(Boolean).join(' · ');
  return h('li', {}, h('button', { class: 'list-row import-row', type: 'button', disabled: s.problem ? true : null, onclick: () => pick(s) },
    skyline(s.id, { className: 'import-sky' }),
    h('span', { class: 'import-row-text' }, h('strong', {}, s.name), h('span', { class: 'dim' }, s.problem || line), s.path ? h('span', { class: 'dim import-path' }, s.path) : null),
    s.unsupported.length ? badge(t('import.partly_supported'), 'warn') : s.problem ? null : icon('chevron-right', 16)));
}

function groups(sources, pick) {
  const by = new Map();
  for (const s of sources) by.set(s.launcher, [...(by.get(s.launcher) ?? []), s]);
  return [...by].map(([launcher, list]) => h('section', { class: 'stack' }, h('h3', {}, launcher, ' ', badge(String(list.length), '', { count: true })), h('ul', { class: 'list import-list' }, list.map((s) => sourceRow(s, pick)))));
}

// Which kinds of files to take. The numbers are live, and so is the disk check.
function previewStep(r, chosen, onChange) {
  const names = CATEGORY();
  const disk = h('div', { role: 'status' });
  const selected = () => r.categories.filter((c) => chosen.has(c.id));
  const size = () => selected().reduce((n, c) => n + c.bytes, 0);
  const fits = () => r.disk.free < 0 || r.disk.free >= size() + r.disk.margin;
  const draw = () => {
    const parts = [h('p', { class: 'dim' }, t('import.will_copy', { size: formatBytes(size()) }))];
    if (!fits()) parts.push(banner({ kind: 'danger', title: t('import.not_enough_space'), body: t('import.space_needed', { needed: formatBytes(size() + r.disk.margin), free: formatBytes(r.disk.free) }) }));
    disk.replaceChildren(...parts);
    onChange(selected().length > 0 && fits());
  };
  const rows = r.categories.map((c) => h('div', { class: 'row between import-cat' },
    checkbox({ name: `cat-${c.id}`, label: names[c.id] ?? c.id, checked: chosen.has(c.id), onChange: (on) => { on ? chosen.add(c.id) : chosen.delete(c.id); draw(); } }),
    h('span', { class: 'dim num' }, `${t('common.files', { count: c.files })} · ${formatBytes(c.bytes)}`)));
  const node = h('div', { class: 'stack-lg' },
    r.blocked ? banner({ kind: 'danger', title: t('import.cannot_import'), body: r.blocked }) : null,
    h('div', { class: 'stack' }, h('h3', {}, t('import.what_to_bring')), ...rows), disk,
    r.left_out.length ? h('div', { class: 'stack' }, h('h3', {}, t('import.stays_behind')), h('p', { class: 'dim' }, t('import.stays_behind_note')),
      h('p', { class: 'dim import-path' }, r.left_out.join(', '))) : null);
  draw();
  return node;
}

// What only a folder has: its Java, memory and window size, the Modrinth lookup, and moving instead of copying.
function extras(r, extra) {
  const size = r.width && r.height ? `${r.width} × ${r.height}` : t('import.window_default');
  const rows = [loaderSection(r, extra.choice), h('h3', {}, t('import.settings_carried')),
    h('dl', { class: 'kv' }, h('dt', {}, t('import.memory')), h('dd', {}, r.memory_stated ? formatMemory(r.memory_mb) : t('import.memory_default', { size: formatMemory(r.memory_mb) })),
      h('dt', {}, t('import.window')), h('dd', {}, size))];
  if (r.java.path) {
    rows.push(banner({ kind: r.java.ok ? 'warning' : 'info', title: t('import.own_java'), body: h('div', { class: 'stack' }, h('code', { class: 'risk-value' }, r.java.path), r.java.ok ? t('import.java_runs_with_your_rights') : t('import.java_refused', { reason: r.java.reason })) }));
    if (r.java.ok) rows.push(checkbox({ name: 'use-java', label: t('import.use_this_java'), checked: false, onChange: (on) => { extra.useJava = on; } }));
  }
  if (r.identify.mods) {
    rows.push(h('h3', {}, t('import.update_tracking')),
      checkbox({ name: 'identify', label: t('import.identify_mods', { count: r.identify.mods }), checked: false, onChange: (on) => { extra.identify = on; } }),
      h('p', { class: 'dim' }, t('import.identify_note', { host: r.identify.host })));
  }
  rows.push(h('h3', {}, t('import.copy_or_move')), h('p', { class: 'dim' }, t('import.copy_note')),
    checkbox({ name: 'move', label: t('import.move_instead'), checked: false, onChange: (on) => { extra.move = on; } }));
  return h('div', { class: 'stack' }, rows);
}

// Where the import stands. The steps are a real order, so they are numbered.
const STEPS = () => [t('import.track_source'), t('import.track_choose'), t('import.track_review'), t('import.track_copy')];
function track(n) {
  return h('ol', { class: 'import-track', 'aria-label': t('import.step', { n }) }, STEPS().map((label, i) => h('li', { class: i + 1 < n ? 'is-done' : i + 1 === n ? 'is-now' : '', 'aria-current': i + 1 === n ? 'step' : null },
    h('span', { class: 'import-dot', 'aria-hidden': 'true' }, i + 1 < n ? icon('check', 16) : String(i + 1)), h('span', {}, label))));
}

// source: open straight on that source's review (a layout's Import page lists the sources itself).
export function importWizard({ source = null } = {}) {
  return new Promise((resolve) => {
    const body = h('div', { class: 'import-wizard stack-lg' });
    const foot = h('div', { class: 'row import-foot' });
    let result = null;
    let reviewing = null;      // the source id whose review is still held
    let sources = source ? [source] : [];
    const dlg = openDialog({ title: t('import.title'), body, wide: true, actions: [foot] });
    dlg.el.addEventListener('close', () => {
      if (reviewing) api.discard_source_import(reviewing).catch(() => { /* already gone */ });
      resolve(result);
    });
    const show = (step, node, buttons, animate = true) => {
      const content = h('div', { class: 'stack-lg' }, step ? track(step) : null, node);
      if (animate) swapContent(body, content); else body.replaceChildren(content);
      foot.replaceChildren(...buttons);
      body.closest('.dialog-body')?.scrollTo(0, 0);
    };

    const pickFolder = async () => {
      try {
        const picked = await api.pick_import_folder();
        if (!picked) return;
        const fresh = picked.sources;
        if (fresh.length === 1 && !fresh[0].problem) { await preview(fresh[0]); return; }
        const seen = new Set(fresh.map((s) => s.id));
        sources = [...fresh, ...sources.filter((s) => !seen.has(s.id))];
        drawSources();
      } catch (e) { show(null, banner({ kind: 'danger', title: t('import.folder_not_usable'), body: e.message }), [btn(t('common.back'), drawSources)]); }
    };
    const fromZip = async () => { await dlg.close(); importInstanceZip(); };

    function drawSources() {
      const buttons = [btn(t('import.import_a_zip'), fromZip, 'ghost', 'upload'), h('span', { class: 'spacer' }), btn(t('import.choose_a_folder'), pickFolder, sources.length ? '' : 'primary', 'folder-open')];
      if (!sources.length) {
        show(null, emptyState({ flat: true, iconName: 'folder-open', title: t('import.nothing_found'), body: t('import.nothing_found_body') }), buttons);
        return;
      }
      show(1, h('div', { class: 'stack-lg' }, h('p', { class: 'dim' }, t('import.sources_intro')), ...groups(sources, preview)), buttons);
    }

    async function load() {
      show(null, skeletonLines(4), [], false);
      try {
        sources = (await api.list_import_sources()).sources;
        drawSources();
      } catch (e) {
        show(null, banner({ kind: 'danger', title: t('import.could_not_look'), body: e.message }), [btn(t('common.try_again'), load), h('span', { class: 'spacer' }), btn(t('import.choose_a_folder'), pickFolder, '', 'folder-open')]);
      }
    }

    async function preview(source) {
      show(2, skeletonLines(5), []);
      let r;
      try {
        r = await api.review_source_import(source.id);
      } catch (e) {
        show(null, banner({ kind: 'danger', title: t('import.cannot_import'), body: e.message }), [btn(t('common.back'), drawSources)]);
        return;
      }
      reviewing = source.id;
      const chosen = new Set(r.categories.filter((c) => c.on).map((c) => c.id));
      const next = btn(t('common.continue'), () => drawReview(r, chosen), 'primary');
      const node = previewStep(r, chosen, (ready) => { next.disabled = !ready || Boolean(r.blocked); });
      show(2, h('div', { class: 'stack-lg' }, h('h3', {}, source.name), node), [btn(t('common.back'), drawSources), h('span', { class: 'spacer' }), next]);
    }

    function drawReview(r, chosen) {
      const extra = { useJava: false, identify: false, move: false, choice: {} };
      const form = reviewForm(r, { extra: extras(r, extra), onChange: () => { go.disabled = !form.valid(); } });
      const go = btn(t('packreview.import'), () => {
        const a = form.answer();
        install(r, { name: a.name, mc_version: a.mc_version || extra.choice.mc, categories: [...chosen], confirmed: true, accept_programs: a.accept_programs, use_args: a.use_args,
          use_java: extra.useJava, identify: extra.identify, move: extra.move, prepare: true, loader: extra.choice.loader, loader_version: extra.choice.build }, chosen);
      }, 'primary');
      go.disabled = !form.valid();
      show(3, form.body, [btn(t('common.back'), () => { preview({ id: r.handle, name: r.name }); }), h('span', { class: 'spacer' }), go]);
    }

    async function install(r, options, chosen) {
      let made;
      try {
        made = await api.install_source_import(r.handle, options);
      } catch (e) {
        show(null, banner({ kind: 'danger', title: t('import.cannot_import'), body: e.message }), [btn(t('common.back'), () => drawReview(r, chosen))]);
        return;
      }
      reviewing = null;
      const { instance, task } = made;
      const bar = progressBar(0, t('import.progress'));
      const note = h('p', { class: 'dim', role: 'status' }, t('import.copying'));
      const off = store.select((s) => s.tasks[task.id], (now) => { if (now) { setProgress(bar, now.progress); note.textContent = now.message || note.textContent; } });
      show(4, h('div', { class: 'stack' }, h('h3', {}, instance.name), bar, note), [h('span', { class: 'spacer' }), btn(t('common.cancel'), () => api.cancel_task(task.id).catch(() => { /* it just finished */ }))]);
      const { state, error, result: info } = await waitTask(task.id);
      off();
      if (state === 'done') { result = instance; drawDone(instance, info); return; }
      const failed = state === 'error';
      show(null, banner({ kind: failed ? 'danger' : 'info', title: failed ? t('import.import_failed') : t('import.import_cancelled'), body: failed ? error : t('import.nothing_changed') }), [btn(t('import.back_to_sources'), load)]);
    }

    function drawDone(instance, info) {
      const lines = [t('import.copied', { count: info?.files ?? 0, size: formatBytes(info?.bytes ?? 0) })];
      lines.push(info?.prepared ? t('import.game_ready') : t('import.game_not_ready', { reason: info?.prepare_error || t('import.game_not_ready_unknown') }));
      if (info?.checked) lines.push(t('import.identified', { matched: info.identified, checked: info.checked }));
      if (info?.lookup_failed) lines.push(t('import.lookup_failed'));
      if (info?.moved) lines.push(t('import.moved', { count: info.moved }));
      if (info?.kept) lines.push(t('import.kept', { count: info.kept }));
      if (info?.missing) lines.push(t('import.missing', { count: info.missing }));
      const node = h('div', { class: 'stack' }, h('div', { class: 'import-done' }, h('span', { class: 'login-done', 'aria-hidden': 'true' }, icon('check', 24)), h('h3', {}, t('import.name_is_ready', { name: instance.name }))),
        h('ul', { class: 'stack import-result' }, lines.map((l) => h('li', { class: 'dim' }, l))), info?.prepared ? null : h('p', { class: 'dim' }, t('import.first_start_note')));
      show(null, node, [btn(t('import.import_another'), load), h('span', { class: 'spacer' }), btn(t('import.done'), () => dlg.close(), 'primary')]);
    }

    if (source) preview(source); else load();
  });
}
