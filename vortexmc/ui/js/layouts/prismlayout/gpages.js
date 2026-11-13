// Prism's own Settings pages: General, Language, Appearance, Minecraft, Java and Accounts, built from Prism's group boxes.
// Every setting VortexMC has is live and saved as it changes; Prism's settings VortexMC has no backend for are disabled.
import { api } from '../../api.js';
import { store } from '../../store.js';
import { h } from '../../components/dom.js';
import { icon } from '../../components/icons.js';
import { openDialog } from '../../components/dialog.js';
import { accountTypeName } from '../../components/accounttype.js';
import { toast } from '../../components/toast.js';
import { BASES } from '../../presets.js';
import { adopt, commit, crossfade, currentUi } from '../../theme.js';
import { t } from '../../i18n.js';
import { NA, actionBar, actionPage, check, field, formRow, groupBox, pushButton, radios, table } from './kit.js';
import { prismState, saveState } from './state.js';
import { prismlayout } from './entry.js';

const fail = (e) => toast.error(e.message || String(e));
const off = (label) => check(label, { na: true });
const saveSection = (section, patch) => api.set_config({ [section]: patch }).then(adopt, fail);
const MAJORS = [25, 21, 17, 16, 8];                       // pages/settings/java.js
const PARALLEL = { min: 1, max: 32 };                     // core/config.py downloads.max_parallel

export function generalPage() {
  const ui = currentUi();
  const cfg = store.get().config;
  const st = prismState();
  const parallel = field({ type: 'number', min: PARALLEL.min, max: PARALLEL.max, value: cfg.downloads.max_parallel, class: 'input pl-field pl-number', dataset: { key: 'max_parallel' } });
  parallel.addEventListener('change', () => {
    const n = Math.round(Number(parallel.value));
    if (!(n >= PARALLEL.min && n <= PARALLEL.max)) { toast.error(t('prismlayout.number_range', PARALLEL)); parallel.value = store.get().config.downloads.max_parallel; return; }
    saveSection('downloads', { max_parallel: n });
  });
  const paths = h('input', { class: 'input pl-field', readonly: true, 'aria-label': t('prismlayout.folder_instances') });
  api.get_paths().then((p) => { paths.value = p.instances; }, () => {});
  const browseOff = () => pushButton(t('prismlayout.browse'), null, { disabled: true, title: NA() });
  return h('div', { class: 'pl-stack' },
    groupBox(t('prismlayout.user_interface'),
      h('div', { class: 'pl-sub' }, t('prismlayout.instance_sorting')),
      radios('pl-sort', [['name', t('prismlayout.sort_by_name')], ['recent', t('prismlayout.sort_by_last_launched')], ['played', t('prismlayout.sort_by_played')]],
        { value: ui.instances_sort, onChange: (v) => commit({ instances_sort: v }) }),
      h('div', { class: 'pl-sub' }, t('prismlayout.instance_renaming')),
      radios('pl-rename', [['ask', t('prismlayout.rename_ask')], ['always', t('prismlayout.rename_always')], ['never', t('prismlayout.rename_never')]], { value: 'never', na: ['ask', 'always', 'never'] }),
      check(t('prismlayout.menubar_instead'), { checked: Boolean(st.menubar), key: 'pl-menubar', tip: t('prismlayout.menubar_tip'), onChange: (v) => saveState({ menubar: v }) }),
      check(t('prismlayout.edit_on_double_click'), { checked: Boolean(st.edit_on_double_click), key: 'pl-dblclick', tip: t('prismlayout.edit_on_double_click_tip'), onChange: (v) => saveState({ edit_on_double_click: v }) })),
    groupBox(t('prismlayout.updater'),
      check(t('prismlayout.check_updates_auto'), { checked: cfg.launcher.check_updates, key: 'check_updates', onChange: (v) => saveSection('launcher', { check_updates: v }) }),
      formRow(t('prismlayout.how_often'), field({ value: t('prismlayout.on_start') }), { na: true })),
    groupBox(t('prismlayout.folders'),
      formRow(t('prismlayout.folder_instances'), h('div', { class: 'pl-row-fields' }, paths, browseOff())),
      ...[t('prismlayout.folder_mods'), t('prismlayout.folder_icons'), t('prismlayout.folder_java_auto'), t('prismlayout.folder_skins_dir'), t('prismlayout.folder_downloads')]
        .map((label) => formRow(label, h('div', { class: 'pl-row-fields' }, field(), browseOff()), { na: true })),
      h('p', { class: 'pl-note' }, t('prismlayout.data_folder_note'))),
    groupBox(t('prismlayout.mods_and_modpacks'), off(t('prismlayout.check_subfolders')), off(t('prismlayout.move_blocked')), off(t('prismlayout.keep_metadata')),
      off(t('prismlayout.install_deps')), off(t('prismlayout.detect_incompat'))),
    groupBox(t('prismlayout.console'), formRow(t('prismlayout.log_limit'), field({ value: '100000' }), { na: true }), off(t('prismlayout.stop_logging'))),
    groupBox(t('prismlayout.tasks'),
      formRow(t('prismlayout.download_limit'), parallel, { id: 'pl-parallel' }),
      formRow(t('prismlayout.retry_limit'), field({ value: '3' }), { na: true }),
      formRow(t('prismlayout.task_limit'), field({ value: '10' }), { na: true }),
      formRow(t('prismlayout.http_timeout'), field({ value: '10' }), { na: true })));
}

