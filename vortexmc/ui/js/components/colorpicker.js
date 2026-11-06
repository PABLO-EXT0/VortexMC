// Color picker: a saturation/brightness field for the current hue, a hue strip, a hex field and recent colors.
// colorField() is a swatch button that opens it in a popover. Arrow keys move the field (Shift = bigger steps).
import { h } from './dom.js';
import { openPopover } from './menu.js';
import { t } from '../i18n.js';

const HEX = /^#?([0-9a-f]{6})$/i;
const RECENT_KEY = 'vx.recentColors';
const RECENT_MAX = 8;

export function hexToHsv(hex) {
  const n = parseInt(hex.replace('#', ''), 16);
  const r = (n >> 16) / 255, g = ((n >> 8) & 255) / 255, b = (n & 255) / 255;
  const max = Math.max(r, g, b), min = Math.min(r, g, b), d = max - min;
  let hue = 0;
  if (d) hue = max === r ? ((g - b) / d) % 6 : max === g ? (b - r) / d + 2 : (r - g) / d + 4;
  return { h: (hue * 60 + 360) % 360, s: max ? d / max : 0, v: max };
}

export function hsvToHex({ h: hue, s, v }) {
  const f = (n) => { const k = (n + hue / 60) % 6; return v - v * s * Math.max(0, Math.min(k, 4 - k, 1)); };
  return `#${[f(5), f(3), f(1)].map((x) => Math.round(x * 255).toString(16).padStart(2, '0')).join('')}`;
}

// Recent colors are a per-viewer convenience: kept in this browser only, and the picker works without them.
export function recentColors() {
  try { return (JSON.parse(localStorage.getItem(RECENT_KEY) ?? '[]') || []).filter((c) => HEX.test(c)).slice(0, RECENT_MAX); } catch { return []; }
}
function remember(hex) {
  try { localStorage.setItem(RECENT_KEY, JSON.stringify([hex, ...recentColors().filter((c) => c !== hex)].slice(0, RECENT_MAX))); } catch { /* storage off */ }
}

