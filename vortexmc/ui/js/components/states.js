import { h } from './dom.js';

export function skeleton() {
  return h('div', { class: 'page' },
    h('div', { class: 'skeleton sk-title' }), h('div', { class: 'skeleton sk-card' }), h('div', { class: 'skeleton sk-card' }));
}

export function emptyState({ title, body, action }) {
  return h('div', { class: 'card empty' }, h('h2', {}, title), h('p', {}, body), action ?? null);
}

export function noticeCard({ title, body, kind = '' }) {
  return h('div', { class: `card notice ${kind}`.trim() }, h('h3', {}, title), h('p', { class: 'dim' }, body));
}

export function noBackendState(message) {
  const preview = new URL(location.href);
  preview.searchParams.set('mock', '1');
  return h('div', { class: 'page' }, emptyState({ title: 'VortexMC is not connected', body: message,
    action: h('a', { class: 'btn btn-primary', href: preview.href }, 'Preview the UI') }));
}

export function errorState(err, retry) {
  return h('div', { class: 'page' }, h('div', { class: 'card notice error' },
    h('h2', {}, 'Something went wrong'),
    h('p', { class: 'dim' }, err?.message || String(err)),
    err?.code ? h('p', { class: 'dim' }, `Code: ${err.code}`) : null,
    retry ? h('button', { class: 'btn', onclick: () => retry() }, 'Try again') : null));
}

export function notFoundState(path) {
  return h('div', { class: 'page' }, emptyState({ title: 'Page not found', body: `There is no page at ${path}.`,
    action: h('a', { class: 'btn btn-primary', href: '#/' }, 'Go home') }));
}