export function languagePage() {
  const list = table({ key: (l) => l.id, label: t('prismlayout.language'), multi: false,
    columns: [{ label: t('prismlayout.language'), cell: (l) => l.name }, { label: t('prismlayout.col_progress'), cell: () => '100%' }] });
  list.set([{ id: 'en', name: 'English' }]);
  list.select(['en']);
  return h('div', { class: 'pl-stack pl-fill' }, list.el, h('p', { class: 'pl-note' }, t('prismlayout.language_note')));
}

// Prism's theme list: the measured Prism look, then VortexMC's themes and the player's saved ones.
export function appearancePage() {
  const ui = currentUi();
  const prism = { ...prismlayout.look, preset_id: '' };
  const same = (a) => a.theme_id === ui.theme_id && JSON.stringify(a.colors ?? {}) === JSON.stringify(ui.colors ?? {});
  const options = [
    ['prism', t('prismlayout.theme_prism'), prism],
    ...BASES.map((b) => [b.id, b.name, { theme: b.id, theme_id: b.id, colors: {}, surface_style: 'auto', preset_id: '' }]),
    ...ui.themes.map((r) => [r.id, r.name, { ...r.values, theme_id: r.id, preset_id: '' }]),
  ];
  const current = options.find(([, , v]) => same(v))?.[0] ?? '';
  const theme = h('select', { class: 'input pl-field', dataset: { key: 'pl-theme' }, onchange: (e) => { const v = options.find(([id]) => id === e.target.value)?.[2]; if (v) crossfade(() => commit(v)); } },
    ...(current ? [] : [h('option', { value: '' }, t('prismlayout.theme_custom'))]), ...options.map(([id, name]) => h('option', { value: id, selected: id === current }, name)));
  const icons = h('select', { class: 'input pl-field' }, h('option', {}, t('prismlayout.icons_lucide')));
  const preview = h('div', { class: 'pl-preview' }, ['plus', 'folder', 'settings', 'circle-help', 'download', 'play', 'square', 'pencil', 'copy', 'trash-2'].map((n) => h('span', { class: 'pl-preview-icon' }, icon(n, 24))));
  const consolePreview = h('div', { class: 'pl-log is-color pl-log-preview' }, [['info', t('prismlayout.preview_info')], ['warn', t('prismlayout.preview_warn')], ['error', t('prismlayout.preview_error')], ['debug', t('prismlayout.preview_debug')]]
    .map(([lv, text]) => h('div', { class: `pl-log-line lv-${lv}` }, text)));
  return h('div', { class: 'pl-stack' },
    groupBox(t('prismlayout.theming'),
      formRow(t('prismlayout.theme_label'), h('div', { class: 'pl-row-fields' }, theme, pushButton(t('prismlayout.open_folder'), () => api.open_folder('themes').catch(fail))), { id: 'pl-theme' }),
      formRow(t('prismlayout.icons_label'), h('div', { class: 'pl-row-fields' }, icons, pushButton(t('prismlayout.open_folder'), null, { disabled: true, title: NA() })), { id: 'pl-icons' }),
      formRow(t('prismlayout.cat_pack'), h('select', { class: 'input pl-field' }), { na: true }),
      h('p', { class: 'pl-note' }, t('prismlayout.more_looks_note'))),
    groupBox(t('prismlayout.settings_box'), formRow(t('prismlayout.console_font'), field(), { na: true }), off(t('prismlayout.enable_cat'))),
    groupBox(t('prismlayout.preview'), preview, consolePreview));
}

