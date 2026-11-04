// Run `load` once, when the element first comes near the screen. Cards below the fold cost nothing until then.
export function whenVisible(el, load) {
  if (typeof IntersectionObserver === 'undefined') { load(); return; }
  const io = new IntersectionObserver((entries) => {
    if (entries.some((e) => e.isIntersecting)) { io.disconnect(); load(); }
  }, { rootMargin: '240px' });
  io.observe(el);
}
