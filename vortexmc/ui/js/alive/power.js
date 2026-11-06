// "Should anything move?" The ambient canvas stops when the window is hidden, unfocused, or the computer is on battery
// saver (on battery and at 20% or less: the Battery API is the only signal a web page gets; WebKitGTK has none, so
// there it never pauses for battery). Mock mode: &saver=1 pretends the battery is low.
const SAVER_LEVEL = 0.2;

export function watchPower(onChange) {
  let visible = document.visibilityState === 'visible';
  let focused = true;     // only a blur event proves otherwise (hasFocus() lies in some webviews)
  let saver = false;
  let last = null;
  const q = new URLSearchParams(location.search);
  const forced = q.get('mock') === '1' && q.get('saver') === '1';
  saver = forced;
  const update = () => {
    const now = `${visible}|${focused}|${saver}`;
    if (now !== last) { last = now; onChange(); }
  };
  const onVis = () => { visible = document.visibilityState === 'visible'; update(); };
  const onBlur = () => { focused = false; update(); };
  const onFocus = () => { focused = true; update(); };
  document.addEventListener('visibilitychange', onVis);
  window.addEventListener('blur', onBlur);
  window.addEventListener('focus', onFocus);
  navigator.getBattery?.().then((b) => {
    const read = () => { saver = forced || (!b.charging && b.level <= SAVER_LEVEL); update(); };
    b.addEventListener('chargingchange', read);
    b.addEventListener('levelchange', read);
    read();
  }).catch(() => {});
  last = `${visible}|${focused}|${saver}`;
  return {
    get active() { return visible && focused && !saver; },
    get saver() { return saver; },
    get visible() { return visible; },
    get focused() { return focused; },
  };
}
