// Gallery > Alive layer, second half: a running instance that breathes, icon micro-motion, scroll reveal and the
// shared-element transition.
import { h } from '../../components/dom.js';
import { badge, button, iconButton } from '../../components/ui.js';
import { liveGlow, reveal, revealOnScroll, sharedTransition } from '../../motion.js';
import { block } from './kit.js';
import { t } from '../../i18n.js';

function running() {
  const card = h('div', { class: 'card gx-run' }, h('div', { class: 'row between' }, h('span', { class: 't-subheading' }, t('gx_alive.demo_instance')), badge(t('common.running'), 'ok', { live: true })),
    h('p', { class: 'dim t-small' }, t('gx_alive.running_hint')), liveGlow());
  return block(t('gx_alive.running_title'), t('gx_alive.running_note'), card);
}

function icons() {
  const one = (name, cls, label) => h('div', { class: 'gx-icon' }, iconButton({ icon: name, label, class: `btn btn-icon btn-ghost ${cls}` }), h('code', {}, cls));
  return block(t('gx_alive.icons_title'), t('gx_alive.icons_note'),
    h('div', { class: 'gx-icons' }, one('settings', 'mi-turn', t('gx_alive.icon_settings')), one('house', 'mi-settle', t('gx_alive.icon_home')), one('bell', 'mi-pop', t('gx_alive.icon_bell'))));
}

function scroll() {
  const box = h('div', { class: 'gx-reveal' }, Array.from({ length: 14 }, (_, i) => revealOnScroll(h('div', { class: 'gx-item' }, t('gx_alive.row', { n: i + 1 })))));
  let stop = () => {};
  const arm = () => {
    stop();
    box.scrollTop = 0;
    for (const el of box.children) el.classList.remove('is-revealed');
    requestAnimationFrame(() => { stop = reveal(box, { margin: '0px' }); });
  };
  requestAnimationFrame(arm);
  return block(t('gx_alive.reveal_title'), t('gx_alive.reveal_note'), box, h('div', { class: 'row' }, button({ label: t('gx_alive.reveal_again'), size: 'sm', onclick: arm })));
}

function shared() {
  const stage = h('div', { class: 'gx-shared' });
  let open = false;
  const tile = () => h('button', { class: 'card card-interactive gx-shared-tile', type: 'button', onclick: (e) => go(e.currentTarget) }, t('gx_alive.shared_tile'));
  const panel = () => h('div', { class: 'card gx-shared-panel', dataset: { shared: '' } }, h('div', { class: 't-subheading' }, t('gx_alive.shared_panel')),
    h('p', { class: 'dim t-small' }, t('gx_alive.shared_hint')), button({ label: t('gx_alive.shared_back'), size: 'sm', onclick: (e) => go(e.currentTarget.closest('.gx-shared-panel')) }));
  const go = (from) => sharedTransition(from, () => {
    open = !open;
    const next = open ? panel() : tile();
    if (!open) next.dataset.shared = '';
    stage.replaceChildren(next);
  }).then(() => { for (const el of stage.querySelectorAll('[data-shared]')) if (!el.classList.contains('gx-shared-panel')) delete el.dataset.shared; });
  stage.append(tile());
  return block(t('gx_alive.shared_title'), t('gx_alive.shared_note'), stage);
}

export const more = () => [running(), icons(), scroll(), shared()];
