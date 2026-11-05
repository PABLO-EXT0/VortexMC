// Gallery > Controls: buttons, fields, selection controls, tabs, chips, tooltips.
import { h } from '../../components/dom.js';
import { button, iconButton, chip, tooltip } from '../../components/ui.js';
import { checkbox, formField, radioGroup, segmented, select, slider, tabs, toggle } from '../../components/controls.js';
import { block } from './foundations.js';
import { t } from '../../i18n.js';

const noop = () => {};
const label = (text) => h('div', { class: 't-eyebrow' }, text);

function buttons() {
  const variants = ['primary', 'secondary', 'ghost', 'danger'];
  const row = (props) => h('div', { class: 'row' }, variants.map((v) => button({ label: v, variant: v, ...props })));
  return block(t('design_controls.buttons'), t('design_controls.hover_press_and_focus_them_to'),
    label(t('common.default')), row({}), label(t('design_controls.with_icon')), row({ icon: 'download' }),
    label(t('design_controls.disabled')), row({ disabled: true }), label(t('design_controls.loading')), row({ busy: true }),
    label(t('design_controls.sizes')), h('div', { class: 'row' }, ['sm', 'md', 'lg'].map((s) => button({ label: t('design_controls.size_s', { s }), size: s, variant: 'primary' }))),
    label(t('design_controls.icon_only_with_tooltip')), h('div', { class: 'row' },
      iconButton({ icon: 'settings', label: t('common.settings'), tip: true }), iconButton({ icon: 'copy', label: t('design_controls.copy'), variant: 'secondary', tip: true }),
      iconButton({ icon: 'trash-2', label: t('common.delete'), variant: 'danger', tip: true })),
    label(t('design_controls.group')), h('div', { class: 'btn-group' }, button({ label: t('design_controls.day') }), button({ label: t('design_controls.week') }), button({ label: t('design_controls.month') })));
}

function inputs() {
  const state = (text, control) => h('div', { class: 'field' }, h('label', {}, text), control);
  return block(t('design_controls.text_fields'), t('design_controls.edges_are_3_1_errors_say'),
    h('div', { class: 'gx-form' },
      state(t('common.default'), h('input', { class: 'input', 'aria-label': t('design_controls.example_field'), placeholder: t('common.instance_name') })),
      state(t('design_controls.with_value'), h('input', { class: 'input', 'aria-label': t('design_controls.example_field'), value: t('design_controls.example_value') })),
      state(t('design_controls.read_only'), h('input', { class: 'input', 'aria-label': t('design_controls.example_field'), value: t('design_controls.cannot_change'), readonly: true })),
      state(t('design_controls.disabled'), h('input', { class: 'input', 'aria-label': t('design_controls.example_field'), value: t('design_controls.disabled'), disabled: true })),
      formField({ label: t('design_controls.error'), id: 'gx-err', control: h('input', { class: 'input', value: 'a/b' }), error: t('design_controls.names_cannot_contain_slashes') }),
      formField({ label: t('design_controls.with_hint'), id: 'gx-hint', control: h('input', { class: 'input', placeholder: '4096' }), hint: t('design_controls.in_megabytes') }),
      state(t('design_controls.select'), select({ name: 'gx-select', label: t('design_controls.select'), value: 'b', options: [['a', t('common.fabric')], ['b', t('design_controls.quilt')], ['c', t('design_controls.neoforge')]], onChange: noop })),
      state(t('design_controls.textarea'), h('textarea', { class: 'textarea', placeholder: t('design_controls.jvm_arguments') }))));
}

function selection() {
  return block(t('design_controls.selection'),
    h('div', { class: 'gx-form' },
      h('div', { class: 'stack' }, label(t('design_controls.checkbox')),
        checkbox({ name: 'gx-c1', label: t('design_controls.checked'), checked: true, onChange: noop }), checkbox({ name: 'gx-c2', label: t('design_controls.unchecked'), checked: false, onChange: noop }),
        checkbox({ name: 'gx-c3', label: t('design_controls.disabled'), checked: true, disabled: true, onChange: noop })),
      h('div', { class: 'stack' }, label(t('design_controls.radio')),
        radioGroup({ name: 'gx-r', label: t('design_controls.radio_group'), value: 'a', options: [['a', t('design_controls.release')], ['b', t('design_controls.snapshot')], ['c', t('design_controls.old_versions')]], onChange: noop })),
      h('div', { class: 'stack' }, label(t('common.switch')),
        toggle({ name: 'gx-t1', label: t('design_controls.on'), checked: true, onChange: noop }), toggle({ name: 'gx-t2', label: t('common.off'), checked: false, onChange: noop }),
        toggle({ name: 'gx-t3', label: t('design_controls.disabled'), checked: true, disabled: true, onChange: noop })),
      h('div', { class: 'stack' }, label(t('design_controls.slider')), slider({ name: 'gx-s', label: t('design_controls.slider'), min: 0, max: 100, value: 40, onCommit: noop })),
      h('div', { class: 'stack' }, label(t('design_controls.segmented')),
        segmented({ name: 'gx-seg', label: t('design_controls.segmented'), value: 'b', options: [['a', t('design_controls.sidebar')], ['b', t('design_controls.top_tabs')]], onChange: noop }))));
}

function navigation() {
  const panel = h('p', { class: 'dim', id: 'gx-tabs-panel' }, t('design_controls.overview'));
  const shown = { overview: t('design_controls.overview'), mods: t('common.mods'), worlds: t('design_controls.worlds') };
  return block(t('design_controls.tabs_and_chips'),
    tabs({ name: 'gx-tabs', panel, label: t('design_controls.example_tabs'), value: 'overview', items: [['overview', t('design_controls.overview')], ['mods', t('common.mods')], ['worlds', t('design_controls.worlds')], ['logs', t('design_controls.logs'), true]], onChange: (id) => { panel.textContent = shown[id]; } }),
    panel,
    h('div', { class: 'row' }, chip({ label: t('common.fabric'), pressed: true, onclick: (e) => e.currentTarget.setAttribute('aria-pressed', String(e.currentTarget.getAttribute('aria-pressed') !== 'true')) }),
      chip({ label: t('design_controls.quilt'), onclick: (e) => e.currentTarget.setAttribute('aria-pressed', String(e.currentTarget.getAttribute('aria-pressed') !== 'true')) }),
      h('span', { class: 'tip' }, h('span', { class: 'dim' }, t('design_controls.hover_for_a_tip')), h('span', { class: 'tip-text', role: 'tooltip' }, t('design_controls.tooltips_appear_on_hover_and_focus')))),
    tooltip(button({ label: t('design_controls.hover_or_focus_me') }), t('design_controls.tooltip_text')));
}

export default () => [buttons(), inputs(), selection(), navigation()];
