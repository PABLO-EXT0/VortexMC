// Gallery > Controls: buttons, fields, selection controls, tabs, chips, tooltips.
import { h } from '../../components/dom.js';
import { button, iconButton, chip, tooltip } from '../../components/ui.js';
import { checkbox, formField, radioGroup, segmented, select, slider, tabs, toggle } from '../../components/controls.js';
import { block } from './foundations.js';

const noop = () => {};
const label = (text) => h('div', { class: 't-eyebrow' }, text);

function buttons() {
  const variants = ['primary', 'secondary', 'ghost', 'danger'];
  const row = (props) => h('div', { class: 'row' }, variants.map((v) => button({ label: v, variant: v, ...props })));
  return block('Buttons', 'Hover, press and focus them to see the other states.',
    label('Default'), row({}), label('With icon'), row({ icon: 'download' }),
    label('Disabled'), row({ disabled: true }), label('Loading'), row({ busy: true }),
    label('Sizes'), h('div', { class: 'row' }, ['sm', 'md', 'lg'].map((s) => button({ label: `Size ${s}`, size: s, variant: 'primary' }))),
    label('Icon only, with tooltip'), h('div', { class: 'row' },
      iconButton({ icon: 'settings', label: 'Settings', tip: true }), iconButton({ icon: 'copy', label: 'Copy', variant: 'secondary', tip: true }),
      iconButton({ icon: 'trash-2', label: 'Delete', variant: 'danger', tip: true })),
    label('Group'), h('div', { class: 'btn-group' }, button({ label: 'Day' }), button({ label: 'Week' }), button({ label: 'Month' })));
}

function inputs() {
  const state = (text, control) => h('div', { class: 'field' }, h('label', {}, text), control);
  return block('Text fields', 'Edges are 3:1. Errors say what is wrong and how to fix it.',
    h('div', { class: 'gx-form' },
      state('Default', h('input', { class: 'input', placeholder: 'Instance name' })),
      state('With value', h('input', { class: 'input', value: 'Survival 1.21' })),
      state('Read only', h('input', { class: 'input', value: 'Cannot change', readonly: true })),
      state('Disabled', h('input', { class: 'input', value: 'Disabled', disabled: true })),
      formField({ label: 'Error', id: 'gx-err', control: h('input', { class: 'input', value: 'a/b' }), error: 'Names cannot contain slashes.' }),
      formField({ label: 'With hint', id: 'gx-hint', control: h('input', { class: 'input', placeholder: '4096' }), hint: 'In megabytes.' }),
      state('Select', select({ name: 'gx-select', label: 'Select', value: 'b', options: [['a', 'Fabric'], ['b', 'Quilt'], ['c', 'NeoForge']], onChange: noop })),
      state('Textarea', h('textarea', { class: 'textarea', placeholder: 'JVM arguments' }))));
}

function selection() {
  return block('Selection',
    h('div', { class: 'gx-form' },
      h('div', { class: 'stack' }, label('Checkbox'),
        checkbox({ name: 'gx-c1', label: 'Checked', checked: true, onChange: noop }), checkbox({ name: 'gx-c2', label: 'Unchecked', checked: false, onChange: noop }),
        checkbox({ name: 'gx-c3', label: 'Disabled', checked: true, disabled: true, onChange: noop })),
      h('div', { class: 'stack' }, label('Radio'),
        radioGroup({ name: 'gx-r', label: 'Radio group', value: 'a', options: [['a', 'Release'], ['b', 'Snapshot'], ['c', 'Old versions']], onChange: noop })),
      h('div', { class: 'stack' }, label('Switch'),
        toggle({ name: 'gx-t1', label: 'On', checked: true, onChange: noop }), toggle({ name: 'gx-t2', label: 'Off', checked: false, onChange: noop }),
        toggle({ name: 'gx-t3', label: 'Disabled', checked: true, disabled: true, onChange: noop })),
      h('div', { class: 'stack' }, label('Slider'), slider({ name: 'gx-s', label: 'Slider', min: 0, max: 100, value: 40, onCommit: noop })),
      h('div', { class: 'stack' }, label('Segmented'),
        segmented({ name: 'gx-seg', label: 'Segmented', value: 'b', options: [['a', 'Sidebar'], ['b', 'Top tabs']], onChange: noop }))));
}

function navigation() {
  const panel = h('p', { class: 'dim' }, 'Overview');
  const shown = { overview: 'Overview', mods: 'Mods', worlds: 'Worlds' };
  return block('Tabs and chips',
    tabs({ name: 'gx-tabs', label: 'Example tabs', value: 'overview', items: [['overview', 'Overview'], ['mods', 'Mods'], ['worlds', 'Worlds'], ['logs', 'Logs', true]], onChange: (id) => { panel.textContent = shown[id]; } }),
    panel,
    h('div', { class: 'row' }, chip({ label: 'Fabric', pressed: true, onclick: (e) => e.currentTarget.setAttribute('aria-pressed', String(e.currentTarget.getAttribute('aria-pressed') !== 'true')) }),
      chip({ label: 'Quilt', onclick: (e) => e.currentTarget.setAttribute('aria-pressed', String(e.currentTarget.getAttribute('aria-pressed') !== 'true')) }),
      h('span', { class: 'tip' }, h('span', { class: 'dim' }, 'Hover for a tip'), h('span', { class: 'tip-text', role: 'tooltip' }, 'Tooltips appear on hover and focus'))),
    tooltip(button({ label: 'Hover or focus me' }), 'Tooltip text'));
}

export default () => [buttons(), inputs(), selection(), navigation()];
