// Gallery > Controls: checkbox, radio, switch, slider, segmented, tabs, color picker, dropzone.
import { h } from '../../components/dom.js';
import { checkbox, radioGroup, segmented, slider, swapPanel, tabs, toggle } from '../../components/controls.js';
import { colorField, colorPicker } from '../../components/colorpicker.js';
import { dropzone } from '../../components/dropzone.js';
import { toast } from '../../components/toast.js';
import { formatMemory } from '../../components/format.js';
import { block, caption, force, noop, states } from './kit.js';
import { t } from '../../i18n.js';

let n = 0;

function selection() {
  const box = (extra) => checkbox({ name: `gx-c-${++n}`, label: t('gx.include_configs'), checked: false, onChange: noop, ...extra });
  const sw = (extra) => toggle({ name: `gx-t-${++n}`, label: t('gx.minimize_while_playing'), checked: false, onChange: noop, ...extra });
  const badBox = box({ checked: false });
  badBox.querySelector('input').setAttribute('aria-invalid', 'true');
  return block(t('gx.selection'), t('gx.selection_note'),
    caption(t('gx.checkbox')),
    states([[t('gx.state_off'), box()], [t('gx.state_on'), box({ checked: true })], [t('gx.state_mixed'), box({ indeterminate: true })],
      [t('gx.state_hover'), force(box(), 'is-hover')], [t('gx.state_focus'), force(box({ checked: true }), 'is-focus')],
      [t('gx.state_disabled'), box({ checked: true, disabled: true })], [t('gx.state_error'), badBox]]),
    caption(t('gx.switch')),
    states([[t('gx.state_off'), sw()], [t('gx.state_on'), sw({ checked: true })], [t('gx.state_pressed'), force(sw({ checked: true }), 'is-active')],
      [t('gx.state_focus'), force(sw(), 'is-focus')], [t('gx.state_disabled'), sw({ checked: true, disabled: true })]]),
    h('div', { class: 'gx-form' },
      h('div', { class: 'stack' }, caption(t('gx.radio')),
        radioGroup({ name: 'gx-r', label: t('gx.version_type'), value: 'release', options: [['release', t('gx.release')], ['snapshot', t('gx.snapshot')], ['old', t('gx.old_versions'), true]], onChange: noop })),
      h('div', { class: 'stack' }, caption(t('gx.with_hint')),
        checkbox({ name: 'gx-c-hint', label: t('gx.keep_worlds'), hint: t('gx.keep_worlds_hint'), checked: true, onChange: noop }))));
}

function sliders() {
  return block(t('gx.sliders'), t('gx.sliders_note'),
    h('div', { class: 'gx-form' },
      h('div', { class: 'stack' }, caption(t('common.memory')),
        slider({ name: 'gx-s1', label: t('common.memory'), min: 1024, max: 16384, step: 512, value: 6144, format: formatMemory, onCommit: noop })),
      h('div', { class: 'stack' }, caption(t('gx.glass_intensity')),
        slider({ name: 'gx-s2', label: t('gx.glass_intensity'), min: 0, max: 100, value: 60, unit: '%', onCommit: noop })),
      h('div', { class: 'stack' }, caption(t('gx.state_disabled')),
        slider({ name: 'gx-s3', label: t('gx.glass_intensity'), min: 0, max: 100, value: 30, unit: '%', disabled: true, onCommit: noop }))),
    caption(t('gx.segmented')),
    h('div', { class: 'row' },
      segmented({ name: 'gx-seg', label: t('gx.layout'), value: 'sidebar', options: [['sidebar', t('gx.sidebar')], ['tabs', t('gx.top_tabs')]], onChange: noop }),
      segmented({ name: 'gx-seg2', label: t('gx.density'), value: 'comfortable', options: [['compact', t('gx.compact'), 'list-checks'], ['comfortable', t('gx.comfortable'), 'layers'], ['spacious', t('gx.spacious'), 'box']], onChange: noop }),
      segmented({ name: 'gx-seg3', label: t('gx.density'), value: 'a', disabled: true, options: [['a', t('gx.state_disabled')], ['b', t('gx.compact')]], onChange: noop })));
}

function tabRow() {
  const text = { overview: t('gx.tab_overview_text'), mods: t('gx.tab_mods_text'), worlds: t('gx.tab_worlds_text') };
  const panel = h('div', { class: 'gx-tab-panel', id: 'gx-tabs-panel' }, h('p', { class: 'dim' }, text.overview));
  return block(t('gx.tabs'), t('gx.tabs_note'),
    tabs({ name: 'gx-tabs', panel, label: t('gx.instance_sections'), value: 'overview',
      items: [['overview', t('gx.overview')], ['mods', t('common.mods'), false, 42], ['worlds', t('gx.worlds'), false, 3], ['logs', t('gx.logs'), true]],
      onChange: (id, dir) => { panel.replaceChildren(h('p', { class: 'dim' }, text[id])); swapPanel(panel, dir); } }),
    panel);
}

function pickers() {
  const zone = dropzone({ title: t('gx.drop_skin'), hint: t('gx.drop_skin_hint'), accept: ['image/png', '.png'], maxBytes: 1024 * 1024,
    onFiles: (files) => { toast.info(t('gx.skin_received', { name: files[0].name })); } });
  const busy = dropzone({ title: t('gx.drop_skin'), hint: t('gx.drop_skin_hint'), accept: ['.png'], onFiles: noop });
  busy.state('busy', t('dropzone.reading'));
  const failed = dropzone({ title: t('gx.drop_skin'), hint: t('gx.drop_skin_hint'), accept: ['.png'], onFiles: noop });
  failed.state('error', t('dropzone.wrong_type', { name: 'steve.jpg' }), 'circle-x');
  const field = colorField({ value: '#f7a830', label: t('gx.accent_color'), name: 'gx-color' });
  return block(t('gx.pickers'), t('gx.pickers_note'),
    h('div', { class: 'gx-pickers' },
      h('div', { class: 'stack' }, caption(t('gx.color_picker')), h('div', { class: 'card card-inset gx-cp' }, colorPicker({ value: '#4f9fd8' }).el)),
      h('div', { class: 'stack' }, caption(t('gx.color_field')), h('div', { class: 'row' }, field.el, h('span', { class: 'dim t-small' }, t('gx.color_field_note'))),
        caption(t('gx.dropzone')), zone.el,
        h('div', { class: 'gx-form' }, busy.el, failed.el))));
}

export default () => [selection(), sliders(), tabRow(), pickers()];
