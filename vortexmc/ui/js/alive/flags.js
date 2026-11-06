// What the alive layer may do right now, from the saved settings and the environment. One pure function, so the
// canvas, the pointer effects, the gallery and the tests all ask the same question. Lite and reduced motion win.
//
// Auto-degrade (ui.degrade, 0-3) steps down in the order the brief gives: 1 = no particles, 2 = no parallax (pointer
// effects, spotlight, ambient drift with the cursor), 3 = no blur (preboot treats it as reduced transparency) and the
// ambient light holds still.
export const PARTICLE_KINDS = ['off', 'embers', 'dust', 'snow'];
export const MAX_DEGRADE = 3;

const level = (n) => Math.max(0, Math.min(MAX_DEGRADE, Math.trunc(Number(n) || 0)));

export function aliveFlags(ui = {}, env = {}) {
  const lite = Boolean(ui.lite);
  const reduced = Boolean(ui.reduced_motion || env.osReducedMotion);
  const degrade = level(ui.degrade);
  const fine = env.finePointer !== false;
  const ambient = !lite && ui.ambient !== false && env.canvas !== false;
  const kind = PARTICLE_KINDS.includes(ui.ambient_particles) ? ui.ambient_particles : 'off';
  const parallax = ambient && !reduced && degrade < 2 && fine;
  return {
    lite,
    reduced,
    degrade,
    ambient,                                                       // the canvas exists at all
    still: ambient && (reduced || degrade >= 3),                   // paint once, then hold
    particles: ambient && !reduced && degrade < 1 ? kind : 'off',
    parallax,                                                      // the light drifts a little against the cursor
    spotlight: parallax && ui.ambient_spotlight !== false,
    fx: !lite && !reduced && degrade < 2 && fine,                  // sheen, magnetic pull, tilt
    guard: ambient && !reduced && degrade < MAX_DEGRADE && ui.auto_degrade !== false,
  };
}

// The settings that change the flags. The engine redraws only when one of them changes.
export const ALIVE_KEYS = ['lite', 'reduced_motion', 'degrade', 'ambient', 'ambient_particles', 'ambient_spotlight', 'auto_degrade'];
export const aliveKey = (ui) => ALIVE_KEYS.map((k) => String(ui?.[k])).join('|');
