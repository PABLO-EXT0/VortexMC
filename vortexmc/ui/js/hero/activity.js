// "Is anyone looking?" Particles, the 3D model and parallax stop when the window is hidden or unfocused or the
// hero is scrolled out of view, so an idle launcher costs ~0% CPU.
// onSeen is the softer question for the figure: is it on screen at all? An unfocused window is still in view, and the head
// keeps following the cursor over it.
export function watchActivity(el, onChange, onSeen = null) {
  let visible = document.visibilityState === 'visible';
  let focused = true;           // only a blur event proves otherwise (hasFocus() lies in some webviews)
  let inView = true;
  let last = null;
  let lastSeen = null;
  const update = () => {
    const now = visible && focused && inView;
    if (now !== last) { last = now; onChange(now); }
    const seen = visible && inView;
    if (seen !== lastSeen) { lastSeen = seen; onSeen?.(seen); }
  };
  const onVis = () => { visible = document.visibilityState === 'visible'; update(); };
  const onBlur = () => { focused = false; update(); };
  const onFocus = () => { focused = true; update(); };
  document.addEventListener('visibilitychange', onVis);
  window.addEventListener('blur', onBlur);
  window.addEventListener('focus', onFocus);
  const io = typeof IntersectionObserver === 'function' ? new IntersectionObserver((entries) => { inView = entries.at(-1).isIntersecting; update(); }) : null;
  io?.observe(el);
  update();
  return {
    get active() { return Boolean(last); },
    stop() {
      document.removeEventListener('visibilitychange', onVis);
      window.removeEventListener('blur', onBlur);
      window.removeEventListener('focus', onFocus);
      io?.disconnect();
    },
  };
}
