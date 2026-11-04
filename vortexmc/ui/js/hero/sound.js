// Tiny interface sounds made with the Web Audio API: no audio files. Off by default; the caller passes the volume.
// The audio context is created on the first sound (a user gesture), never at start-up.
export const SOUNDS = {
  click: [{ t: 0, f: 520, to: 660, d: 0.06, type: 'triangle', g: 0.5 }],
  launch: [{ t: 0, f: 180, to: 520, d: 0.34, type: 'sawtooth', g: 0.18 }, { t: 0.05, f: 360, to: 1040, d: 0.3, type: 'sine', g: 0.35 }],
  ready: [{ t: 0, f: 660, to: 660, d: 0.14, type: 'sine', g: 0.5 }, { t: 0.1, f: 880, to: 880, d: 0.2, type: 'sine', g: 0.5 }],
  error: [{ t: 0, f: 220, to: 150, d: 0.22, type: 'square', g: 0.2 }],
};
const MASTER = 0.22;   // loudest setting is still quiet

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
