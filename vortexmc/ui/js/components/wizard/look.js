import { h } from '../dom.js';
import { currentUi } from '../../theme.js';
import { accentControl, themeCards } from '../../pages/settings/theme.js';
import { t } from '../../i18n.js';

// The window behind and around the setup changes as you click, so the whole screen is the live preview.
// Presets (Ember, Moss, Dusk...) and the theme editor are in Settings.
export function lookStep(root, ctx) {
  const host = h('div', { class: 'stack-lg' });
  const draw = () => {
    const ui = currentUi();
    host.replaceChildren(
      themeCards(ui, draw, { saved: false }),
      h('div', { class: 'field' }, h('label', {}, t('wizard_look.accent_color')), accentControl(ui, draw)));
  };
  draw();
  root.append(h('div', { class: 'stack' }, h('h2', { class: 't-title', tabindex: '-1' }, t('wizard_look.choose_a_look')),
    h('p', { class: 'dim' }, t('wizard_look.pick_a_theme_and_an_accent'))), host);
  ctx.footer({ primary: { label: t('common.continue'), onclick: ctx.next } });
}
