// Gallery: a result card and its action in every state, version rows' marks, and the Downloads panel's rows. Inert samples.
import { h } from '../../components/dom.js';
import { contentCard } from '../../components/contentcard.js';
import { glyph } from '../../components/glyph.js';
import { icon } from '../../components/icons.js';
import { button, setButtonState } from '../../components/ui.js';
import { emptyState } from '../../components/states.js';
import { makeRow, updateRow } from '../../components/task_row.js';
import { t } from '../../i18n.js';

const section = (title, ...body) => h('section', { class: 'card stack' }, h('h2', { class: 'section-title' }, title), body);
const HIT = { source: 'modrinth', id: 'gx-lumen', title: t('gx_content.sample_title'), author: 'mira', downloads: 1200000, summary: t('gx_content.sample_summary'), updated: '2026-10-12T10:00:00Z' };
const NOW = 1793900000;

const installBtn = (fn) => { const b = button({ label: t('common.install'), size: 'sm', class: 'btn btn-sm content-install' }); fn?.(b); return b; };
const STATES = [
  [{}, installBtn()],
  [{}, installBtn((b) => setButtonState(b, { progress: 0.62 }))],
  [{}, h('span', { class: 'content-installed' }, icon('check'), t('common.installed'))],
  [{ compatible: false }, installBtn((b) => { b.disabled = true; })],
  [{ manual: true, source: 'curseforge', id: 'gx-cf' }, button({ label: t('discover.open_on_curseforge'), icon: 'external-link', size: 'sm' })],
];
const TASKS = [
  { id: 'a', name: t('gx_content.task_running'), state: 'running', progress: 0.42, cancellable: true, message: 'Libraries: 18/40 files · 3.2 MB/s · 12s left', started: NOW },
  { id: 'b', name: t('gx_content.task_waiting'), state: 'running', progress: null, cancellable: true, message: t('gx_content.task_waiting_step'), started: NOW },
  { id: 'c', name: t('gx_content.task_done'), state: 'done', progress: 1, started: NOW, finished: NOW },
  { id: 'd', name: t('gx_content.task_failed'), state: 'error', error: t('gx_content.task_error'), started: NOW, finished: NOW },
];

function taskRow(task) {
  const row = makeRow(task, { onDismiss: () => {} });
  updateRow(row, task);
  return row.el;
}

export default function () {
  return [
    section(t('gx_content.cards'), h('div', { class: 'content-grid', inert: true }, STATES.map(([extra, action]) => contentCard({ ...HIT, ...extra }, { actions: [action] })),
      h('div', { class: 'skeleton sk-content' }))),
    section(t('gx_content.glyphs'), h('div', { class: 'gx-glyphs' }, ['lumen', 'gearbox', 'caves', 'tidy', 'maps', 'hearth'].map((id) => h('span', { class: 'content-icon' }, glyph(id))))),
    section(t('gx_content.downloads'), h('div', { class: 'task-list', inert: true }, TASKS.map(taskRow)),
      emptyState({ flat: true, iconName: 'download', title: t('tasks.no_downloads'), body: t('tasks.installs_and_updates_you_start_show') })),
  ];
}
