// Horizon at a glance: whether it is installed, which build, and a button to ask for a newer one. Asking is the only thing
// here that uses the network, and only when pressed.
import { api } from '../../api.js';
import { h } from '../../components/dom.js';
import { icon } from '../../components/icons.js';
import { badge, banner, skeletonLines } from '../../components/ui.js';
import { toast } from '../../components/toast.js';

export function horizonCard() {
  const body = h('div', { class: 'stack' }, skeletonLines(3));
  const el = h('section', { class: 'card', 'aria-label': 'Horizon' }, h('div', { class: 'row between' }, h('h3', {}, 'Horizon'), h('span', { class: 'dim' }, 'Native Minecraft in Rust')), body);
  let newer = null;      // result of the last "Check for update" press

  const check = async (btn) => {
    btn.disabled = true;
    try { newer = await api.horizon_check_update(); draw.last(); } catch (e) { toast.error(e.message); btn.disabled = false; }
  };
  const draw = (status) => {
    draw.last = () => draw(status);
    if (!status.supported) { body.replaceChildren(h('p', { class: 'dim' }, 'Horizon does not publish a build for this computer yet.')); return; }
    if (status.step === 'install') {
      body.replaceChildren(h('p', { class: 'dim' }, 'Not set up yet. Installing downloads the current signed build and the Minecraft version it needs.'),
        h('div', { class: 'row' }, h('a', { class: 'btn btn-primary', href: '#/horizon' }, icon('zap'), 'Set up Horizon')));
      return;
    }
    const build = status.builds[0];
    const update = newer && !newer.installed;
    body.replaceChildren(...[
      h('div', { class: 'row' }, badge(status.step === 'ready' ? 'Installed' : 'Needs preparing', status.step === 'ready' ? 'ok' : 'warn', { dot: true }),
        update ? badge('Update available', 'accent') : null),
      h('p', { class: 'dim' }, `${build?.title || 'Horizon'} · Minecraft ${status.minecraft}`),
      newer && newer.installed ? h('p', { class: 'dim' }, 'This is the newest build.') : null,
      update ? h('p', {}, `${newer.title} is available.`) : null,
      h('div', { class: 'row' }, h('a', { class: 'btn', href: '#/horizon' }, update ? 'Update on the Horizon page' : 'Open Horizon'),
        newer ? null : h('button', { class: 'btn btn-ghost', type: 'button', onclick: (e) => check(e.currentTarget) }, icon('refresh-cw'), 'Check for update')),
    ].filter(Boolean));
  };
  const load = () => {
    body.replaceChildren(skeletonLines(3));
    api.horizon_status().then(draw, (e) => body.replaceChildren(banner({ kind: 'danger', title: 'Could not read Horizon', body: e.message,
      actions: [h('button', { class: 'btn btn-sm', type: 'button', onclick: load }, icon('refresh-cw'), 'Try again')] })));
  };
  load();
  return { el };
}
