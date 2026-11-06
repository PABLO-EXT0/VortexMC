// The Transfer sheet's sections, drawn from a plan the backend built. Pure builders: state lives in transfer_sheet.js.
import { h } from './dom.js';
import { icon } from './icons.js';
import { badge, banner } from './ui.js';
import { checkbox, segmented } from './controls.js';
import { formatBytes } from './format.js';
import { flagBadges, worldRow } from './world_row.js';
import { t } from '../i18n.js';

const LOADERS = { fabric: 'Fabric', quilt: 'Quilt', forge: 'Forge', neoforge: 'NeoForge' };   // i18n-ok: product names
export const loaderName = (id) => LOADERS[id] ?? '';
const BLOCK = { source_running: 'transfer.block_source_running', target_running: 'transfer.block_target_running', world_open: 'transfer.block_world_open',
  links: 'transfer.block_links', unreadable: 'transfer.block_unreadable', no_space: 'transfer.block_no_space', horizon_newer: 'transfer.block_horizon_newer' };
export const blockText = (b, names = {}) => t(BLOCK[b.code] ?? 'transfer.block_other', { world: b.world ?? '', name: names[b.instance_id] ?? '' });

function section(title, ...body) {
  return h('section', { class: 'xfer-section stack' }, h('h3', { class: 'section-title xfer-title' }, title), ...body);
}

// Worst mark of one world across the chosen targets, so the checklist shows the one thing to look at.
function worldMarks(plan, folder) {
  const all = plan?.targets.flatMap((tg) => tg.worlds[folder]?.flags ?? []) ?? [];
  const seen = new Set();
  return all.filter((f) => !seen.has(f.code) && seen.add(f.code));
}

export function worldsSection({ worlds, sel, plan, onToggle, onDragStart }) {
  const byFolder = Object.fromEntries((plan?.worlds ?? []).map((w) => [w.folder, w]));
  const rows = worlds.map((w) => {
    const p = byFolder[w.folder];
    const conflict = plan?.targets.some((tg) => tg.worlds[w.folder]?.conflict);
    const box = checkbox({ name: `xw-${w.folder}`, label: t('transfer.include_title', { title: w.title }), checked: sel.has(w.folder), onChange: (on) => onToggle(w.folder, on) });
    box.classList.add('xfer-check');
    return worldRow(w, { lead: box, selected: sel.has(w.folder), flip: `xw-${w.folder}`, draggable: 'true',
      ondragstart: (e) => onDragStart(e, w), cls: 'xfer-world',
      tail: [h('div', { class: 'xfer-marks' }, sel.has(w.folder) ? flagBadges(worldMarks(plan, w.folder)) : [],
        conflict && sel.has(w.folder) ? badge(t('transfer.name_taken'), 'warn') : null,
        p?.problem === 'links' ? badge(t('transfer.has_links'), 'bad') : null,
        p?.problem === 'open' ? badge(t('transfer.open_in_game'), 'bad') : null)] });
  });
  return section(t('transfer.worlds'), h('div', { class: 'list xfer-list', role: 'group', 'aria-label': t('transfer.worlds') }, rows));
}

export function modeSection({ mode, onMode }) {
  return section(t('transfer.mode'), segmented({ name: 'xfer-mode', label: t('transfer.mode'), value: mode, onChange: onMode,
    options: [['copy', t('transfer.copy'), 'copy'], ['move', t('transfer.move'), 'folder-open']] }),
  h('p', { class: 'dim t-small' }, mode === 'copy' ? t('transfer.copy_hint') : t('transfer.move_hint')));
}

