// Crit's Settings pages (Settings.png, ThemesLeather.png): General, Personalization, Themes, Credits, then Downloads, Storage,
// Security and Updates. Each is VortexMC's own sections joined, so every control stays; only the grouping is Crit's.
import { h } from '../../components/dom.js';
import { field } from '../../components/controls.js';
import { GROUPS } from '../../pages/settings/sections.js';
import { renderLayout, layoutPicker } from '../../pages/settings/layout.js';
import { accentControl } from '../../pages/settings/theme.js';
import { currentUi } from '../../theme.js';
import { t } from '../../i18n.js';

// Old section ids (links from Home, notifications and the search) and the Crit page that holds them now.
export const ALIAS = { launcher: 'general', java: 'general', appearance: 'themes', layout: 'personalization', home: 'personalization', motion: 'personalization', about: 'credits' };

export function critGroups() {
  const def = Object.fromEntries(GROUPS().flatMap(([, items]) => items).map((d) => [d[0], d]));
  const join = (...ids) => (g) => ids.flatMap((id) => def[id][4](g));
  const themes = (g) => {
    const { live } = g;
    const ui = currentUi();
    const cards = [layoutPicker(ui)].filter(Boolean).map((el) => h('section', { class: 'card stack' }, h('h2', { class: 'section-title' }, t('critlayout.theme')), h('p', { class: 'dim' }, t('critlayout.theme_hint')), el));
    const accent = live(t('settings_theme.accent_color'), (host, redraw) => host.replaceChildren(field(t('settings_theme.accent_color'), accentControl(currentUi(), redraw))));
    return [...cards, accent, ...def.appearance[4](g)];
  };
  const personal = (g) => [g.live(t('settings.interface'), (host, redraw) => renderLayout(host, redraw, { picker: false })), ...def.home[4](g), ...def.motion[4](g)];
  const credit = h('section', { class: 'card stack' }, h('h2', { class: 'section-title' }, t('critlayout.credit_title')), h('p', { class: 'dim' }, t('critlayout.credit_body')), document.documentElement.dataset.layout === 'leatherlayout' ? h('p', { class: 'dim' }, t('leatherlayout.credit_body')) : null);
  const page = (id, label, ic, hint, make) => [id, label, ic, hint, make];
  return [[t('critlayout.settings'), [
    page('general', t('critlayout.general'), 'wrench', t('critlayout.general_hint'), join('launcher', 'java')),
    page('personalization', t('critlayout.personalization'), 'sun', t('critlayout.personalization_hint'), personal),
    page('themes', t('critlayout.themes'), 'palette', t('critlayout.themes_hint'), themes),
    page('credits', t('critlayout.credits'), 'heart', t('critlayout.credits_hint'), (g) => [credit, ...def.about[4](g)]),
    def.downloads, def.storage, def.security, def.updates]]];
}
