// Screen reader announcements. The two regions exist from the first paint (index.html), because a live region
// that appears together with its text is often not read. Each message replaces the last.
export function announce(text, { urgent = false } = {}) {
  const el = document.getElementById(urgent ? 'live-assert' : 'live-polite');
  if (!el || !text) return;
  el.textContent = '';
  requestAnimationFrame(() => { el.textContent = String(text); });   // same text twice is still read
}
