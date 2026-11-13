// Per-instance settings, as a sheet: what a setting does on the left, the control on the right. Each saves on change.
import { api } from '../../api.js';
import { h } from '../../components/dom.js';
import { select } from '../../components/controls.js';
import { numberStepper } from '../../components/inputs.js';
import { button } from '../../components/ui.js';
import { toast } from '../../components/toast.js';
import { confirmRisks } from '../../components/risk.js';
import { store } from '../../store.js';
import { allPresets, bindPreset, bindingKey, isInstanceLook } from '../../preset_engine.js';
import { t } from '../../i18n.js';

const WINDOW_MAX = 16384;
const MEMORY_MIN = 512;
const MEMORY_STEP = 256;
const MEMORY_MAX = 1048576;

export const sheetRow = (label, hint, control) => h('div', { class: 'sheet-row' },
  h('div', { class: 'sheet-label' }, h('span', {}, label), hint ? h('span', { class: 'dim' }, hint) : null), h('div', { class: 'sheet-control' }, control));
export const sheet = (title, ...rows) => h('div', { class: 'sheet' }, h('h3', {}, title), rows);

// A preset this instance wears while its page is open. Choosing "Current look" removes the binding.
export function presetRow(instance) {
  const ui = store.get().config.ui;
  return sheetRow(t('appearance.instance_preset'), t('appearance.instance_preset_hint'), select({ name: 'instance-preset', label: t('appearance.instance_preset'), value: ui.instance_presets[bindingKey(instance.id)] ?? '',
    options: [['', t('appearance.current_look')], ...allPresets(ui).map((p) => [p.id, p.name]), ...ui.presets.filter((p) => isInstanceLook(p) && p.id === ui.instance_presets[bindingKey(instance.id)]).map((p) => [p.id, p.name])], onChange: (id) => bindPreset(instance.id, id) }));
}

export function settingsCard(instance, onSaved) {
  const save = async (patch, restore) => {
    try {
      try {
        onSaved(await api.update_instance(instance.id, patch));
      } catch (e) {
        if (e.code !== 'confirm_required') throw e;
        // Custom Java and raw JVM arguments run code: the backend asks first, and only an explicit yes saves them.
        if (!(await confirmRisks(e.details.risks))) { restore?.(); return; }
        onSaved(await api.update_instance(instance.id, patch, true));
      }
    } catch (e) {
      toast.error(e.message);
      restore?.();
    }
  };
  const text = (key, label, placeholder = '') => {
    let last = instance[key] ?? '';
    return h('input', { class: 'input wide', type: 'text', value: last, placeholder, 'aria-label': label, dataset: { key: `instance-${key}` },
      onchange: (e) => { const v = e.target.value; const was = last; last = v; save({ [key]: v }, () => { e.target.value = was; last = was; }); } });
  };
  const size = (key, label) => numberStepper({ name: `instance-${key}`, label, min: 0, max: WINDOW_MAX, step: 10, value: instance[key] || 0, unit: 'px', blank: true, snap: false, placeholder: t('common.default'),
    onChange: (v) => save({ [key]: Math.round(v) }) });
  const windowSize = sheetRow(t('instance_settings.window_size'), t('instance_settings.leave_empty_for_the_game_default'),
    h('div', { class: 'row' }, size('width', t('instance_settings.window_width')), h('span', { class: 'dim' }, t('instance_settings.by')), size('height', t('instance_settings.window_height'))));
  const nameRow = sheetRow(t('common.name'), null, text('name', t('common.name')));
  const general = sheet(t('instance_settings.general'), nameRow, windowSize, presetRow(instance));
  if (instance.type === 'horizon') return h('section', { class: 'card inst-sheet' }, general);   // a native game: no heap, Java or JVM flags
  return h('section', { class: 'card inst-sheet' }, general,
    sheet(t('instance_settings.java'),
      sheetRow(t('instance_settings.memory_mb'), t('instance_settings.upper_limit_of_the_java_heap'), numberStepper({ name: 'instance-memory_mb', label: t('instance_settings.memory_in_mb'), min: MEMORY_MIN, max: MEMORY_MAX, step: MEMORY_STEP, value: instance.memory_mb, unit: 'MB', snap: false, onChange: (v) => save({ memory_mb: Math.round(v) }) })),
      sheetRow(t('instance_settings.java_path'), t('instance_settings.leave_empty_to_use_the_java'), text('java_path', t('instance_settings.java_path'), t('instance_settings.automatic'))),
      sheetRow(t('instance_settings.jvm_arguments'), t('instance_settings.replace_the_version_s_default_tuning'), text('jvm_args', t('instance_settings.jvm_arguments'), t('instance_settings.use_the_version_defaults')))));
}

export const dangerCard = (remove) => h('section', { class: 'card inst-danger' },
  h('div', {}, h('h3', {}, t('instance_settings.delete_title')), h('p', { class: 'dim' }, t('instance_settings.delete_text'))),
  button({ label: t('instance_settings.delete_action'), icon: 'trash-2', variant: 'danger-quiet', onclick: remove }));
