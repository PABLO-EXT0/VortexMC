import { api } from '../api.js';
import { store } from '../store.js';
import { adopt } from '../theme.js';
import { h } from '../components/dom.js';
import { icon } from '../components/icons.js';
import { toast } from '../components/toast.js';
import { renderTheme } from './settings/theme.js';
import { renderLayout } from './settings/layout.js';
import { renderBackground } from './settings/background.js';
import { renderHome } from './settings/hero.js';
import { javaSection, downloadsSection } from './settings/java.js';
import { launcherSection } from './settings/launcher.js';
import { updatesSection } from './settings/updates.js';
import { trashSection } from './settings/storage.js';
import { setupSection } from './settings/setup.js';
import { t } from '../i18n.js';

const fail = (e) => toast.error(e.message || String(e));

function section(title, ...body) {
  return h('section', { class: 'card' }, h('h2', { class: 'section-title' }, title), ...body);
}

// A section that redraws itself after a change, keeping keyboard focus on the same control.
function live(title, render) {
  const body = h('div', { class: 'settings-body' });
  const redraw = () => {
    const key = document.activeElement?.dataset?.key;
    render(body, redraw);
    if (key) body.querySelector(`[data-key="${CSS.escape(key)}"]`)?.focus();
  };
  redraw();
  return { el: section(title, body), redraw };
}

function appearance() {
  const parts = [live(t('settings.theme'), renderTheme), live(t('settings.layout'), renderLayout), live(t('settings.background'), renderBackground), live(t('settings.home_and_startup'), renderHome)];
  const reset = async () => {
    try {
      adopt(await api.reset_appearance());
      parts.forEach((p) => p.redraw());
      toast.success(t('settings.appearance_reset'));
    } catch (e) { fail(e); }
  };
  return [...parts.map((p) => p.el),
    h('div', { class: 'row' }, h('button', { class: 'btn', type: 'button', onclick: reset }, t('settings.reset_appearance')))];
}

async function data() {
  const paths = await api.get_paths();
  const rows = ['data', 'logs', 'instances', 'themes'].map((key) => h('div', { class: 'row between' },
    h('div', {}, h('div', { class: 'dim' }, key), h('code', {}, paths[key])),
    h('button', { class: 'btn btn-sm', onclick: () => api.open_folder(key).catch(fail) }, t('common.open'))));
  return section(t('settings.data'), ...rows);
}

function diagnostics() {
  const log = h('pre', { class: 'log', hidden: true });
  const showLog = async () => {
    try {
      log.textContent = (await api.get_log_tail(200)).join('\n') || t('settings.empty');
      log.hidden = false;
      log.scrollTop = log.scrollHeight;
    } catch (e) { fail(e); }
  };
  return section(t('settings.diagnostics'),
    h('div', { class: 'row' },
      h('button', { class: 'btn', onclick: showLog }, t('settings.show_log')),
      h('button', { class: 'btn', onclick: () => api.start_demo_task(5).catch(fail) }, t('settings.run_5s_demo_task'))),
    log);
}

function securityLink() {
  return section(t('common.security_privacy'), h('p', { class: 'dim' }, t('settings.see_which_protections_are_active_what')),
    h('div', { class: 'row' }, h('a', { class: 'btn', href: '#/security' }, icon('shield-check'), t('settings.open_security_privacy'))));
}

function about() {
  const { info } = store.get();
  return section(t('settings.about'), h('dl', { class: 'kv' },
    h('dt', {}, t('common.version')), h('dd', {}, info.version),
    h('dt', {}, t('settings.platform')), h('dd', {}, info.platform),
    h('dt', {}, t('settings.python')), h('dd', {}, info.python)),
    h('div', { class: 'row' }, h('a', { class: 'btn btn-sm', href: '#/design' }, icon('palette'), t('settings.design_gallery'))));
}

export default async function mount(host, { query = {} } = {}) {
  host.append(...appearance(), launcherSection(), javaSection(), downloadsSection(), trashSection(), setupSection(), securityLink(), await data(), updatesSection(), diagnostics(), about());
  // Links from a notification or the Home page ("#/settings?focus=updates") land on that section.
  if (query.focus) setTimeout(() => document.getElementById(query.focus)?.scrollIntoView({ block: 'start' }), 450);
}
