// The drawing on a layout card, made from the layout's own region data (registry.js `thumb`): one rectangle per entry, placed
// in percent of a 16:9 window and coloured by its kind (css/layouts/base.css .layout-mini). No per-layout CSS.
import { h } from '../components/dom.js';

export function layoutThumb(entry) {
  return h('span', { class: 'layout-mini', 'aria-hidden': 'true', dataset: { nav: entry.nav } },
    entry.thumb.map(([of, kind, x, y, w, ht]) => h('i', { class: `lm lm-${kind}`, dataset: { of }, style: { left: `${x}%`, top: `${y}%`, width: `${w}%`, height: `${ht}%` } })));
}
