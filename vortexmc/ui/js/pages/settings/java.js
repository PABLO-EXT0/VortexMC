// Settings > Java and Downloads.
import { api } from '../../api.js';
import { store } from '../../store.js';
import { adopt } from '../../theme.js';
import { h } from '../../components/dom.js';
import { field, select, slider } from '../../components/controls.js';
import { toast } from '../../components/toast.js';

const fail = (e) => toast.error(e.message || String(e));
const MAJORS = [25, 21, 17, 16, 8];

export function javaSection() {
  const list = h('div', { class: 'stack' }, h('div', { class: 'skeleton dialog-sk' }));
  let major = String(MAJORS[0]);

  const load = async () => {
    try {
      const found = await api.list_java();
      const rows = found.map((j) => h('div', { class: 'row between account-row' },
        h('div', { class: 'java-row' }, h('strong', {}, `Java ${j.major}`), ' ', h('span', { class: 'badge' }, j.managed ? 'Installed here' : 'System'),
          h('div', { class: 'dim' }, `${j.version} · ${j.arch}${j.vendor ? ` · ${j.vendor}` : ''}`), h('code', { class: 'java-path' }, j.path)),
        j.managed ? h('button', { class: 'btn btn-sm btn-ghost', type: 'button', onclick: () => api.remove_java(j.id).then(load, fail) }, 'Remove') : null));
      if (rows.length) list.replaceChildren(...rows);
      else list.replaceChildren(h('p', { class: 'dim' }, 'No Java found. The right one is installed automatically on first launch.'));
    } catch (e) {
      list.replaceChildren(h('p', { class: 'badge-bad' }, e.message));
    }
  };
  const off = store.select((s) => Object.values(s.tasks).filter((t) => t.name.startsWith('Installing Java') && t.finished).length,
    () => { if (list.isConnected) load(); else off(); });

  const install = () => api.install_java(Number(major)).catch(fail);
  load();
  return h('section', { class: 'card' }, h('h2', { class: 'section-title' }, 'Java'),
    h('p', { class: 'dim' }, 'Each Minecraft version asks for one Java version. VortexMC picks it, or installs Eclipse Temurin when it is missing.'),
    list,
    h('div', { class: 'row' },
      select({ name: 'java-major', label: 'Java version', options: MAJORS.map((m) => [String(m), `Java ${m}`]), value: major, onChange: (v) => { major = v; } }),
      h('button', { class: 'btn', type: 'button', onclick: install }, 'Install')));
}

export function downloadsSection() {
  const parallel = store.get().config.downloads.max_parallel;
  const save = (n) => api.set_config({ downloads: { max_parallel: n } }).then(adopt, fail);
  return h('section', { class: 'card' }, h('h2', { class: 'section-title' }, 'Downloads'),
    h('div', { class: 'settings-body' },
      field('Parallel downloads', slider({ name: 'parallel', label: 'Parallel downloads', min: 1, max: 32, value: parallel, onCommit: save }), 'Lower this on a slow connection.'),
      field('After a restart', select({ name: 'resume', label: 'Unfinished downloads', value: store.get().config.downloads.resume,
        options: [['ask', 'Ask me'], ['auto', 'Resume by themselves'], ['off', 'Leave them listed']],
        onChange: (v) => api.set_config({ downloads: { resume: v } }).then(adopt, fail) }),
      'Downloads that stopped (restart, crash, lost connection) continue from where they stopped and are checked before use.')));
}
