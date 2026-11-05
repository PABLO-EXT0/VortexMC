// A Horizon instance's channel: which build it plays, updates, and the way across to the other channel.
import { api } from '../../api.js';
import { h } from '../../components/dom.js';
import { icon } from '../../components/icons.js';
import { channelBadge } from '../../components/channel.js';
import { field, toggle } from '../../components/controls.js';
import { listbox } from '../../components/listbox.js';
import { toast } from '../../components/toast.js';
import { waitTask } from '../../components/waittask.js';
import { t } from '../../i18n.js';
import { convertInstance, convertLabel } from './horizon_convert.js';

export function horizonCard(instance) {
  const fail = (e) => toast.error(e.message || String(e));
  const nightly = instance.horizon_channel !== 'native';
  const buildHost = h('div', {}, h('div', { class: 'skeleton dialog-sk' }));
  const updateHost = h('div', { class: 'channel-update', role: 'status' });
  const mods = h('p', { class: 'dim' });

  const drawBuilds = (view) => {
    const channel = view.channel;
    const badge = channelBadge(channel);
    const options = view.options.map((o) => ({ value: o.value, label: o.label, badge: channelBadge(channel), disabled: !o.prepared,
      meta: [o.version, o.commit, o.prepared ? '' : t('channel.not_prepared')].filter(Boolean).join(' · ') }));
    if (!view.options.length) { buildHost.replaceChildren(h('span', { class: 'dim' }, t('channel.no_builds'))); return; }
    buildHost.replaceChildren(listbox({ name: 'horizon-build', label: t('instance_horizon.horizon_build'), value: view.value, onChange: (v) => api.update_instance(instance.id, { horizon_build: v }).then(() => load(), fail),
      groups: [{ label: t(channel === 'native' ? 'channel.native_group' : 'channel.nightly_group'), badge, options: [{ value: '', label: t('channel.newest'), meta: view.newest ? t('channel.newest_is', { title: view.newest }) : '', badge: channelBadge(channel) }, ...options] }] }));
  };
  const runUpdate = async (button) => {
    button.disabled = true;
    try {
      const task = await api.horizon_update_instance(instance.id);
      const end = await waitTask(task.id);
      if (end.state === 'done') toast.success(t('channel.updated')); else if (end.state === 'error') toast.error(end.error);
    } catch (e) { fail(e); }
    load(true);
  };
  const drawUpdate = (s) => {
    const update = h('button', { class: 'btn btn-primary btn-sm', type: 'button', onclick: (e) => runUpdate(e.currentTarget) }, icon('download'), t('channel.update'));
    const check = h('button', { class: 'btn btn-sm', type: 'button', onclick: () => load(true) }, icon('refresh-cw'), t('channel.check'));
    updateHost.replaceChildren(
      h('p', { class: 'dim' }, s.error || (s.update_available ? t('channel.update_available', { title: s.latest.title }) : `${t('channel.up_to_date')}. ${t('channel.update_keeps')}`)),
      s.update_available ? update : check,
      h('label', { class: 'row' }, toggle({ name: 'horizon-auto', label: t('channel.auto'), checked: s.auto_update, onChange: (v) => api.update_instance(instance.id, { horizon_auto_update: v }).catch(fail) }), h('span', { class: 'dim' }, t('channel.auto'))));
  };
  async function load(force = false) {
    try {
      const [view, found] = await Promise.all([api.horizon_instance_builds(instance.id), api.horizon_mods(instance.id)]);
      drawBuilds(view);
      mods.textContent = found.length ? t('instance_horizon.mods_here_join', { join: found.join(', ') }) : '';
      if (nightly) drawUpdate(await api.horizon_channel_status(instance.id, force));
    } catch (e) { fail(e); }
  }
  load();
  return h('section', { class: 'card channel-card' },
    h('div', { class: 'channel-head' }, h('h2', { class: 'section-title' }, t('common.horizon')), channelBadge(instance.horizon_channel)),
    field(t('instance_horizon.build'), buildHost),
    nightly ? updateHost : h('p', { class: 'dim' }, t('channel.pinned')),
    mods,
    h('div', { class: 'row' }, h('a', { class: 'btn', href: '#/horizon' }, t('instance_horizon.horizon_setup')),
      nightly ? null : h('button', { class: 'btn', type: 'button', onclick: () => api.open_horizon_mods(instance.id).catch(fail) }, icon('folder'), t('instance_horizon.open_mods_folder')),
      h('button', { class: 'btn', type: 'button', onclick: () => convertInstance(instance) }, icon('copy'), convertLabel(instance))));
}
