// Per-instance settings. Each field saves on change.
import { api } from '../../api.js';
import { h } from '../../components/dom.js';
import { field } from '../../components/controls.js';
import { toast } from '../../components/toast.js';

export function settingsCard(instance, onSaved) {
  const save = async (patch, input, restore) => {
    try {
      onSaved(await api.update_instance(instance.id, patch));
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
    return h('input', { class: 'input short', type: 'number', value: last, placeholder: 'Default', 'aria-label': label,
      onchange: (e) => { save({ [key]: parse(e.target.value) }, e.target, last); last = e.target.value; } });
  };
  const px = (v) => (v === '' ? 0 : Math.round(Number(v)));
  const size = field('Window size', h('div', { class: 'row' }, number('width', 'Window width', px), h('span', { class: 'dim' }, '×'), number('height', 'Window height', px)), 'Leave empty for the game default.');
  if (instance.type === 'horizon') {  // a native game: no heap, Java or JVM flags
    return h('section', { class: 'card' }, h('h2', { class: 'section-title' }, 'Settings'),
      h('div', { class: 'settings-body' }, field('Name', text('name', 'Name')), size));
  }
  return h('section', { class: 'card' }, h('h2', { class: 'section-title' }, 'Settings'),
    h('div', { class: 'settings-body' },
      field('Name', text('name', 'Name')),
      field('Memory (MB)', number('memory_mb', 'Memory in MB', (v) => Math.round(Number(v))), 'Upper limit of the Java heap.'),
      size,
      field('Java path', text('java_path', 'Java path', 'Automatic'), 'Leave empty to use the Java this version asks for.'),
      field('JVM arguments', text('jvm_args', 'JVM arguments', 'Use the version defaults'), 'Replace the version\'s default tuning flags. Memory stays controlled above.')));
}
