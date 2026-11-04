// Reads a CSS token's live color and computes WCAG contrast, so the gallery shows real numbers per theme.
function parse(s) {
  let m = s.match(/rgba?\(([^)]+)\)/);
  if (m) return m[1].split(/[ ,/]+/).filter(Boolean).slice(0, 3).map(Number);
  m = s.match(/color\(srgb ([^)]+)\)/);
  if (m) return m[1].trim().split(/\s+/).slice(0, 3).map((v) => Number(v) * 255);
  return null;
}

export function rgbOf(token) {
  const el = document.createElement('span');
  el.style.color = `var(${token})`;
  el.style.display = 'none';
  document.body.append(el);
  const rgb = parse(getComputedStyle(el).color);
  el.remove();
  return rgb;
}

const lum = ([r, g, b]) => [r, g, b].map((v) => { v /= 255; return v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4; })
  .reduce((acc, v, i) => acc + v * [0.2126, 0.7152, 0.0722][i], 0);

// Contrast of two tokens, or null when a color cannot be read.
export function contrastOf(fg, bg) {
  const a = rgbOf(fg), b = rgbOf(bg);
  if (!a || !b) return null;
  const [hi, lo] = [lum(a), lum(b)].sort((x, y) => y - x);
  return (hi + 0.05) / (lo + 0.05);
}
