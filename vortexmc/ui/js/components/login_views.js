// What the Microsoft sign-in dialog shows, one pure view per state, so the dialog, the gallery and the mock toggle all
// draw the same thing. Nothing here talks to the backend.
import { h } from './dom.js';
import { icon } from './icons.js';
import { banner, button, progressRing, setProgress, skeletonLines } from './ui.js';
import { t } from '../i18n.js';

// What the player can do next, per failure. The backend's English message is the fallback for a kind not listed here.
const FAILURE = {
  offline: () => [t('login.fail_offline'), t('login.fail_offline_hint')],
  rate_limited: () => [t('login.fail_rate_limited'), t('login.fail_rate_limited_hint')],
  denied: () => [t('login.fail_denied'), t('login.fail_denied_hint')],
  code_expired: () => [t('login.fail_code_expired'), t('login.fail_code_expired_hint')],
  no_license: () => [t('login.fail_no_license'), t('login.fail_no_license_hint')],
  no_profile: () => [t('login.fail_no_profile'), t('login.fail_no_profile_hint')],
  no_xbox: () => [t('login.fail_no_xbox'), t('login.fail_no_xbox_hint')],
  region: () => [t('login.fail_region'), t('login.fail_region_hint')],
  adult: () => [t('login.fail_adult'), t('login.fail_adult_hint')],
  child: () => [t('login.fail_child'), t('login.fail_child_hint')],
  banned: () => [t('login.fail_banned'), t('login.fail_banned_hint')],
  keychain: () => [t('login.fail_keychain'), t('login.fail_keychain_hint')],
  not_approved: () => [t('login.fail_not_approved'), t('login.fail_not_approved_hint')],
  app_config: () => [t('login.fail_app_config'), t('login.fail_app_config_hint')],
  not_configured: () => [t('login.fail_not_configured'), t('login.fail_not_configured_hint')],
};
export const FAILURE_KINDS = Object.keys(FAILURE);
export const NO_RETRY = new Set(['no_license', 'banned', 'region', 'not_approved', 'app_config', 'not_configured']);

const clock = (s) => `${Math.floor(s / 60)}:${String(s % 60).padStart(2, '0')}`;

// The code's remaining time as a ring and a clock. tick(left) redraws; the dialog owns the timer.
export function codeTimer(total, left = total) {
  const ring = progressRing(left / total, { label: t('login.code_time_left'), size: 'sm' });
  const text = h('span', { class: 'num' });
  const el = h('div', { class: 'login-timer', role: 'timer' }, ring, text);
  const tick = (now) => {
    setProgress(ring, now / total);
    text.textContent = t('login.expires_in', { time: clock(now) });
    el.classList.toggle('is-short', now <= 60);
  };
  tick(left);
  return { el, tick };
}

function codeView({ code, uri, name, timer, status, onOpen, onCopy }) {
  const step = (title, body) => h('li', {}, h('strong', {}, title), body ? h('span', { class: 'dim' }, body) : null);
  return h('div', { class: 'login-view stack' },
    h('ol', { class: 'login-steps' },
      step(t('login.step_open'), uri),
      step(t('login.step_code')),
      step(name ? t('login.step_approve_as', { name }) : t('login.step_approve'))),
    h('output', { class: 'login-code' }, code),
    h('div', { class: 'login-acts' },
      button({ label: t('login.open_sign_in_page'), icon: 'external-link', variant: 'primary', onclick: onOpen }),
      button({ label: t('login.copy_code'), icon: 'copy', onclick: onCopy, dataset: { key: 'login-copy' } }),
      timer?.el ?? null),
    status);
}

function signingView({ message }) {
  return h('div', { class: 'login-view login-center', role: 'status' }, h('span', { class: 'login-spin', 'aria-hidden': 'true' }),
    h('strong', {}, t('login.signing_in')), h('span', { class: 'dim' }, message || t('login.checking_licence')));
}

function doneView({ name, owner = true }) {
  return h('div', { class: 'login-view login-center', role: 'status' },
    h('span', { class: `login-done${owner ? '' : ' is-warn'}`, 'aria-hidden': 'true' }, icon(owner ? 'check' : 'info', 24)),
    h('strong', {}, t('login.signed_in_title', { name })), owner ? null : h('span', { class: 'dim' }, t('login.fail_no_license_hint')));
}

function failedView({ kind, message }) {
  const [title, body] = FAILURE[kind]?.() ?? [t('login.fail_generic'), message];
  return banner({ kind: 'danger', title, body });
}

export function loginView(state, data = {}) {
  if (state === 'code') return codeView(data);
  if (state === 'signing') return signingView(data);
  if (state === 'done') return doneView(data);
  if (state === 'failed') return failedView(data);
  return h('div', { class: 'login-view', role: 'status', 'aria-label': t('login.starting') }, skeletonLines(3));
}
