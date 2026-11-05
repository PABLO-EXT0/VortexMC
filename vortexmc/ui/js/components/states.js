import { h } from './dom.js';
import { icon } from './icons.js';
import { t } from '../i18n.js';

export function skeleton() {
  return h('div', { class: 'page' },
    h('div', { class: 'skeleton sk-title' }), h('div', { class: 'skeleton sk-card' }), h('div', { class: 'skeleton sk-card' }));
}

// iconName: a Lucide name for the round badge above the title. tone: '' or 'danger'. flat: no card chrome, for inside a popover.
export function emptyState({ title, body, action, iconName, tone = '', flat = false }) {
  return h('div', { class: flat ? 'empty empty-flat' : 'card empty' },
    iconName ? h('div', { class: `empty-icon ${tone}`.trim() }, icon(iconName, 24)) : null,
    h('h2', {}, title), h('p', {}, body), action ?? null);
}

export function noticeCard({ title, body, kind = '' }) {
  return h('div', { class: `card notice ${kind}`.trim() }, h('h3', {}, title), h('p', { class: 'dim' }, body));
}

export function noBackendState(message) {
  const preview = new URL(location.href);
  preview.searchParams.set('mock', '1');
  return h('div', { class: 'page' }, emptyState({ title: t('states.vortexmc_is_not_connected'), body: message, iconName: 'server',
    action: h('a', { class: 'btn btn-primary', href: preview.href }, t('states.preview_the_ui')) }));
}

export function errorState(err, retry) {
  return h('div', { class: 'page' }, h('div', { class: 'card notice error' },
    h('h2', {}, t('states.something_went_wrong')),
    h('p', { class: 'dim' }, err?.message || String(err)),
    err?.code ? h('p', { class: 'dim' }, t('states.code_code', { code: err.code })) : null,
    retry ? h('button', { class: 'btn', onclick: () => retry() }, icon('refresh-cw'), t('common.try_again')) : null));
}

export function notFoundState(path) {
  return h('div', { class: 'page' }, emptyState({ title: t('states.page_not_found'), body: t('states.there_is_no_page_at_path', { path }), iconName: 'compass',
    action: h('a', { class: 'btn btn-primary', href: '#/' }, t('states.go_home')) }));
}