export function minecraftPage() {
  const cfg = store.get().config;
  const tabbed = (pairs) => {
    const bar = h('div', { class: 'pl-tabs', role: 'tablist' }, pairs.map(([id, label, live], i) => h('button', { class: 'pl-tab', type: 'button', role: 'tab', disabled: !live, title: live ? null : NA(), 'aria-selected': String(i === 0), dataset: { tab: id } }, label)));
    return bar;
  };
  return h('div', { class: 'pl-stack' },
    tabbed([['general', t('prismlayout.tab_general'), true], ['tweaks', t('prismlayout.tab_tweaks'), false], ['commands', t('prismlayout.tab_commands'), false], ['env', t('prismlayout.tab_env'), false]]),
    groupBox(t('prismlayout.game_window'), off(t('prismlayout.start_maximized')), formRow(t('prismlayout.window_size'), field({ placeholder: '854 × 480' }), { na: true }),
      check(t('prismlayout.hide_launcher_on_open'), { checked: cfg.launcher.minimize_on_launch, key: 'minimize_on_launch', onChange: (v) => saveSection('launcher', { minimize_on_launch: v }) }),
      off(t('prismlayout.quit_on_close'))),
    groupBox(t('prismlayout.console_window'), off(t('prismlayout.console_on_launch')), off(t('prismlayout.console_on_crash')), off(t('prismlayout.console_hide_on_quit'))),
    groupBox(t('prismlayout.global_datapacks'), formRow(t('prismlayout.folder_path'), field({ value: 'datapacks' }), { na: true })),
    groupBox(t('prismlayout.game_time'), off(t('prismlayout.show_time')), off(t('prismlayout.record_time')), off(t('prismlayout.show_total_time')), off(t('prismlayout.time_in_hours'))));
}

