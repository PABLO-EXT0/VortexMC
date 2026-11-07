// What the alive layer may do right now, from the saved settings and the environment. One pure function, so the pointer
// effects, the gallery and the tests all ask the same question. Lite and reduced motion win, then the player's own
// pointer_effects switch (Settings > Motion and effects, on by default). There is no animated background any more (the
// backdrop is one static layer, backdrop.css), so the only thing left here is the pointer effects.
export function aliveFlags(ui = {}, env = {}) {
  const lite = Boolean(ui.lite);
  const reduced = Boolean(ui.reduced_motion || env.osReducedMotion);
  const fine = env.finePointer !== false;
  return { lite, reduced, fx: !lite && !reduced && fine && ui.pointer_effects !== false };   // fx: sheen, magnetic pull, tilt, glass light
}

// The settings that change the flags.
export const ALIVE_KEYS = ['lite', 'reduced_motion', 'pointer_effects', 'follow_system_motion'];
export const aliveKey = (ui) => ALIVE_KEYS.map((k) => String(ui?.[k])).join('|');
