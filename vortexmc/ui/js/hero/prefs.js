// What the Home hero may do, from the saved settings. One function so every part (skin, sound, splash) asks the same
// question, and Lite and reduced motion are applied in one place. The picture behind the hero is the app's static
// backdrop, so nothing here animates it.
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
    // 3D model when motion is allowed; a flat picture of the skin otherwise; nothing when switched off.
    skin: hero && on('hero_skin') ? (reduced ? 'flat' : 'model') : 'off',
    sound: !lite && Boolean(ui.sound),
    volume: clamp(Number(ui.sound_volume ?? 40) / 100, 0, 1),
    splash: !lite && Boolean(ui.splash),
  };
}

export const osReducedMotion = () => typeof matchMedia === 'function' && matchMedia('(prefers-reduced-motion: reduce)').matches;

// The system's "less motion" wish, unless the player told VortexMC not to follow it (Settings > Motion and effects).
// Windows passes its Animation effects switch on as this. Only the pointer effects follow it; the player model does not
// (pages/home.js). VortexMC's own Reduce motion always wins.
export const systemReducedMotion = (ui) => osReducedMotion() && ui?.follow_system_motion !== false;
