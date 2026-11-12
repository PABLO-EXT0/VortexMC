// The subpages of Settings. Each section is built the first time it is opened; live sections redraw when the look changes
// from outside this page (preset chip, shortcuts).
import { api } from '../../api.js';
import { store } from '../../store.js';
import { adopt } from '../../theme.js';
import { h } from '../../components/dom.js';
import { icon } from '../../components/icons.js';
import { button } from '../../components/ui.js';
import { toast } from '../../components/toast.js';
import { renderTheme } from './theme.js';
import { lookPreview } from './preview.js';
import { renderPresets } from './presets.js';
import { renderLayout } from './layout.js';
import { renderBackground } from './background.js';
import { renderHome } from './hero.js';
import { renderSkinSource } from './skin_source.js';
import { renderMotion } from './motion.js';
import { javaSection, downloadsSection } from './java.js';
import { launcherSection } from './launcher.js';
import { updatesSection } from './updates.js';
import { trashSection, worldTrashSection } from './storage.js';
import { usageSection } from './storage_usage.js';
import { setupSection } from './setup.js';
import { aboutSection, dataSection, diagnosticsSection } from './about.js';
import { t } from '../../i18n.js';

const fail = (e) => toast.error(e.message || String(e));

// A group that redraws itself after a change, keeping keyboard focus on the same control.
export function liveGroups() {
  const parts = [];
  const live = (title, render) => {
    const body = h('div', { class: 'settings-body' });
    const redraw = () => {
      const key = document.activeElement?.dataset?.key;
      render(body, redraw);
      if (key) body.querySelector(`[data-key="${CSS.escape(key)}"]`)?.focus();
    };
    redraw();
    parts.push({ redraw });
    return h('section', { class: 'card' }, h('h2', { class: 'section-title' }, title), body);
  };
  // Not keyed on tint, radius or blur: a redraw mid-drag would drop the slider.
  const look = (st) => { const u = st.config.ui; return `${u.preset_id}|${u.theme_id}|${u.theme}|${u.surface_style}`; };
  const stop = store.select(look, () => parts.forEach((p) => p.redraw()));
  const reset = async () => {
    try {
      adopt(await api.reset_appearance());
      parts.forEach((p) => p.redraw());
      toast.success(t('settings.appearance_reset'));
    } catch (e) { fail(e); }
  };
  return { live, reset, stop };
}

function securityLink() {
  return h('section', { class: 'card stack' }, h('p', { class: 'dim' }, t('settings.see_which_protections_are_active_what')),
    h('div', {}, button({ label: t('settings.open_security_privacy'), icon: 'shield-check', href: '#/security' })));
}

// [id, label, icon, hint, build(live, reset) -> nodes]. Groups say what the sections are for, not how they are built.
export const GROUPS = () => [
  [t('settings.group_look'), [
    ['appearance', t('settings.nav_appearance'), 'palette', t('settings.nav_appearance_hint'), ({ live, reset }) => [lookPreview(), live(t('appearance.presets'), renderPresets), live(t('settings.theme'), renderTheme), live(t('settings.background'), renderBackground),
      h('div', {}, button({ label: t('settings.reset_appearance'), variant: 'ghost', onclick: reset }))]],
    ['layout', t('settings.interface'), 'layout-grid', t('settings.nav_interface_hint'), ({ live }) => [lookPreview(), live(t('settings.interface'), renderLayout)]],
    ['home', t('settings.nav_home'), 'house', t('settings.nav_home_hint'), ({ live }) => [live(t('settings.home_and_startup'), renderHome), live(t('settings_skin.title'), renderSkinSource)]],
    ['motion', t('settings.nav_motion_title'), 'sparkles', t('settings.nav_motion_a11y_hint'), ({ live }) => [live(t('alive.title'), renderMotion)]],
  ]],
  [t('settings.group_game'), [
    ['launcher', t('settings_launcher.launcher'), 'sliders-horizontal', t('settings.nav_launcher_hint'), () => [launcherSection()]],
    ['java', t('settings_java.java'), 'cpu', t('settings.nav_java_hint'), () => [javaSection()]],
    ['downloads', t('common.downloads'), 'download', t('settings.nav_downloads_hint'), () => [downloadsSection()]],
  ]],
  [t('settings.group_data'), [
    ['storage', t('settings.nav_storage'), 'hard-drive', t('settings.nav_storage_hint'), () => [setupSection(), usageSection(), trashSection(), worldTrashSection(), dataSection()]],
    ['security', t('common.security_privacy'), 'shield-check', t('settings.nav_security_hint'), () => [securityLink()]],
  ]],
  [t('settings.group_app'), [
    ['updates', t('settings_updates.updates'), 'refresh-cw', t('settings.nav_updates_hint'), () => [updatesSection()]],
    ['about', t('settings.about'), 'info', t('settings.nav_about_hint'), () => [aboutSection(), diagnosticsSection()]],
  ]],
];

// Old links name a card ("#/settings?focus=updates"); the card now lives in a subpage.
export const FOCUS_SECTION = { updates: 'updates', trash: 'storage', setup: 'storage', presets: 'appearance' };
export const navIcon = (name) => h('span', { class: 'set-nav-icon', 'aria-hidden': 'true' }, icon(name, 16));
