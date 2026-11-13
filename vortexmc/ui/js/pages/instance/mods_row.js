// One row of the mod list. The mark on the right comes from the compatibility checker.
import { h } from '../../components/dom.js';
import { formatBytes } from '../../components/format.js';
import { icon } from '../../components/icons.js';
import { toggle } from '../../components/controls.js';
import { badge, iconButton } from '../../components/ui.js';
import { SEV } from '../../components/health.js';
import { projectIcon } from '../../components/contentcard.js';
import { t } from '../../i18n.js';

const SOURCE = { modrinth: t('common.modrinth'), curseforge: t('common.curseforge'), manual: t('instance_mods_row.added_by_hand') };

export function modRow(m, { update, busy, onToggle, onVersions, onRemove, onUpdate }) {
  const sub = [SOURCE[m.source] ?? m.source, m.version, m.file !== `${m.path.slice(5)}` ? m.file : '', (m.size ? formatBytes(m.size) : '')].filter(Boolean).join(' · ');
  return h('div', { class: `list-row mod-row${m.enabled ? '' : ' is-off'}`, dataset: { flip: m.path } },
    toggle({ name: `mod-${m.path}`, label: `${m.title} is ${m.enabled ? 'on' : 'off'}`, checked: m.enabled, disabled: busy, onChange: (on) => onToggle(m, on) }),
    projectIcon({ source: m.source, id: m.project_id || m.path, title: m.title, icon: m.icon }, 'plan-icon'),
    h('div', { class: 'list-main' },
      h('span', { title: m.title }, m.title),
      h('span', { class: 'dim mod-sub', title: sub }, sub)),
    h('div', { class: 'mod-badges' },
      m.damaged ? badge(t('instance_mods_row.damaged'), 'bad') : m.level ? problemMark(m) : null,
      update ? h('button', { class: 'btn btn-sm', type: 'button', disabled: busy || null, title: t('instance_mods_row.update_to_version', { version: update.version }), onclick: () => onUpdate(m) }, icon('refresh-cw'), t('instance_mods_row.update_to_version', { version: update.version })) : null,
      m.role === 'dependency' ? badge(t('instance_mods_row.dependency')) : null,
      provenanceBadge(m.prov, { quiet: true })),
    h('div', { class: 'mod-actions' },
      m.tracked ? iconButton({ icon: 'layers', label: t('instance_mods_row.change_version_of_title', { title: m.title }), tip: true, disabled: busy, onclick: () => onVersions(m) }) : null,
      iconButton({ icon: 'trash-2', label: t('instance_mods_row.remove_title', { title: m.title }), tip: true, disabled: busy, onclick: () => onRemove(m) })));
}

// Worst severity for this mod; hovering shows what the checker found (the Issues panel has the fixes).
function problemMark(m) {
  const sev = SEV[m.level];
  const el = badge(sev.label, sev.kind, { dot: true });
  el.title = m.problems.map((p) => p.title).join('\n');
  el.setAttribute('aria-label', `${sev.label}: ${m.problems.map((p) => p.title).join('. ')}`);
  return el;
}

// Where the file came from and whether it still matches what was checked when it was installed. Files from outside
// Modrinth and CurseForge get a plain warning; the reason is in the tooltip.
const PROV = {
  verified: [t('instance_mods_row.hash_verified'), 'ok', 'circle-check'],
  modified: [t('instance_mods_row.modified_since_install'), 'warn', 'triangle-alert'],
  unverified: [t('instance_mods_row.no_hash_to_check'), '', 'info'],
  manual: [t('instance_mods_row.not_from_modrinth_or_curseforge'), 'warn', 'triangle-alert'],
};
// quiet: a good result is only a mark. On a long list the words belong to what needs reading.
export function provenanceBadge(prov, { quiet = false } = {}) {
  const spec = PROV[prov?.state];
  if (!spec) return null;
  if (quiet && prov.state === 'verified') {
    const mark = h('span', { class: 'mod-verified', role: 'img', title: prov.reason || spec[0], 'aria-label': `${spec[0]}. ${prov.reason ?? ''}` }, icon(spec[2], 16));
    return mark;
  }
  const el = h('span', { class: `badge${spec[1] ? ` badge-${spec[1]}` : ''}` }, icon(spec[2], 16), h('span', {}, spec[0]));
  el.title = prov.reason ?? '';
  el.setAttribute('aria-label', `${spec[0]}. ${prov.reason ?? ''}`);
  return el;
}
