// What the command palette can do. Items are plain data; `run` is called after the palette closes.
import { api } from '../api.js';
import { store } from '../store.js';
import { commit, crossfade } from '../theme.js';
import { allPresets, applyPreset } from '../preset_engine.js';
import { launch, isActive, gameState, instanceLabel } from './play.js';
import { toast } from './toast.js';
import { t } from '../i18n.js';

const fail = (e) => toast.error(e.message || String(e));
const DARK = new Set(['dark', 'amoled', 'glass-dark']);

export function pageItems(routes, ui) {
  const hidden = new Set(ui.tabs_hidden);
  return routes.filter((r) => r.nav !== false).map((r) => ({
    id: `go:${r.id}`, group: t('palette_items.go_to'), label: r.label, icon: r.icon, hint: hidden.has(r.id) ? t('palette_items.hidden_tab') : '',
    run: () => { location.hash = '#' + r.path; } }));
}

export function instanceItems(list) {
  const out = [];
  for (const i of list) {
    const active = isActive(gameState(i));
    out.push({ id: `play:${i.id}`, group: t('common.instances'), label: `${active ? t('common.stop') : t('common.play')} ${i.name}`, icon: active ? 'square' : 'play',
      hint: instanceLabel(i), keywords: `${t('palette.keywords_launch')} ${active ? t('palette.keywords_stop') : ''} ${i.name}`,
      run: () => (active ? api.stop_instance(i.id).catch(fail) : launch(i.id)) });
    out.push({ id: `open:${i.id}`, group: t('common.instances'), label: t('common.open_name', { name: i.name }), icon: 'box', hint: t('palette_items.settings_mods_worlds'),
      keywords: t('palette_items.instance_manage_name', { name: i.name }), run: () => { location.hash = `#/instance?id=${encodeURIComponent(i.id)}`; } });
  }
  return out;
}

export function presetItems(ui) {
  return allPresets(ui).map((p) => ({ id: `preset:${p.id}`, group: t('appearance.presets'), label: t('appearance.use_preset', { name: p.name }), icon: 'palette',
    keywords: t('appearance.preset_keywords'), hint: p.id === ui.preset_id ? t('appearance.in_use') : '', run: () => applyPreset(p.id) }));
}

export function actionItems({ showShortcuts }) {
  const ui = store.get().config.ui;
  const light = DARK.has(ui.theme);
  return [
    { id: 'act:import', group: t('palette_items.actions'), label: t('instances.import_from_launcher'), icon: 'folder-open', keywords: t('palette_items.import_keywords'), run: () => import('../pages/instances/importwizard.js').then((m) => m.importWizard()) },
    { id: 'act:new', group: t('palette_items.actions'), label: t('common.new_instance'), icon: 'plus', keywords: t('palette_items.create_add'), run: () => import('../pages/instances/new.js').then((m) => m.newInstanceDialog()) },
    { id: 'act:security', group: t('palette_items.actions'), label: t('palette_items.open_security_privacy'), icon: 'shield-check', keywords: t('palette_items.safe_privacy_audit_diagnostics_tokens_caches'), run: () => { location.hash = '#/security'; } },
    { id: 'act:trash', group: t('palette_items.actions'), label: t('palette_items.open_the_trash'), icon: 'trash-2', keywords: t('palette_items.restore_deleted_recover_undo'), run: () => { location.hash = '#/trash'; } },
    { id: 'act:discover', group: t('palette_items.actions'), label: t('palette_items.find_mods_and_modpacks'), icon: 'search', keywords: t('palette_items.discover_modrinth_curseforge_download'), run: () => { location.hash = '#/discover'; } },
    { id: 'act:theme', group: t('palette_items.actions'), label: light ? t('palette_items.switch_to_the_light_theme') : t('palette_items.switch_to_the_dark_theme'), icon: 'palette', keywords: t('palette_items.appearance_mode'),
      run: () => { const theme = light ? 'light' : 'dark'; crossfade(() => commit({ theme, theme_id: theme, colors: {}, surface_style: 'auto' })); } },
    { id: 'act:update', group: t('palette_items.actions'), label: t('palette_items.check_for_updates'), icon: 'refresh-cw', keywords: t('palette_items.upgrade_version'),
      run: () => api.check_for_updates().then((s) => {
        if (s.state === 'available') toast.info(t('common.vortexmc_latest_is_available', { latest: s.latest }), { label: t('common.view'), onclick: () => { location.hash = '#/settings'; } });
        else toast.info(s.state === 'current' ? t('palette_items.vortexmc_is_up_to_date') : s.message || t('palette_items.updates_are_not_set_up_in'));
      }).catch(fail) },
    { id: 'act:data', group: t('palette_items.actions'), label: t('palette_items.open_the_data_folder'), icon: 'folder', keywords: t('palette_items.files_directory'), run: () => api.open_folder('data').catch(fail) },
    { id: 'act:logs', group: t('palette_items.actions'), label: t('palette_items.open_the_logs_folder'), icon: 'folder', keywords: t('palette_items.debug_diagnostics'), run: () => api.open_folder('logs').catch(fail) },
    { id: 'act:rail', group: t('palette_items.actions'), label: ui.nav_compact ? t('shell.expand_the_rail') : t('shell.collapse_the_rail'), icon: 'chevron-left', keywords: t('shell.rail_keywords'),
      run: () => import('./rail.js').then((m) => m.setRailCompact(!ui.nav_compact)) },
    { id: 'act:keys', group: t('palette_items.actions'), label: t('palette_items.keyboard_shortcuts'), icon: 'circle-help', keywords: t('palette_items.keys_hotkeys_help'), run: showShortcuts },
    { id: 'act:quit', group: t('palette_items.actions'), label: t('palette_items.quit_vortexmc'), icon: 'x', keywords: t('palette_items.exit_close'), run: () => api.quit_app().catch(fail) },
  ];
}
