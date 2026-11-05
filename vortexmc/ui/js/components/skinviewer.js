// A rotatable player model built from CSS 3D boxes, one canvas per face. Drag or use the arrow keys.
import { h } from './dom.js';
import { t as tr } from '../i18n.js';

const S = 8;   // screen pixels per skin pixel

// Where each body part sits: texture origin, overlay origin, size, centre.
const parts = (arm) => [
  { uv: [0, 0], over: [32, 0], size: [8, 8, 8], at: [0, -10, 0] },
  { uv: [16, 16], over: [16, 32], size: [8, 12, 4], at: [0, 0, 0] },
  { uv: [40, 16], over: [40, 32], size: [arm, 12, 4], at: [-(4 + arm / 2), 0, 0] },
  { uv: [32, 48], over: [48, 48], size: [arm, 12, 4], at: [4 + arm / 2, 0, 0], legacy: [40, 16] },
  { uv: [0, 16], over: [0, 32], size: [4, 12, 4], at: [-2, 12, 0] },
  { uv: [16, 48], over: [0, 48], size: [4, 12, 4], at: [2, 12, 0], legacy: [0, 16] },
];

// The standard box unwrap: each face's rectangle in the texture and how it is turned in space.
function faces(u, v, w, t, d) {
  return [
    { src: [u + d, v + d, w, t], css: `translateZ(${d * S / 2}px)` },
    { src: [u + d * 2 + w, v + d, w, t], css: `rotateY(180deg) translateZ(${d * S / 2}px)` },
    { src: [u, v + d, d, t], css: `rotateY(-90deg) translateZ(${w * S / 2}px)` },
    { src: [u + d + w, v + d, d, t], css: `rotateY(90deg) translateZ(${w * S / 2}px)` },
    { src: [u + d, v, w, d], css: `rotateX(90deg) translateZ(${t * S / 2}px)` },
    { src: [u + d + w, v, w, d], css: `rotateX(-90deg) translateZ(${t * S / 2}px)` },
  ];
}

function face(img, { src: [x, y, w, t], css }, mirror) {
  const c = h('canvas', { class: 'sv-face', width: w, height: t });
  c.style.width = `${w * S}px`;
  c.style.height = `${t * S}px`;
  c.style.margin = `${-t * S / 2}px 0 0 ${-w * S / 2}px`;
  c.style.transform = `${css}${mirror ? `scaleX(-1)` : ''}`;
  c.getContext('2d').drawImage(img, x, y, w, t, 0, 0, w, t);
  return c;
}

function box(img, [u, v], size, at, { grow = 1, mirror = false } = {}) {
  const el = h('div', { class: 'sv-box' });
  el.style.transform = `translate3d(${at[0] * S}px, ${at[1] * S}px, ${at[2] * S}px) scale3d(${grow}, ${grow}, ${grow})`;
  el.append(...faces(u, v, ...size).map((f) => face(img, f, mirror)));
  return el;
}

function model(img, variant) {
  const modern = img.naturalHeight >= 64;
  const out = [];
  for (const part of parts(variant === 'slim' ? 3 : 4)) {
    const legacy = !modern && part.legacy;
    out.push(box(img, legacy ? part.legacy : part.uv, part.size, part.at, { mirror: Boolean(legacy) }));
    const head = part.over[1] === 0;
    if (modern || head) out.push(box(img, part.over, part.size, part.at, { grow: head ? 1.14 : 1.08 }));
  }
  return out;
}

export function skinViewer() {
  const rig = h('div', { class: 'sv-rig' });
  const el = h('div', { class: 'sv-stage', tabindex: 0, role: 'img', 'aria-label': tr('skinviewer.player_model_use_the_arrow_keys') }, rig);
  let yaw = -28; let pitch = -8;
  const turn = () => { rig.style.transform = `rotateX(${pitch}deg) rotateY(${yaw}deg)`; };
  let from = null;
  el.addEventListener('pointerdown', (e) => { from = [e.clientX, e.clientY, yaw, pitch]; el.setPointerCapture(e.pointerId); });
  el.addEventListener('pointermove', (e) => {
    if (!from) return;
    yaw = from[2] + (e.clientX - from[0]) * 0.7;
    pitch = Math.max(-60, Math.min(60, from[3] - (e.clientY - from[1]) * 0.5));
    turn();
  });
  el.addEventListener('pointerup', () => { from = null; });
  el.addEventListener('keydown', (e) => {
    const step = { ArrowLeft: [-15, 0], ArrowRight: [15, 0], ArrowUp: [0, 10], ArrowDown: [0, -10] }[e.key];
    if (!step) return;
    e.preventDefault();
    yaw += step[0];
    pitch = Math.max(-60, Math.min(60, pitch + step[1]));
    turn();
  });
  turn();
  return { el, show(img, variant) { rig.replaceChildren(...(img ? model(img, variant) : [])); } };
}
