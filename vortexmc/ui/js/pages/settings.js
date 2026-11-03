import { api } from '../api.js';
import { store } from '../store.js';
import { applyTheme } from '../theme.js';
import { h } from '../components/dom.js';
import { toast } from '../components/toast.js';

const THEMES = [['dark', 'Dark'], ['light', 'Light'], ['amoled', 'AMOLED']];
const fail = (e) => toast.error(e.message || String(e));

function section(title, ...body) {
  return h('section', { class: 'card' }, h('div', { class: 'section-title' }, title), ...body);
}

function appearance() {
  const select = h('select', { class: 'select', id: 'theme-select', onchange: async (e) => {
    try {
      const config = await api.set_config({ ui: { theme: e.target.value } });
      store.set({ config });
      applyTheme(config.ui);
    } catch (err) { fail(err); e.target.value = store.get().config.ui.theme; }
  } }, THEMES.map(([v, label]) => h('option', { value: v, selected: v === store.get().config.ui.theme }, label)));
  return section('Appearance',
    h('div', { class: 'field' }, h('label', { for: 'theme-select' }, 'Theme'), select),
    h('p', { class: 'dim' }, 'Accent color, layout, density and background options arrive in M1.'));
}

async function data() {
  const paths = await api.get_paths();
  const rows = ['data', 'logs', 'instances'].map((key) => h('div', { class: 'row between' },
    h('div', {}, h('div', { class: 'dim' }, key), h('code', {}, paths[key])),
    h('button', { class: 'btn btn-sm', onclick: () => api.open_folder(key).catch(fail) }, 'Open')));
  return section('Data', ...rows);
}

function diagnostics() {
  const log = h('pre', { class: 'log', hidden: true });
  const showLog = async () => {
    try {
      log.textContent = (await api.get_log_tail(200)).join('\n') || '(empty)';
      log.hidden = false;
      log.scrollTop = log.scrollHeight;
    } catch (e) { fail(e); }
  };
  return section('Diagnostics',
    h('div', { class: 'row' },
      h('button', { class: 'btn', onclick: showLog }, 'Show log'),
      h('button', { class: 'btn', onclick: () => api.start_demo_task(5).catch(fail) }, 'Run 5s demo task')),
    log);
}

function about() {
  const { info } = store.get();
  return section('About', h('dl', { class: 'kv' },
    h('dt', {}, 'Version'), h('dd', {}, info.version),
    h('dt', {}, 'Platform'), h('dd', {}, info.platform),
    h('dt', {}, 'Python'), h('dd', {}, info.python)));
}

export default async function mount(host) {
  host.append(appearance(), await data(), diagnostics(), about());
}
