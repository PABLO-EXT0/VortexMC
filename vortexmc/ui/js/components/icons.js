// One icon set: Lucide (ISC), bundled as a sprite at assets/icons.svg. Names are Lucide names.
// Sizes 16, 20 (default) or 24; the stroke stays 1.5px on screen (see .icon in buttons.css).
// Add an icon: put its name in tools/icons.txt and run tools/build_icons.py.
const NS = 'http://www.w3.org/2000/svg';
const SPRITE = new URL('../../assets/icons.svg', import.meta.url).href;

export function icon(name, size) {
  const svg = document.createElementNS(NS, 'svg');
  svg.setAttribute('class', size ? `icon icon-${size}` : 'icon');
  svg.setAttribute('aria-hidden', 'true');
  svg.setAttribute('focusable', 'false');
  const use = document.createElementNS(NS, 'use');
  use.setAttribute('href', `${SPRITE}#${name}`);
  svg.append(use);
  return svg;
}
