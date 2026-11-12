// Live preview for the Look pages. The miniature below is drawn with the app's own tokens, so it is always the look that is
// on screen right now, including a slider mid-drag (preview() repaints the tokens). hoverLook() goes the other way: pointing
// at a preset or theme repaints the whole app with it until the pointer leaves (a session layer: nothing is saved).
import { h } from '../../components/dom.js';
import { setLayer } from '../../theme.js';
import { t } from '../../i18n.js';

const HOVER_MS = 70;   // moving across a list must not repaint the app for every row it passes

export function lookPreview() {
  const nav = (on) => h('i', { class: `lp-nav${on ? ' is-on' : ''}` });
  return h('section', { class: 'look-preview', role: 'img', 'aria-label': t('settings.preview_label') },
    h('div', { class: 'lp-win', 'aria-hidden': 'true' },
      h('div', { class: 'lp-side' }, h('i', { class: 'lp-brand' }), nav(true), nav(false), nav(false)),
      h('div', { class: 'lp-main' },
        h('div', { class: 'lp-top' }, h('i', { class: 'lp-title' }), h('i', { class: 'lp-dot' })),
        h('div', { class: 'lp-card' },
          h('i', { class: 'lp-line lp-line-lg' }), h('i', { class: 'lp-line' }), h('i', { class: 'lp-line lp-line-sm' }),
          h('div', { class: 'lp-row' }, h('i', { class: 'lp-btn lp-primary' }), h('i', { class: 'lp-btn' }), h('i', { class: 'lp-toggle' }), h('i', { class: 'lp-chip' }))))),
    h('p', { class: 'dim lp-hint' }, t('settings.preview_hint')));
}

// Point at `el` to try `values` on the whole app; leave (or click) to go back. Mouse only: a touch has no "pointing".
export function hoverLook(el, values) {
  let timer = 0;
  const off = () => { clearTimeout(timer); timer = 0; setLayer('hover', null); };
  el.addEventListener('pointerenter', (e) => { if (e.pointerType === 'mouse') { clearTimeout(timer); timer = setTimeout(() => setLayer('hover', values), HOVER_MS); } });
  el.addEventListener('pointerleave', off);
  el.addEventListener('click', off, true);
  return el;
}

export const clearHoverLook = () => setLayer('hover', null);
