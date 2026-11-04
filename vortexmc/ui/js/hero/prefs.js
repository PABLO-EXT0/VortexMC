// What the Home hero may do, from the saved settings. One function so every layer (particles, parallax, skin,
// sound, splash) asks the same question, and Lite and reduced motion are applied in one place.
const clamp = (n, lo, hi) => Math.min(hi, Math.max(lo, n));

export function heroPrefs(ui, env = {}) {
  const lite = Boolean(ui.lite);
  const reduced = Boolean(ui.reduced_motion || env.osReducedMotion);
  const on = (key) => !lite && Boolean(ui[key]);
  const hero = on('hero');
  return {
    lite,
    reduced,
    hero,
    particles: hero && on('hero_particles') && !reduced,
    parallax: hero && on('hero_parallax') && !reduced,
    // 3D model when WebGL works and motion is allowed; a flat picture of the skin otherwise; nothing when switched off.
    skin: hero && on('hero_skin') ? (reduced || env.webgl === false ? 'flat' : 'model') : 'off',
    cycle: hero && on('hero_cycle'),
    tint: hero && on('hero_tint'),
    accentApp: hero && on('hero_accent_app'),
    sound: !lite && Boolean(ui.sound),
    volume: clamp(Number(ui.sound_volume ?? 40) / 100, 0, 1),
    splash: !lite && Boolean(ui.splash),
  };
}

export const osReducedMotion = () => typeof matchMedia === 'function' && matchMedia('(prefers-reduced-motion: reduce)').matches;