// onInput while moving (preview), onChange when a choice settles (release, Enter, a recent chip).
export function colorPicker({ value, label = t('color.pick'), onInput, onChange }) {
  let hsv = hexToHsv(HEX.test(value) ? value : '#f7a830');
  const thumb = h('span', { class: 'cp-thumb' });
  const field = h('div', { class: 'cp-field', role: 'slider', tabindex: '0', 'aria-label': t('color.saturation_brightness'), 'aria-valuemin': '0', 'aria-valuemax': '100' }, thumb);
  const hue = h('input', { class: 'cp-hue', type: 'range', min: 0, max: 359, step: 1, value: Math.round(hsv.h), 'aria-label': t('color.hue') });
  const hex = h('input', { class: 'input', value: hsvToHex(hsv), maxlength: 7, spellcheck: 'false', 'aria-label': t('color.hex_code') });
  const swatch = h('span', { class: 'cp-preview', 'aria-hidden': 'true' });
  const recentHost = h('div', { class: 'cp-recent', role: 'group', 'aria-label': t('color.recent') });
  const el = h('div', { class: 'color-picker', role: 'group', 'aria-label': label }, field, hue, h('div', { class: 'cp-row' }, swatch, hex), recentHost);

  const paint = () => {
    const color = hsvToHex(hsv);
    el.style.setProperty('--pick', color);
    el.style.setProperty('--hue-color', hsvToHex({ h: hsv.h, s: 1, v: 1 }));
    const r = field.getBoundingClientRect();
    thumb.style.setProperty('--x', `${hsv.s * (r.width || 232)}px`);
    thumb.style.setProperty('--y', `${(1 - hsv.v) * (r.height || 152)}px`);
    field.setAttribute('aria-valuenow', String(Math.round(hsv.s * 100)));
    field.setAttribute('aria-valuetext', t('color.sat_bright', { s: Math.round(hsv.s * 100), v: Math.round(hsv.v * 100) }));
    if (document.activeElement !== hex) hex.value = color;
    hex.removeAttribute('aria-invalid');
    return color;
  };
  const preview = () => onInput?.(paint());
  const commit = () => { const c = paint(); remember(c); drawRecent(); onChange?.(c); };
  const drawRecent = () => {
    const list = recentColors();
    const now = hsvToHex(hsv);
    recentHost.replaceChildren(...(list.length ? list.map((c) => h('button', { class: 'cp-chip', type: 'button', style: { '--chip': c }, 'aria-label': c, 'aria-pressed': String(c === now),
      onclick: () => { hsv = hexToHsv(c); hue.value = String(Math.round(hsv.h)); commit(); } })) : [h('span', { class: 'cp-recent-empty' }, t('color.no_recent'))]));
  };

  const fromPointer = (e) => {
    const r = field.getBoundingClientRect();
    hsv = { ...hsv, s: Math.min(1, Math.max(0, (e.clientX - r.left) / r.width)), v: Math.min(1, Math.max(0, 1 - (e.clientY - r.top) / r.height)) };
    preview();
  };
  field.addEventListener('pointerdown', (e) => { field.setPointerCapture(e.pointerId); field.classList.add('is-dragging'); fromPointer(e); });
  field.addEventListener('pointermove', (e) => { if (field.hasPointerCapture(e.pointerId)) fromPointer(e); });
  field.addEventListener('pointerup', () => { field.classList.remove('is-dragging'); commit(); });
  field.addEventListener('keydown', (e) => {
    const d = e.shiftKey ? 0.1 : 0.02;
    const move = { ArrowLeft: [-d, 0], ArrowRight: [d, 0], ArrowUp: [0, d], ArrowDown: [0, -d] }[e.key];
    if (!move) { if (e.key === 'Enter') commit(); return; }
    e.preventDefault();
    hsv = { ...hsv, s: Math.min(1, Math.max(0, hsv.s + move[0])), v: Math.min(1, Math.max(0, hsv.v + move[1])) };
    preview();
  });
  field.addEventListener('keyup', (e) => { if (e.key.startsWith('Arrow')) commit(); });   // i18n-ok: a key name
  hue.addEventListener('input', () => { hsv = { ...hsv, h: Number(hue.value) }; preview(); });
  hue.addEventListener('change', commit);
  hex.addEventListener('input', () => {
    const m = hex.value.trim().match(HEX);
    hex.setAttribute('aria-invalid', String(!m));
    if (m) { hsv = hexToHsv(`#${m[1]}`); hue.value = String(Math.round(hsv.h)); preview(); }
  });
  hex.addEventListener('change', () => { if (HEX.test(hex.value.trim())) commit(); else paint(); });
  requestAnimationFrame(paint);
  drawRecent();
  paint();
  return { el, set: (c) => { if (HEX.test(c)) { hsv = hexToHsv(c); hue.value = String(Math.round(hsv.h)); paint(); } } };
}

// A swatch button that opens the picker in a popover next to it.
export function colorField({ value, label, onInput, onChange, name }) {
  let current = value;
  const btn = h('button', { class: 'color-swatch-btn', type: 'button', 'aria-label': label, 'aria-haspopup': 'dialog', 'aria-expanded': 'false', dataset: name ? { key: name } : {}, style: { '--pick': value } });
  let pop = null;
  btn.addEventListener('click', () => {
    if (pop?.isOpen()) { pop.close('toggle'); return; }
    const picker = colorPicker({ value: current, label, onInput: (c) => { btn.style.setProperty('--pick', c); onInput?.(c); },
      onChange: (c) => { current = c; btn.style.setProperty('--pick', c); onChange?.(c); } });
    btn.setAttribute('aria-expanded', 'true');
    pop = openPopover({ anchor: btn, content: picker.el, label, onClose: () => btn.setAttribute('aria-expanded', 'false') });
  });
  return { el: btn, set: (c) => { current = c; btn.style.setProperty('--pick', c); } };
}

