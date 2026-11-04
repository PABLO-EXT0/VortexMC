// One row of the mod list and the problem banners above it.
import { h } from '../../components/dom.js';
import { icon } from '../../components/icons.js';
import { toggle } from '../../components/controls.js';
import { badge, banner, iconButton } from '../../components/ui.js';

const SOURCE = { modrinth: 'Modrinth', curseforge: 'CurseForge', manual: 'Added by hand' };
const LEVEL = { error: ['Will not load', 'bad'], warning: ['Duplicate', 'warn'], tip: ['Tip', 'info'] };

export function modRow(m, { update, busy, onToggle, onVersions, onRemove, onUpdate }) {
  const sub = [m.version, m.file !== `${m.path.slice(5)}` ? m.file : '', formatSize(m.size)].filter(Boolean).join(' · ');
  return h('div', { class: `list-row mod-row${m.enabled ? '' : ' is-off'}`, dataset: { flip: m.path } },
    toggle({ name: `mod-${m.path}`, label: `${m.title} is ${m.enabled ? 'on' : 'off'}`, checked: m.enabled, disabled: busy, onChange: (on) => onToggle(m, on) }),
    h('div', { class: 'list-main' },
      h('span', { title: m.title }, m.title),
      h('span', { class: 'dim mod-sub', title: sub }, sub)),
    h('div', { class: 'mod-badges' },
      m.damaged ? badge('Damaged', 'bad') : m.level ? badge(LEVEL[m.level][0], LEVEL[m.level][1]) : null,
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

// One banner per problem: what is wrong, how sure we are, and the one-click fix.
export function issueBanner(issue, { instanceId, busy, onFix }) {
  const fixes = { disable: ['Turn off', 'eye-off'], enable: ['Turn on', 'eye'], remove: ['Remove', 'trash-2'] };
  const fix = issue.fix;
  const action = !fix ? [] : fix.type === 'find'
    ? [h('a', { class: 'btn btn-sm', href: `#/discover?instance=${encodeURIComponent(instanceId)}&q=${encodeURIComponent(fix.query)}` }, icon('search'), 'Search Discover')]
    : [h('button', { class: 'btn btn-sm', type: 'button', disabled: busy || null, onclick: () => onFix(issue) }, icon(fixes[fix.type][1]), fixes[fix.type][0])];
  return banner({ kind: issue.level === 'error' ? 'danger' : issue.level === 'warning' ? 'warning' : 'info',
    title: issue.message, body: issue.basis === 'declared' ? 'Declared by the mod itself.' : 'Found by a heuristic check.', actions: action });
}
