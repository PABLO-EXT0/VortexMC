// Settings > Java and Downloads.
import { api } from '../../api.js';
import { store } from '../../store.js';
import { adopt } from '../../theme.js';
import { h } from '../../components/dom.js';
import { field, select, slider } from '../../components/controls.js';
import { toast } from '../../components/toast.js';
import { t as tr } from '../../i18n.js';

const fail = (e) => toast.error(e.message || String(e));
const MAJORS = [25, 21, 17, 16, 8];

export function javaSection() {
  const list = h('div', { class: 'stack' }, h('div', { class: 'skeleton dialog-sk' }));
  let major = String(MAJORS[0]);

  const load = async () => {
    try {
      const found = await api.list_java();
      const rows = found.map((j) => h('div', { class: 'row between account-row' },
        h('div', { class: 'java-row' }, h('strong', {}, tr('settings_java.java_major', { major: j.major })), ' ', h('span', { class: 'badge' }, j.managed ? tr('settings_java.installed_here') : tr('settings_java.system')),
          h('div', { class: 'dim' }, `${j.version} · ${j.arch}${j.vendor ? ` · ${j.vendor}` : ''}`), h('code', { class: 'java-path' }, j.path)),
        j.managed ? h('button', { class: 'btn btn-sm btn-ghost', type: 'button', onclick: () => api.remove_java(j.id).then(load, fail) }, tr('common.remove')) : null));
      if (rows.length) list.replaceChildren(...rows);
      else list.replaceChildren(h('p', { class: 'dim' }, tr('settings_java.no_java_found_the_right_one')));
    } catch (e) {
      list.replaceChildren(h('p', { class: 'badge-bad' }, e.message));
    }
  };
  const off = store.select((s) => Object.values(s.tasks).filter((t) => t.name.startsWith('Installing Java') && t.finished).length,   // i18n-ok: backend task name, not shown
    () => { if (list.isConnected) load(); else off(); });

  const install = () => api.install_java(Number(major)).catch(fail);
  load();
  return h('section', { class: 'card' }, h('h2', { class: 'section-title' }, tr('settings_java.java')),
    h('p', { class: 'dim' }, tr('settings_java.each_minecraft_version_asks_for_one')),
    list,
    h('div', { class: 'row' },
      select({ name: 'java-major', label: tr('settings_java.java_version'), options: MAJORS.map((m) => [String(m), tr('settings_java.java_m', { m })]), value: major, onChange: (v) => { major = v; } }),
      h('button', { class: 'btn', type: 'button', onclick: install }, tr('common.install'))));
}

export function downloadsSection() {
  const parallel = store.get().config.downloads.max_parallel;
  const save = (n) => api.set_config({ downloads: { max_parallel: n } }).then(adopt, fail);
  return h('section', { class: 'card' }, h('h2', { class: 'section-title' }, tr('common.downloads')),
    h('div', { class: 'settings-body' },
      field(tr('settings_java.parallel_downloads'), slider({ name: 'parallel', label: tr('settings_java.parallel_downloads'), min: 1, max: 32, value: parallel, onCommit: save }), tr('settings_java.lower_this_on_a_slow_connection')),
      field(tr('settings_java.after_a_restart'), select({ name: 'resume', label: tr('settings_java.unfinished_downloads'), value: store.get().config.downloads.resume,
        options: [['ask', tr('settings_java.ask_me')], ['auto', tr('settings_java.resume_by_themselves')], ['off', tr('settings_java.leave_them_listed')]],
        onChange: (v) => api.set_config({ downloads: { resume: v } }).then(adopt, fail) }),
      tr('settings_java.downloads_that_stopped_restart_crash_lost'))));
}
