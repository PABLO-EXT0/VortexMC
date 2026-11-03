// A Horizon instance: which build it plays, and its Horizon mods.
import { api } from '../../api.js';
import { h } from '../../components/dom.js';
import { icon } from '../../components/icons.js';
import { field, select } from '../../components/controls.js';
import { toast } from '../../components/toast.js';

export function horizonCard(instance) {
  const fail = (e) => toast.error(e.message || String(e));
  const buildHost = h('div', {});
  const mods = h('p', { class: 'dim' });
  const el = h('section', { class: 'card' }, h('h2', { class: 'section-title' }, 'Horizon'),
    h('div', { class: 'settings-body' }, field('Build', buildHost, 'A build must be prepared before it can start.')),
    mods,
    h('div', { class: 'row' }, h('a', { class: 'btn', href: '#/horizon' }, 'Horizon setup'),
      h('button', { class: 'btn', type: 'button', onclick: () => api.open_horizon_mods(instance.id).catch(fail) }, icon('folder'), 'Open mods folder')));
  const load = async () => {
    try {
      const [status, found] = await Promise.all([api.horizon_status(), api.horizon_mods(instance.id)]);
      const options = [['', 'Newest installed'], ...status.builds.map((b) => [b.id, `${b.title}${b.prepared ? '' : ' (not prepared)'}`])];
      buildHost.replaceChildren(status.builds.length
        ? select({ name: 'horizon-build', label: 'Horizon build', options, value: instance.horizon_build ?? '', onChange: (v) => api.update_instance(instance.id, { horizon_build: v }).catch(fail) })
        : h('span', { class: 'dim' }, 'Not installed yet'));
      mods.textContent = found.length ? `Mods here: ${found.join(', ')}` : 'No Horizon mods in this instance.';
    } catch (e) { fail(e); }
  };
  load();
  return el;
}
