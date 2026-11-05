// A Horizon instance: which build it plays, and its Horizon mods.
import { api } from '../../api.js';
import { h } from '../../components/dom.js';
import { icon } from '../../components/icons.js';
import { field, select } from '../../components/controls.js';
import { toast } from '../../components/toast.js';
import { t } from '../../i18n.js';

export function horizonCard(instance) {
  const fail = (e) => toast.error(e.message || String(e));
  const buildHost = h('div', {});
  const mods = h('p', { class: 'dim' });
  const el = h('section', { class: 'card' }, h('h2', { class: 'section-title' }, t('common.horizon')),
    h('div', { class: 'settings-body' }, field(t('instance_horizon.build'), buildHost, t('instance_horizon.a_build_must_be_prepared_before'))),
    mods,
    h('div', { class: 'row' }, h('a', { class: 'btn', href: '#/horizon' }, t('instance_horizon.horizon_setup')),
      h('button', { class: 'btn', type: 'button', onclick: () => api.open_horizon_mods(instance.id).catch(fail) }, icon('folder'), t('instance_horizon.open_mods_folder'))));
  const load = async () => {
    try {
      const [status, found] = await Promise.all([api.horizon_status(), api.horizon_mods(instance.id)]);
      const options = [['', t('instance_horizon.newest_installed')], ...status.builds.map((b) => [b.id, b.prepared ? b.title : t('instance_horizon.not_prepared', { title: b.title })])];
      buildHost.replaceChildren(status.builds.length
        ? select({ name: 'horizon-build', label: t('instance_horizon.horizon_build'), options, value: instance.horizon_build ?? '', onChange: (v) => api.update_instance(instance.id, { horizon_build: v }).catch(fail) })
        : h('span', { class: 'dim' }, t('instance_horizon.not_installed_yet')));
      mods.textContent = found.length ? t('instance_horizon.mods_here_join', { join: found.join(', ') }) : t('instance_horizon.no_horizon_mods_in_this_instance');
    } catch (e) { fail(e); }
  };
  load();
  return el;
}
