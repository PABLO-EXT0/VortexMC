// Horizon at a glance: whether it is installed, which build, and a button to ask for a newer one. Asking is the only thing
// here that uses the network, and only when pressed.
import { api } from '../../api.js';
import { h } from '../../components/dom.js';
import { icon } from '../../components/icons.js';
import { badge, banner, skeletonLines } from '../../components/ui.js';
import { toast } from '../../components/toast.js';
import { t } from '../../i18n.js';

export function horizonCard() {
  const body = h('div', { class: 'stack' }, skeletonLines(3));
  const el = h('section', { class: 'card', 'aria-label': t('common.horizon') }, h('div', { class: 'row between' }, h('h3', {}, t('common.horizon')), h('span', { class: 'dim' }, t('home_horizon.native_minecraft_in_rust'))), body);
  let newer = null;      // result of the last "Check for update" press

  const check = async (btn) => {
    btn.disabled = true;
    try { newer = await api.horizon_check_update(); draw.last(); } catch (e) { toast.error(e.message); btn.disabled = false; }
  };
  const draw = (status) => {
    draw.last = () => draw(status);
    if (!status.supported) { body.replaceChildren(h('p', { class: 'dim' }, t('home_horizon.horizon_does_not_publish_a_build'))); return; }
    if (status.step === 'install') {
      body.replaceChildren(h('p', { class: 'dim' }, t('home_horizon.not_set_up_yet_installing_downloads')),
        h('div', { class: 'row' }, h('a', { class: 'btn btn-primary', href: '#/horizon' }, icon('zap'), t('home_horizon.set_up_horizon'))));
      return;
    }
    const build = status.builds[0];
    const update = newer && !newer.installed;
    body.replaceChildren(...[
      h('div', { class: 'row' }, badge(status.step === 'ready' ? t('common.installed') : t('home_horizon.needs_preparing'), status.step === 'ready' ? 'ok' : 'warn', { dot: true }),
        update ? badge(t('home_horizon.update_available'), 'accent') : null),
      h('p', { class: 'dim' }, t('home_horizon.title_minecraft_minecraft', { title: build?.title || t('common.horizon'), minecraft: status.minecraft })),
      newer && newer.installed ? h('p', { class: 'dim' }, t('home_horizon.this_is_the_newest_build')) : null,
      update ? h('p', {}, t('home_horizon.title_is_available', { title: newer.title })) : null,
      h('div', { class: 'row' }, h('a', { class: 'btn', href: '#/horizon' }, update ? t('home_horizon.update_on_the_horizon_page') : t('home_horizon.open_horizon')),
        newer ? null : h('button', { class: 'btn btn-ghost', type: 'button', onclick: (e) => check(e.currentTarget) }, icon('refresh-cw'), t('home_horizon.check_for_update'))),
    ].filter(Boolean));
  };
  const load = () => {
    body.replaceChildren(skeletonLines(3));
    api.horizon_status().then(draw, (e) => body.replaceChildren(banner({ kind: 'danger', title: t('home_horizon.could_not_read_horizon'), body: e.message,
      actions: [h('button', { class: 'btn btn-sm', type: 'button', onclick: load }, icon('refresh-cw'), t('common.try_again'))] })));
  };
  load();
  return { el };
}
