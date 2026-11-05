// Per-instance settings. Each field saves on change.
import { api } from '../../api.js';
import { h } from '../../components/dom.js';
import { field } from '../../components/controls.js';
import { toast } from '../../components/toast.js';
import { confirmRisks } from '../../components/risk.js';
import { t } from '../../i18n.js';

export function settingsCard(instance, onSaved) {
  const save = async (patch, input, restore) => {
    try {
      try {
        onSaved(await api.update_instance(instance.id, patch));
      } catch (e) {
        if (e.code !== 'confirm_required') throw e;
        // Custom Java and raw JVM arguments run code: the backend asks first, and only an explicit yes saves them.
        if (!(await confirmRisks(e.details.risks))) { if (input) input.value = restore; return; }
        onSaved(await api.update_instance(instance.id, patch, true));
      }
    } catch (e) {
      toast.error(e.message);
      if (input) input.value = restore;
    }
  };
  const text = (key, label, placeholder = '') => {
    let last = instance[key] ?? '';
    return h('input', { class: 'input wide', type: 'text', value: last, placeholder, 'aria-label': label,
      onchange: (e) => { const v = e.target.value; save({ [key]: v }, e.target, last); last = v; } });
  };
  const number = (key, label, parse) => {
    let last = instance[key] || '';
    return h('input', { class: 'input short', type: 'number', value: last, placeholder: t('common.default'), 'aria-label': label,
      onchange: (e) => { save({ [key]: parse(e.target.value) }, e.target, last); last = e.target.value; } });
  };
  const px = (v) => (v === '' ? 0 : Math.round(Number(v)));
  const size = field(t('instance_settings.window_size'), h('div', { class: 'row' }, number('width', t('instance_settings.window_width'), px), h('span', { class: 'dim' }, '×'), number('height', t('instance_settings.window_height'), px)), t('instance_settings.leave_empty_for_the_game_default'));
  if (instance.type === 'horizon') {  // a native game: no heap, Java or JVM flags
    return h('section', { class: 'card' }, h('h2', { class: 'section-title' }, t('common.settings')),
      h('div', { class: 'settings-body' }, field(t('common.name'), text('name', t('common.name'))), size));
  }
  return h('section', { class: 'card' }, h('h2', { class: 'section-title' }, t('common.settings')),
    h('div', { class: 'settings-body' },
      field(t('common.name'), text('name', t('common.name'))),
      field(t('instance_settings.memory_mb'), number('memory_mb', t('instance_settings.memory_in_mb'), (v) => Math.round(Number(v))), t('instance_settings.upper_limit_of_the_java_heap')),
      size,
      field(t('instance_settings.java_path'), text('java_path', t('instance_settings.java_path'), t('instance_settings.automatic')), t('instance_settings.leave_empty_to_use_the_java')),
      field(t('instance_settings.jvm_arguments'), text('jvm_args', t('instance_settings.jvm_arguments'), t('instance_settings.use_the_version_defaults')), t('instance_settings.replace_the_version_s_default_tuning'))));
}
