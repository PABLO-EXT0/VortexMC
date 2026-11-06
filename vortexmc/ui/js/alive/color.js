// Colors for the canvas. Canvas fill styles do not understand var() and not every engine parses color-mix() there,
// so a token is resolved by the browser on a hidden probe and turned into numbers here. Pure parsing, node-testable.

// "rgb(1, 2, 3)", "rgba(1, 2, 3, 0.5)", "rgb(1 2 3 / 50%)", "color(srgb 0.1 0.2 0.3 / 0.5)" -> [r, g, b, a] (0-255, 0-1).
export function parseColor(text) {
  const s = String(text).trim();
  let m = /^rgba?\(\s*([\d.]+)[\s,]+([\d.]+)[\s,]+([\d.]+)(?:\s*[,/]\s*([\d.]+%?))?\s*\)$/.exec(s);
  if (m) return [Number(m[1]), Number(m[2]), Number(m[3]), alpha(m[4])];
  m = /^color\(\s*srgb\s+([-\d.e]+)\s+([-\d.e]+)\s+([-\d.e]+)(?:\s*\/\s*([\d.]+%?))?\s*\)$/.exec(s);
  if (m) return [m[1], m[2], m[3]].map((v) => Math.round(Math.max(0, Math.min(1, Number(v))) * 255)).concat(alpha(m[4]));
  return null;
}

function alpha(text) {
  if (text === undefined) return 1;
  const n = text.endsWith('%') ? Number(text.slice(0, -1)) / 100 : Number(text);
  return Number.isFinite(n) ? Math.max(0, Math.min(1, n)) : 1;
}

// [r, g, b, a] with the alpha scaled -> a string any canvas accepts.
export const rgba = (c, k = 1) => `rgba(${c[0]}, ${c[1]}, ${c[2]}, ${Math.max(0, Math.min(1, c[3] * k)).toFixed(3)})`;

// Resolves custom properties to numbers. The probe sits in the document so themes, tint and scoped values apply.
export function readTokens(names, host = document.documentElement) {
  const probe = document.createElement('i');
  probe.setAttribute('aria-hidden', 'true');
  probe.style.cssText = 'position:absolute;width:0;height:0;visibility:hidden;pointer-events:none';
  host.append(probe);
  const out = {};
  for (const name of names) {
    probe.style.color = `var(${name})`;
    out[name] = parseColor(getComputedStyle(probe).color);
  }
  probe.remove();
  return out;
}

export const readNumber = (name, host = document.documentElement) => {
  const n = parseFloat(getComputedStyle(host).getPropertyValue(name));
  return Number.isFinite(n) ? n : null;
};
