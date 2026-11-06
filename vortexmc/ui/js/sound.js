// Interface sounds, synthesized with the Web Audio API: no audio files. Off by default (ui.sound); Lite mutes them.
// The audio context is created on the first sound, which always follows a user gesture, never at start-up.
// cue(name) is the app-wide entry: it checks the setting and the volume. playSound(name, volume) plays regardless.
import { store } from './store.js';

// Each sound is a few notes: start time, start and end pitch (Hz), length (s), wave, relative gain.
export const SOUNDS = {
  click: [{ t: 0, f: 520, to: 660, d: 0.06, type: 'triangle', g: 0.5 }],
  'toggle-on': [{ t: 0, f: 600, to: 760, d: 0.05, type: 'triangle', g: 0.45 }, { t: 0.045, f: 900, to: 900, d: 0.05, type: 'sine', g: 0.3 }],
  'toggle-off': [{ t: 0, f: 760, to: 600, d: 0.05, type: 'triangle', g: 0.45 }, { t: 0.045, f: 480, to: 480, d: 0.05, type: 'sine', g: 0.3 }],
  success: [{ t: 0, f: 587, to: 587, d: 0.12, type: 'sine', g: 0.45 }, { t: 0.09, f: 880, to: 880, d: 0.2, type: 'sine', g: 0.45 }],
  error: [{ t: 0, f: 220, to: 150, d: 0.22, type: 'square', g: 0.2 }],
  launch: [{ t: 0, f: 180, to: 520, d: 0.34, type: 'sawtooth', g: 0.18 }, { t: 0.05, f: 360, to: 1040, d: 0.3, type: 'sine', g: 0.35 }],
  ready: [{ t: 0, f: 660, to: 660, d: 0.14, type: 'sine', g: 0.5 }, { t: 0.1, f: 880, to: 880, d: 0.2, type: 'sine', g: 0.5 }],
};
const MASTER = 0.22;     // the loudest setting is still quiet
const CLICK_GAP_MS = 45; // a burst of clicks (key repeat, a double click) plays once

export const soundGain = (volume) => MASTER * Math.max(0, Math.min(1, volume)) ** 2;

let ctx = null;

export function playSound(name, volume) {
  const plan = SOUNDS[name];
  const peak = soundGain(volume);
  if (!plan || peak <= 0) return false;
  try {
    const AC = window.AudioContext || window.webkitAudioContext;
    if (!AC) return false;
    ctx ??= new AC();
    if (ctx.state === 'suspended') ctx.resume().catch(() => {});
    const t0 = ctx.currentTime + 0.01;
    for (const n of plan) {
      const osc = ctx.createOscillator(); const gain = ctx.createGain();
      osc.type = n.type;
      osc.frequency.setValueAtTime(n.f, t0 + n.t);
      osc.frequency.exponentialRampToValueAtTime(n.to, t0 + n.t + n.d);
      gain.gain.setValueAtTime(0.0001, t0 + n.t);
      gain.gain.exponentialRampToValueAtTime(peak * n.g, t0 + n.t + 0.015);
      gain.gain.exponentialRampToValueAtTime(0.0001, t0 + n.t + n.d);
      osc.connect(gain).connect(ctx.destination);
      osc.start(t0 + n.t); osc.stop(t0 + n.t + n.d + 0.02);
    }
    return true;
  } catch { return false; }
}

// Whether the saved settings allow sound, and how loud. Pure, so node can test it.
export function soundPrefs(ui) {
  const on = Boolean(ui?.sound) && !ui?.lite;
  return { on, volume: on ? Math.max(0, Math.min(1, Number(ui.sound_volume ?? 40) / 100)) : 0 };
}

let lastClick = 0;
export function cue(name) {
  const p = soundPrefs(store.get().config?.ui);
  if (!p.on) return false;
  if (name === 'click') {
    const now = performance.now();
    if (now - lastClick < CLICK_GAP_MS) return false;
    lastClick = now;
  }
  return playSound(name, p.volume);
}

// App-wide hooks: buttons and menu rows click, switches toggle, toasts sound their kind. One listener each; pages do
// nothing. Launch and ready are cued by the launch flow itself.
const CLICKABLE = '.btn, .menu-item, [role="tab"], .segmented button, .chip-filter';
let started = false;
export function initSounds() {
  if (started) return;
  started = true;
  document.addEventListener('click', (e) => {
    const el = e.target.closest?.(CLICKABLE);
    if (el && !el.matches(':disabled, [aria-disabled="true"]')) cue('click');
  }, true);
  document.addEventListener('change', (e) => {
    const input = e.target;
    if (input?.type === 'checkbox' && input.closest('.toggle')) cue(input.checked ? 'toggle-on' : 'toggle-off');
  }, true);
  document.addEventListener('vx:toast', (e) => { if (e.detail?.kind === 'success' || e.detail?.kind === 'error') cue(e.detail.kind); });
}
