// Prism's instance Settings page: "Open Global Settings", then a tab bar (General, Java, Tweaks, Custom Commands,
// Environment Variables) of group boxes. The values VortexMC keeps per instance (window size, Java path, memory, JVM
// arguments) work and save when you leave the field; the rest is shown disabled. A "VortexMC" tab holds what Prism has no
// place for: the name, the look bound to this instance, and deleting it.
import { api } from '../../api.js';
import { h } from '../../components/dom.js';
import { confirmRisks } from '../../components/risk.js';
import { toast } from '../../components/toast.js';
import { t } from '../../i18n.js';
import { NA, check, field, formRow, groupBox, pushButton } from './kit.js';

const WINDOW_MAX = 16384;            // pages/instance/settings.js
const MEMORY_MIN = 512;
const MEMORY_MAX = 1048576;

export function instanceSettingsPage(ctx) {
  const { instance } = ctx;
  const horizon = instance.type === 'horizon';
  async function save(patch, restore) {
    try {
      try { Object.assign(instance, await api.update_instance(instance.id, patch)); }
      catch (e) {
        if (e.code !== 'confirm_required') throw e;
        if (!(await confirmRisks(e.details.risks))) { restore(); return; }       // custom Java and JVM flags run code: asked first
        Object.assign(instance, await api.update_instance(instance.id, patch, true));
      }
      ctx.redraw();
    } catch (e) { toast.error(e.message); restore(); }
  }
  const number = (key, { min, max, label, blank = false }) => {
    let last = instance[key] || '';
    const input = field({ type: 'number', min, max, step: 1, value: last, placeholder: blank ? t('common.default') : '', 'aria-label': label, dataset: { key: `pl-${key}` }, class: 'input pl-field pl-number' });
    input.addEventListener('change', () => {
      const raw = input.value.trim();
      const v = raw === '' && blank ? 0 : Math.round(Number(raw));
      if (!Number.isFinite(v) || (v !== 0 || !blank) && (v < min || v > max)) { toast.error(t('prismlayout.number_range', { min, max })); input.value = last; return; }
      const was = last; last = v || '';
      save({ [key]: v }, () => { input.value = was; last = was; });
    });
    return input;
  };
  const text = (key, label, placeholder = '') => {
    let last = instance[key] ?? '';
    const input = field({ value: last, placeholder, 'aria-label': label, dataset: { key: `pl-${key}` } });
    input.addEventListener('change', () => { const was = last; last = input.value; save({ [key]: input.value }, () => { input.value = was; last = was; }); });
    return input;
  };
  const off = (label) => check(label, { na: true });

  const general = h('div', { class: 'pl-stack' },
    groupBox(t('prismlayout.game_window'),
      off(t('prismlayout.start_maximized')),
      formRow(t('prismlayout.window_size'), h('div', { class: 'pl-row-fields' },
        number('width', { min: 1, max: WINDOW_MAX, label: t('instance_settings.window_width'), blank: true }), h('span', {}, '×'),
        number('height', { min: 1, max: WINDOW_MAX, label: t('instance_settings.window_height'), blank: true }), h('span', { class: 'pl-note' }, t('prismlayout.pixels')))),
      off(t('prismlayout.hide_launcher_on_open')), off(t('prismlayout.quit_on_close'))),
    groupBox(t('prismlayout.console_window'), off(t('prismlayout.console_on_launch')), off(t('prismlayout.console_on_crash')), off(t('prismlayout.console_hide_on_quit'))),
    groupBox(t('prismlayout.game_time'), off(t('prismlayout.show_time')), off(t('prismlayout.record_time'))),
    groupBox(t('prismlayout.override_account'), formRow(t('prismlayout.account_label'), h('select', { class: 'input pl-field' }), { na: true })),
    groupBox(t('prismlayout.auto_join'), off(t('prismlayout.auto_join_world')), off(t('prismlayout.auto_join_server'))));
  const javaTab = horizon ? h('p', { class: 'pl-note pl-pad' }, t('prismlayout.horizon_no_java')) : h('div', { class: 'pl-stack' },
    groupBox(t('prismlayout.java_installation'),
      formRow(t('prismlayout.java_executable'), h('div', { class: 'pl-row-fields' }, text('java_path', t('instance_settings.java_path'), t('instance_settings.automatic')),
        pushButton(t('prismlayout.browse'), null, { disabled: true, title: NA() }), pushButton(t('prismlayout.detect'), null, { disabled: true, title: NA() })), { id: 'pl-java-path' }),
      off(t('prismlayout.auto_detect_java')), off(t('prismlayout.skip_java_checks'))),
    groupBox(t('prismlayout.memory'),
      formRow(t('prismlayout.min_memory'), field({ placeholder: t('common.default') }), { na: true }),
      formRow(t('prismlayout.max_memory'), h('div', { class: 'pl-row-fields' }, number('memory_mb', { min: MEMORY_MIN, max: MEMORY_MAX, label: t('instance_settings.memory_in_mb') }), h('span', { class: 'pl-note' }, t('prismlayout.mib_xmx')))),
      formRow(t('prismlayout.permgen'), field({ placeholder: t('common.default') }), { na: true })),
    groupBox(t('prismlayout.java_arguments'), text('jvm_args', t('instance_settings.jvm_arguments'), t('instance_settings.use_the_version_defaults'))));
  const vortex = h('div', { class: 'pl-vortex-host' });
  const tabs = [
    ['general', t('prismlayout.tab_general'), general],
    ['java', t('prismlayout.tab_java'), javaTab],
    ['tweaks', t('prismlayout.tab_tweaks'), null],
    ['commands', t('prismlayout.tab_commands'), null],
    ['env', t('prismlayout.tab_env'), null],
    ['vortex', t('prismlayout.vortex_group'), vortex],
  ];
  const panels = h('div', { class: 'pl-tabpanels' });
  const bar = h('div', { class: 'pl-tabs', role: 'tablist' });
  let vortexBuilt = false;
  function show(id) {
    for (const [key, , el] of tabs) if (el) el.hidden = key !== id;
    for (const b of bar.children) { const on = b.dataset.tab === id; b.setAttribute('aria-selected', String(on)); b.tabIndex = on ? 0 : -1; }
    if (id === 'vortex' && !vortexBuilt) {
      vortexBuilt = true;
      import('../../pages/instance/settings.js').then((m) => vortex.replaceChildren(m.settingsCard(instance, (saved) => { Object.assign(instance, saved); ctx.redraw(); }), m.dangerCard(ctx.plate.remove)));
    }
  }
  for (const [id, label, el] of tabs) {
    bar.append(h('button', { class: 'pl-tab', type: 'button', role: 'tab', disabled: !el, title: el ? null : NA(), 'aria-selected': 'false', dataset: { tab: id, key: `isettings-${id}` }, onclick: () => show(id) }, label));
    if (el) panels.append(el);
  }
  bar.addEventListener('keydown', (e) => {
    const live = [...bar.children].filter((b) => !b.disabled);
    const at = live.indexOf(document.activeElement);
    const to = { ArrowRight: at + 1, ArrowLeft: at - 1 }[e.key];   // i18n-ok: key names
    if (to != null && live[to]) { e.preventDefault(); live[to].focus(); show(live[to].dataset.tab); }
  });
  show('general');
  const el = h('div', { class: 'pl-stack', dataset: { pane: 'settings' } },
    h('a', { class: 'pl-commandlink', href: '#/settings', dataset: { key: 'open-global' } }, t('prismlayout.open_global_settings')), bar, panels);
  return { el, refresh: () => {} };
}
