// Layers shift a few pixels against the cursor. The loop only runs while something is still moving, so a hero
// nobody touches costs nothing. transform only.
export function createParallax(scene, layers, strength = 1) {
  const cur = { x: 0, y: 0 }; const target = { x: 0, y: 0 };
  let raf = 0; let on = true;
  const apply = () => {
    for (const { el, depth } of layers) el.style.transform = `translate3d(${(cur.x * depth * strength).toFixed(2)}px, ${(cur.y * depth * 0.6 * strength).toFixed(2)}px, 0)`;
  };
  function tick() {
    raf = 0;
    cur.x += (target.x - cur.x) * 0.1; cur.y += (target.y - cur.y) * 0.1;
    apply();
    if (Math.abs(target.x - cur.x) > 0.002 || Math.abs(target.y - cur.y) > 0.002) raf = requestAnimationFrame(tick);
  }
  const kick = () => { if (on && !raf) raf = requestAnimationFrame(tick); };
  const move = (e) => {
    if (!on) return;
    const r = scene.getBoundingClientRect();
    target.x = ((e.clientX - r.left) / r.width - 0.5) * -2; target.y = ((e.clientY - r.top) / r.height - 0.5) * -2;
    kick();
  };
  const leave = () => { target.x = 0; target.y = 0; kick(); };
  window.addEventListener('pointermove', move, { passive: true });     // the backdrop follows the same cursor as the figure
  document.addEventListener('pointerleave', leave);
  return {
    setActive(active) { on = active; if (!active && raf) { cancelAnimationFrame(raf); raf = 0; } },
    dispose() { window.removeEventListener('pointermove', move); document.removeEventListener('pointerleave', leave); cancelAnimationFrame(raf); for (const { el } of layers) el.style.transform = ''; },
  };
}
