// Labels and field builders for the theme editor. Kept apart so Settings can word a contrast failure the same way.
import { h } from './dom.js';
import { t } from '../i18n.js';

const WHAT = { 'text-1': 'appearance.audit_text', 'text-2': 'appearance.audit_secondary', 'text-3': 'appearance.audit_tertiary', 'border-strong': 'appearance.audit_edges',
  'status-danger': 'appearance.audit_danger', 'status-success': 'appearance.audit_success', 'status-warning': 'appearance.audit_warning', 'status-info': 'appearance.audit_info',
  'on-accent': 'appearance.audit_on_accent', 'accent-text': 'appearance.audit_accent_text' };
const ON = { bg: 'appearance.on_background', 'surface-1': 'appearance.on_cards', 'surface-2': 'appearance.on_raised', 'surface-3': 'appearance.on_hover', accent: 'appearance.on_accent', glass: 'appearance.on_glass' };

export const auditMessage = (f) => t('appearance.audit_line', { what: t(WHAT[f.what]), on: t(ON[f.on]), ratio: f.ratio.toFixed(1), need: f.need });

export const labelled = (label, control, hint) => h('div', { class: 'te-field' }, h('div', { class: 'te-label' }, label), control, hint ? h('div', { class: 'dim field-hint' }, hint) : null);
export const group = (title, ...fields) => h('section', { class: 'te-group' }, h('h3', { class: 't-eyebrow' }, title), ...fields.filter(Boolean));
