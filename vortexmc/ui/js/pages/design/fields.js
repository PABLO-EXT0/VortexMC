// Gallery > Controls: text fields, search, floating label, textarea, stepper, selects.
import { h } from '../../components/dom.js';
import { formField, numberStepper, select, textInput } from '../../components/controls.js';
import { listbox } from '../../components/listbox.js';
import { badge } from '../../components/ui.js';
import { block, caption, force, noop, states } from './kit.js';
import { t } from '../../i18n.js';

const input = (extra = {}) => h('input', { class: 'input', 'aria-label': t('gx.instance_name'), placeholder: t('gx.instance_name_hint'), ...extra });

function textFields() {
  return block(t('gx.text_fields'), t('gx.text_fields_note'),
    states([
      [t('gx.state_default'), input()],
      [t('gx.state_hover'), force(input(), 'is-hover')],
      [t('gx.state_focus'), force(input({ value: t('gx.fabulous_survival') }), 'is-focus')],
      [t('gx.state_filled'), input({ value: t('gx.fabulous_survival') })],
      [t('gx.state_read_only'), input({ value: '.minecraft/instances/fabulous', readonly: true })],
      [t('gx.state_disabled'), input({ value: t('gx.fabulous_survival'), disabled: true })],
    ]),
    h('div', { class: 'gx-form' },
      formField({ label: t('gx.instance_name'), id: 'gx-err', control: input({ value: 'mods/../saves' }), error: t('gx.name_error') }),
      formField({ label: t('gx.instance_name'), id: 'gx-ok', control: input({ value: t('gx.creative_flat') }), ok: t('gx.name_free') }),
      formField({ label: t('common.memory'), id: 'gx-hint', control: input({ value: '4096', inputmode: 'numeric' }), hint: t('gx.memory_hint') })),
    caption(t('gx.search_and_float')),
    h('div', { class: 'gx-form' },
      textInput({ name: 'gx-search', label: t('gx.search_mods'), placeholder: t('gx.search_mods'), type: 'search', iconName: 'search', clearable: true, value: t('gx.sodium') }),
      textInput({ name: 'gx-float', label: t('gx.server_address'), float: true }),
      textInput({ name: 'gx-float2', label: t('gx.server_address'), float: true, value: 'play.example.net' }),
      textInput({ name: 'gx-float3', label: t('gx.server_address'), float: true, value: 'play example', invalid: true })),
    caption(t('gx.textarea_and_stepper')),
    h('div', { class: 'gx-form' },
      h('textarea', { class: 'textarea', 'aria-label': t('gx.jvm_args'), placeholder: '-XX:+UseG1GC -XX:MaxGCPauseMillis=50' }),
      h('div', { class: 'stack' },
        numberStepper({ name: 'gx-mem', label: t('common.memory'), min: 512, max: 16384, step: 512, value: 4096, unit: t('gx.mb') }),
        numberStepper({ name: 'gx-port', label: t('gx.port'), min: 1, max: 65535, value: 65535 }),
        numberStepper({ name: 'gx-off', label: t('gx.port'), min: 1, max: 65535, value: 25565, disabled: true }))));
}

const invalid = (wrap) => { wrap.firstChild.setAttribute('aria-invalid', 'true'); return wrap; };
const VERSIONS = ['1.21.4', '1.21.3', '1.21.1', '1.21', '1.20.6', '1.20.4', '1.20.1', '1.19.4', '1.19.2', '1.18.2', '1.17.1', '1.16.5', '1.12.2', '1.8.9'];

function selects() {
  const loaders = [['fabric', t('common.fabric')], ['quilt', t('gx.quilt')], ['forge', t('gx.forge')], ['neoforge', t('gx.neoforge')]];
  const builds = [
    { label: t('gx.native'), badge: badge(t('gx.native'), 'native'), options: [
      { value: 'n2', label: 'native-3d9ad52', meta: t('gx.built_today'), badge: badge(t('gx.current'), 'ok') },
      { value: 'n1', label: 'native-81c0e4f', meta: t('gx.built_last_week') }] },
    { label: t('gx.nightly'), badge: badge(t('gx.nightly'), 'nightly'), options: [
      { value: 'y1', label: 'nightly-2026-11-05', meta: t('gx.needs_newer_java'), disabled: true }] },
  ];
  return block(t('gx.selects'), t('gx.selects_note'),
    states([
      [t('gx.state_default'), select({ name: 'gx-sel', label: t('discover_filters.loader'), value: 'fabric', options: loaders, onChange: noop })],
      [t('gx.state_focus'), force(select({ name: 'gx-sel-f', label: t('discover_filters.loader'), value: 'quilt', options: loaders, onChange: noop }), 'is-focus', '.select-face')],
      [t('gx.state_placeholder'), select({ name: 'gx-sel-p', label: t('discover_filters.loader'), value: '', placeholder: t('gx.pick_a_loader'), options: loaders, onChange: noop })],
      [t('gx.state_disabled'), select({ name: 'gx-sel-d', label: t('discover_filters.loader'), value: 'forge', options: loaders, disabled: true, onChange: noop })],
      [t('gx.state_error'), invalid(select({ name: 'gx-sel-e', label: t('discover_filters.loader'), value: 'neoforge', options: loaders, onChange: noop }))],
    ]),
    h('div', { class: 'gx-form' },
      h('div', { class: 'field' }, h('span', { class: 'field-label' }, t('gx.long_list')),
        select({ name: 'gx-ver', label: t('common.minecraft_version'), value: '1.21.1', options: VERSIONS.map((v) => [v, v]), onChange: noop })),
      h('div', { class: 'field' }, h('span', { class: 'field-label' }, t('gx.rich_options')),
        listbox({ name: 'gx-build', label: t('gx.build'), value: 'n2', groups: builds, onChange: noop }))));
}

export default () => [textFields(), selects()];
