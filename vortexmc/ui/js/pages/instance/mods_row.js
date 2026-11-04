// One row of the mod list. The mark on the right comes from the compatibility checker.
import { h } from '../../components/dom.js';
import { icon } from '../../components/icons.js';
import { toggle } from '../../components/controls.js';
import { badge, iconButton } from '../../components/ui.js';
import { SEV } from '../../components/health.js';

const SOURCE = { modrinth: 'Modrinth', curseforge: 'CurseForge', manual: 'Added by hand' };

export function modRow(m, { update, busy, onToggle, onVersions, onRemove, onUpdate }) {
  const sub = [m.version, m.file !== `${m.path.slice(5)}` ? m.file : '', formatSize(m.size)].filter(Boolean).join(' · ');
  return h('div', { class: `list-row mod-row${m.enabled ? '' : ' is-off'}`, dataset: { flip: m.path } },
    toggle({ name: `mod-${m.path}`, label: `${m.title} is ${m.enabled ? 'on' : 'off'}`, checked: m.enabled, disabled: busy, onChange: (on) => onToggle(m, on) }),
    h('div', { class: 'list-main' },
      h('span', { title: m.title }, m.title),
      h('span', { class: 'dim mod-sub', title: sub }, sub)),
    h('div', { class: 'mod-badges' },
      m.damaged ? badge('Damaged', 'bad') : m.level ? problemMark(m) : null,
      update ? h('button', { class: 'btn btn-sm', type: 'button', disabled: busy || null, title: `Update to ${update.version}`, onclick: () => onUpdate(m) }, icon('refresh-cw'), `Update to ${update.version}`) : null,
      m.role === 'dependency' ? badge('Dependency') : null,
      badge(SOURCE[m.source] ?? m.source, m.source === 'manual' ? '' : 'accent')),
    h('div', { class: 'mod-actions' },
      m.tracked ? iconButton({ icon: 'layers', label: `Change version of ${m.title}`, tip: true, disabled: busy, onclick: () => onVersions(m) }) : null,
      iconButton({ icon: 'trash-2', label: `Remove ${m.title}`, tip: true, disabled: busy, onclick: () => onRemove(m) })));
}

export function formatSize(bytes) {
  if (!bytes) return '';
  return bytes >= 1_048_576 ? `${(bytes / 1_048_576).toFixed(1)} MB` : `${Math.max(1, Math.round(bytes / 1024))} KB`;
}

// Worst severity for this mod; hovering shows what the checker found (the Issues panel has the fixes).
function problemMark(m) {
  const sev = SEV[m.level];
  const el = badge(sev.label, sev.kind, { dot: true });
  el.title = m.problems.map((p) => p.title).join('\n');
  el.setAttribute('aria-label', `${sev.label}: ${m.problems.map((p) => p.title).join('. ')}`);
  return el;
}