export function javaPage() {
  const list = table({ key: (j) => j.id, label: t('prismlayout.tab_installations'), multi: false, empty: t('settings_java.no_java_found_the_right_one'), onSelect: (sel) => bar.update(sel),
    columns: [
      { label: t('prismlayout.version'), cell: (j) => j.version },
      { label: t('prismlayout.col_major'), cell: (j) => String(j.major), cls: 'tnum' },
      { label: t('prismlayout.col_arch'), cell: (j) => j.arch },
      { label: t('prismlayout.col_vendor'), cell: (j) => j.vendor ?? '' },
      { label: t('prismlayout.col_path'), cell: (j) => h('code', {}, j.path) },
      { label: t('prismlayout.col_type'), cell: (j) => (j.managed ? t('settings_java.installed_here') : t('settings_java.system')) },
    ] });
  const load = () => api.list_java().then((rows) => list.set(rows), fail);
  const download = () => {
    let major = MAJORS[0];
    const pick = h('select', { class: 'input pl-field', dataset: { key: 'java-major' }, onchange: (e) => { major = Number(e.target.value); } }, MAJORS.map((m) => h('option', { value: m }, t('settings_java.java_m', { m }))));
    const dlg = openDialog({ title: t('prismlayout.java_downloader'), label: t('prismlayout.java_downloader'), body: h('div', { class: 'pl-stack' }, h('p', {}, t('settings_java.each_minecraft_version_asks_for_one')), formRow(t('prismlayout.version'), pick, { id: 'pl-java-major' })),
      actions: [pushButton(t('prismlayout.download'), () => { dlg.close(); api.install_java(major).catch(fail); }, { class: 'pl-button pl-default', dataset: { key: 'java-download-ok' } }), pushButton(t('common.cancel'), () => dlg.close())] });
  };
  const bar = actionBar([
    { key: 'java-download', label: t('prismlayout.download'), icon: 'download', run: download },
    { key: 'java-remove', label: t('prismlayout.remove'), icon: 'trash-2', when: (sel) => sel[0]?.managed === true, run: ([j]) => api.remove_java(j.id).then(load, fail) },
    { key: 'java-refresh', label: t('prismlayout.refresh'), icon: 'refresh-cw', run: load },
  ]);
  const watch = store.select((s) => Object.values(s.tasks).filter((x) => x.name.startsWith('Installing Java') && x.finished).length,   // i18n-ok: backend task name, not shown
    () => { if (list.el.isConnected) load(); else watch(); });
  load();
  const general = h('div', { class: 'pl-stack', hidden: true },
    groupBox(t('prismlayout.java_installation'), off(t('prismlayout.auto_detect_java')), formRow(t('prismlayout.java_executable'), field(), { na: true }), off(t('prismlayout.auto_download_java')), off(t('prismlayout.skip_java_checks'))),
    groupBox(t('prismlayout.memory'), formRow(t('prismlayout.min_memory'), field(), { na: true }), formRow(t('prismlayout.max_memory'), field(), { na: true })),
    groupBox(t('prismlayout.java_arguments'), h('textarea', { class: 'input pl-field pl-area', disabled: true, title: NA() })),
    h('p', { class: 'pl-note' }, t('prismlayout.java_per_instance_note')));
  const installs = actionPage([list.el], bar, 'java');
  const tabs = h('div', { class: 'pl-tabs', role: 'tablist' }, [['general', t('prismlayout.tab_general'), general], ['installs', t('prismlayout.tab_installations'), installs]].map(([id, label, el]) =>
    h('button', { class: 'pl-tab', type: 'button', role: 'tab', 'aria-selected': String(id === 'installs'), dataset: { tab: id, key: `java-tab-${id}` },
      onclick: (e) => { general.hidden = id !== 'general'; installs.hidden = id !== 'installs'; for (const b of e.currentTarget.parentElement.children) b.setAttribute('aria-selected', String(b === e.currentTarget)); } }, label)));
  return h('div', { class: 'pl-stack pl-fill' }, tabs, general, installs);
}

