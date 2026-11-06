// Reads the motion tokens (css/motion.css) so scripted animation uses the same durations, easings and
// reduced-motion setting as CSS. A hidden probe element resolves the variables; nothing is duplicated here.
import { easeFrom, toMs } from './math.js';

const FALLBACK_EASE = (p) => p;  // used only if a token cannot be read
let probe = null;
let cache = null;

function ensureProbe() {
  if (probe?.isConnected) return probe;
  probe = document.createElement('i');
  probe.setAttribute('aria-hidden', 'true');
  probe.style.cssText = 'position:absolute;width:0;height:0;visibility:hidden;pointer-events:none;transition-property:opacity;'
    + 'transition-duration:var(--dur-1),var(--dur-2),var(--dur-3),var(--dur-4),var(--stagger);'
    + 'transition-timing-function:var(--ease-standard),var(--ease-out),var(--ease-in),var(--ease-spring);';
  document.documentElement.append(probe);
  return probe;
}

// {d1..d4, stagger} in ms (already multiplied by --motion-scale), {standard,out,in,spring} as CSS strings
// and as functions, and `off` when motion is reduced.
export function tokens() {
  if (cache) return cache;
  const cs = getComputedStyle(ensureProbe());
  const d = cs.transitionDuration.split(',').map(toMs);
  // --ease-spring is a linear() curve where the engine supports it (motion.css), so both forms are read.
  const css = cs.transitionTimingFunction.match(/(?:cubic-bezier|linear|steps)\([^)]*\)|[a-z-]+/g) ?? [];
  const names = ['standard', 'out', 'in', 'spring'];
  const ease = {}, fn = {};
  names.forEach((n, i) => { ease[n] = css[i] ?? 'ease'; fn[n] = easeFrom(css[i]) ?? FALLBACK_EASE; });
  cache = { d1: d[0] ?? 0, d2: d[1] ?? 0, d3: d[2] ?? 0, d4: d[3] ?? 0, stagger: d[4] ?? 0, ease, fn, off: (d[2] ?? 0) === 0 };
  return cache;
}

export const motionOff = () => tokens().off;

// The cache is rebuilt when the motion setting or the OS preference changes.
const reset = () => { cache = null; };
new MutationObserver(reset).observe(document.documentElement, { attributes: true, attributeFilter: ['data-motion'] });
matchMedia('(prefers-reduced-motion: reduce)').addEventListener?.('change', reset);

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

// Resolves when every CSS animation and transition on `els` has finished (or been cancelled). A timer
// stops it waiting forever when the page is hidden and animations do not advance.
export async function settle(els, cap = tokens().d4 * 2 + 50) {
  const list = [els].flat().filter(Boolean);
  const all = Promise.all(list.flatMap((el) => el.getAnimations().map((a) => a.finished.catch(() => {}))));
  await Promise.race([all, sleep(cap)]);
}
