import { h } from '../dom.js';
import { currentUi } from '../../theme.js';
import { accentControl, themeCards } from '../../pages/settings/theme.js';

// The window behind and around the setup changes as you click, so the whole screen is the live preview.
// More themes (Dusk, Moss, Ember...) are in Settings > Theme.
export function lookStep(root, ctx) {
  const host = h('div', { class: 'stack-lg' });
  const draw = () => {
    const ui = currentUi();
    host.replaceChildren(
      themeCards(ui, draw, { presets: false }),
      h('div', { class: 'field' }, h('label', {}, 'Accent color'), accentControl(ui, draw)));
  };
  draw();
  root.append(h('div', { class: 'stack' }, h('h2', { class: 't-title', tabindex: '-1' }, 'Choose a look'),
    h('p', { class: 'dim' }, 'Pick a theme and an accent color. The launcher changes right away.')), host);
  ctx.footer({ primary: { label: 'Continue', onclick: ctx.next } });
}