// Prism's AccountListPage: the accounts table and its toolbar. VortexMC's Ely.by and sign-out come after Prism's actions.
export function accountsPage() {
  const data = () => store.get().accounts;
  const list = table({ key: (a) => a.id, label: t('routes.accounts'), multi: false, empty: t('prismlayout.no_accounts'), onSelect: (sel) => bar.update(sel), onActivate: (a) => setDefault([a]),
    columns: [
      { label: t('prismlayout.col_default'), cell: (a) => (a.id === data().active ? icon('check', 16) : ''), cls: 'pl-col-check' },
      { label: t('prismlayout.col_username'), cell: (a) => a.name },
      { label: t('prismlayout.col_type'), cell: (a) => accountTypeName(a) },
      { label: t('prismlayout.col_status'), cell: (a) => (a.needs_login ? t('prismlayout.status_expired') : a.type === 'offline' ? t('prismlayout.status_offline') : t('prismlayout.status_ready')) },
    ] });
  const draw = () => { const sel = list.selected().map((a) => a.id); list.set(data().accounts); list.select(sel.length ? sel : [data().active].filter(Boolean)); };
  const refreshFrom = (accounts) => { if (accounts) store.set({ accounts }); };
  const setDefault = ([a]) => api.set_active_account(a.id).then(refreshFrom, fail);
  const microsoft = () => store.get().info.features?.microsoft_login;
  const rows = () => import('../../pages/accounts/rows.js');
  const bar = actionBar([
    { key: 'add-microsoft', label: t('prismlayout.add_microsoft'), icon: 'plus', when: () => Boolean(microsoft()), tip: microsoft() ? null : t('prismlayout.microsoft_later'),
      run: () => import('../../components/login.js').then((m) => m.signIn()).catch(fail) },
    { key: 'add-offline', label: t('prismlayout.add_offline'), icon: 'plus', run: () => offlineDialog() },
    { key: 'refresh', label: t('prismlayout.refresh'), icon: 'refresh-cw', na: true },
    { key: 'remove', label: t('prismlayout.remove'), icon: 'trash-2', when: (sel) => sel.length === 1, run: ([a]) => rows().then((m) => m.removeAccount(a)).catch(fail) },
    { separator: true },
    { key: 'set-default', label: t('prismlayout.set_default'), icon: 'check', when: (sel) => sel.length === 1 && sel[0].id !== data().active, run: setDefault },
    { key: 'no-default', label: t('prismlayout.no_default'), icon: 'square', na: true },
    { key: 'skins', label: t('prismlayout.manage_skins'), icon: 'palette', when: (sel) => sel.length === 1, run: ([a]) => setDefault([a]).then(() => { location.hash = '#/skin'; }) },
    { separator: true },
    { key: 'move-up', label: t('prismlayout.move_up'), icon: 'chevron-up', na: true },
    { key: 'move-down', label: t('prismlayout.move_down'), icon: 'chevron-down', na: true },
    { group: t('prismlayout.vortex_group') },
    { key: 'add-elyby', label: t('prismlayout.add_elyby'), icon: 'plus', run: () => import('../../components/elyby_login.js').then((m) => m.signInElyby()).catch(fail) },
    { key: 'sign-in-again', label: t('prismlayout.sign_in_again'), icon: 'refresh-cw', when: (sel) => sel.length === 1 && sel[0].needs_login, run: ([a]) => rows().then((m) => m.signInAgain(a)).catch(fail) },
    { key: 'sign-out', label: t('prismlayout.sign_out'), icon: 'external-link', when: (sel) => sel.length === 1 && sel[0].type !== 'offline' && !sel[0].needs_login, run: ([a]) => rows().then((m) => m.signOutAccount(a)).catch(fail) },
  ]);
  const watch = store.select((s) => s.accounts, () => { if (list.el.isConnected) draw(); else watch(); });
  draw();
  return actionPage([list.el, h('p', { class: 'pl-note' }, t('prismlayout.accounts_note'))], bar, 'accounts');
}

// Prism's "Choose Offline Name".
export function offlineDialog() {
  const name = field({ maxlength: 16, placeholder: t('prismlayout.col_username'), 'aria-label': t('prismlayout.col_username'), dataset: { key: 'offline-name' } });
  const note = h('p', { class: 'pl-note', role: 'status' }, t('prismlayout.offline_text'));
  const ok = pushButton(t('prismlayout.ok'), async () => {
    const v = name.value.trim();
    if (!v) { name.focus(); return; }      // the backend checks the rest and says what is wrong
    try { store.set({ accounts: await api.add_offline_account(v) }); dlg.close(); } catch (e) { note.textContent = e.message; }
  }, { class: 'pl-button pl-default', dataset: { key: 'offline-ok' } });
  name.addEventListener('keydown', (e) => { if (e.key === 'Enter') { e.preventDefault(); ok.click(); } });   // i18n-ok: key name
  const dlg = openDialog({ title: t('prismlayout.offline_title'), label: t('prismlayout.offline_title'), body: h('div', { class: 'pl-stack' }, note, name, off(t('prismlayout.allow_invalid'))), actions: [ok, pushButton(t('common.cancel'), () => dlg.close())] });
  dlg.el.dataset.plSize = 'offline-name';
  return dlg;
}

