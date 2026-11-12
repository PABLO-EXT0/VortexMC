// Settings > About and the folder list: read-only facts and two small tools.
import { api } from '../../api.js';
import { store } from '../../store.js';
import { h } from '../../components/dom.js';
import { button } from '../../components/ui.js';
import { skeletonRows, inlineError } from '../../components/states.js';
import { toast } from '../../components/toast.js';
import { t } from '../../i18n.js';

const fail = (e) => toast.error(e.message || String(e));
const group = (title, ...body) => h('section', { class: 'card' }, h('h2', { class: 'section-title' }, title), ...body);

export function dataSection() {
  const list = h('div', { class: 'list' }, skeletonRows(4));
  const load = async () => {
    try {
      const paths = await api.get_paths();
      list.replaceChildren(...['data', 'logs', 'instances', 'themes'].map((key) => h('div', { class: 'list-row' },
        h('div', { class: 'list-main' }, h('span', {}, key), h('code', { class: 'dim set-path' }, paths[key])),
        button({ label: t('common.open'), size: 'sm', onclick: () => api.open_folder(key).catch(fail) }))));
    } catch (e) { list.replaceChildren(inlineError(e, load)); }
  };
  load();
  return group(t('settings.data'), list);
}

export function diagnosticsSection() {
  const log = h('pre', { class: 'log', hidden: true });
  const showLog = async () => {
    try {
      log.textContent = (await api.get_log_tail(200)).join('\n') || t('settings.empty');
      log.hidden = false;
      log.scrollTop = log.scrollHeight;
    } catch (e) { fail(e); }
  };
  return group(t('settings.diagnostics'), h('div', { class: 'row' },
    button({ label: t('settings.show_log'), onclick: showLog }),
    button({ label: t('settings.run_5s_demo_task'), variant: 'ghost', onclick: () => api.start_demo_task(5).catch(fail) })), log);
}

export function aboutSection() {
  const { info } = store.get();
  return group(t('settings.about'), h('dl', { class: 'kv' },
    h('dt', {}, t('common.version')), h('dd', {}, info.version),
    h('dt', {}, t('settings.platform')), h('dd', {}, info.platform),
    h('dt', {}, t('settings.python')), h('dd', {}, info.python)),
    h('div', {}, button({ label: t('settings.design_gallery'), icon: 'palette', size: 'sm', href: '#/design' }), ' ', button({ label: t('lab.title'), icon: 'palette', size: 'sm', href: '#/themelab' })));
}