export function targetsSection({ targets, tgt, mode, plan, onPick, onDrop }) {
  const byId = Object.fromEntries((plan?.targets ?? []).map((tg) => [tg.id, tg]));
  const rows = targets.map((inst) => {
    const p = byId[inst.id];
    const chosen = tgt.has(inst.id);
    const label = t('transfer.target_label', { name: inst.name });
    const input = h('input', { type: mode === 'copy' ? 'checkbox' : 'radio', name: 'xfer-target', checked: chosen, 'aria-label': label,
      onchange: (e) => onPick(inst.id, e.target.checked) });
    const pick = h('label', { class: 'check xfer-check' }, input, h('span', { class: 'check-box', 'aria-hidden': 'true' }, mode === 'copy' ? icon('check') : null), h('span', { class: 'sr-only' }, label));
    const facts = [inst.type === 'horizon' ? t('transfer.horizon_engine') : '', t('instance_worlds.minecraft_version', { version: inst.mc_version }), loaderName(inst.loader)].filter(Boolean).join(' · ');
    const row = h('div', { class: 'list-row xfer-target', 'aria-selected': chosen ? 'true' : null, dataset: { flip: `xt-${inst.id}`, target: inst.id },
      ondragover: (e) => { e.preventDefault(); row.classList.add('drop-target'); },
      ondragleave: () => row.classList.remove('drop-target'),
      ondrop: (e) => { e.preventDefault(); row.classList.remove('drop-target'); onDrop(e, inst.id); } },
    pick, h('div', { class: 'list-main' }, h('span', {}, inst.name), h('span', { class: 'dim world-meta' }, facts)),
    chosen && p ? h('div', { class: 'xfer-marks' }, (p.blocked ?? []).map((code) => badge(blockText({ code }, { [inst.id]: inst.name }), 'bad')),
      p.enough !== false && p.need ? badge(t('transfer.free_space', { free: formatBytes(p.free) }), '') : null) : null);
    return row;
  });
  return section(mode === 'copy' ? t('transfer.copy_to') : t('transfer.move_to'), h('div', { class: 'list xfer-list', role: 'group', 'aria-label': t('transfer.targets') },
    rows.length ? rows : h('p', { class: 'dim' }, t('transfer.no_other_instances'))));
}

export function optionsSection({ plan, conflict, backupFirst, risk, onConflict, onBackup, onRisk }) {
  if (!plan) return null;
  const all = plan.targets.flatMap((tg) => Object.values(tg.worlds));
  const out = [];
  if (all.some((r) => r.conflict)) {
    out.push(h('div', { class: 'stack' }, h('p', { class: 'dim' }, t('transfer.conflict_hint')),
      segmented({ name: 'xfer-conflict', label: t('transfer.when_the_name_exists'), value: conflict, onChange: onConflict,
        options: [['rename', t('transfer.rename')], ['replace', t('transfer.replace')], ['skip', t('transfer.skip')]] }),
      conflict === 'replace' ? checkbox({ name: 'xfer-backup', label: t('transfer.back_up_first'), hint: t('transfer.back_up_first_hint'), checked: backupFirst, onChange: onBackup }) : null));
  }
  const codes = new Set(all.flatMap((r) => r.flags.map((f) => f.code)));
  const levels = new Set(all.flatMap((r) => r.flags.map((f) => f.level)));
  if (codes.has('newer')) {
    out.push(banner({ kind: 'danger', title: t('transfer.red_title'), body: t('transfer.red_body') }),
      checkbox({ name: 'xfer-risk', label: t('transfer.transfer_anyway'), checked: risk, onChange: onRisk }));
  }
  if (levels.has('amber')) out.push(banner({ kind: 'warning', title: t('transfer.amber_title'), body: t('transfer.amber_body') }));
  if (codes.has('modded')) out.push(banner({ kind: 'info', title: t('transfer.blue_title'), body: t('transfer.blue_body') }));
  if (codes.has('horizon_mods')) out.push(banner({ kind: 'info', title: t('transfer.horizon_mods_title'), body: t('transfer.horizon_mods_body') }));
  return out.length ? section(t('transfer.check_before'), ...out) : null;
}

export function summaryLine(plan, names) {
  if (!plan) return h('p', { class: 'dim', role: 'status' }, t('transfer.pick_worlds_and_targets'));
  const { blocked } = plan;
  return h('div', { class: 'stack', role: 'status' },
    h('p', { class: 'dim' }, t('transfer.summary', { count: plan.worlds.length, size: formatBytes(plan.total), targets: plan.targets.length })),
    blocked.length ? banner({ kind: 'danger', title: t('transfer.cannot_start'), body: [...new Set(blocked.map((b) => blockText(b, names)))].join(' ') }) : null);
}

export function resultView(res, names) {
  const line = (r, text) => h('li', {}, text ?? t('transfer.result_line', { title: r.title, target: r.target_name || names[r.target_id] || '' }));
  return h('div', { class: 'stack', role: 'status' },
    h('p', {}, t('transfer.result_summary', { done: res.done.length, skipped: res.skipped.length, failed: res.failed.length })),
    res.done.length ? h('ul', { class: 'xfer-result' }, res.done.map((r) => line(r, r.name !== r.folder ? t('transfer.result_line_renamed', { title: r.title, target: r.target_name, name: r.name }) : null))) : null,
    res.skipped.length ? h('div', {}, h('p', { class: 'dim' }, t('transfer.skipped_because_the_name_exists')), h('ul', { class: 'xfer-result' }, res.skipped.map((r) => line(r)))) : null,
    res.failed.length ? banner({ kind: 'danger', title: t('transfer.some_failed'), body: res.failed.map((r) => t('transfer.failed_line', { title: r.title, error: r.error })).join(' ') }) : null);
}
