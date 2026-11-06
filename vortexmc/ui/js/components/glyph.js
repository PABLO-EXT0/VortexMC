// A project with no picture still gets its own mark: five by five blocks, mirrored, drawn from its id, so the same project
// always looks the same and two projects look different. Neutral on purpose, like the skyline: results are told apart by
// shape, and color stays for what needs reading.
import { hash, randomFrom } from './skyline.js';

const NS = 'http://www.w3.org/2000/svg';
const SIZE = 5;
const MIDDLE = Math.ceil(SIZE / 2);

// Pure, so a test can check that an id gives one pattern. Returns the filled cells as [x, y].
export function glyphCells(id) {
  const random = randomFrom(hash(id));
  const cells = [];
  for (let y = 0; y < SIZE; y++) {
    for (let x = 0; x < MIDDLE; x++) {
      if (random() < 0.55) { cells.push([x, y]); if (x !== SIZE - 1 - x) cells.push([SIZE - 1 - x, y]); }
    }
  }
  return cells.length >= SIZE ? cells : [...cells, [2, 1], [2, 2], [2, 3], [1, 2], [3, 2]];
}

export function glyph(id, { className = '' } = {}) {
  const el = document.createElementNS(NS, 'svg');
  el.setAttribute('class', `glyph ${className}`.trim());
  el.setAttribute('viewBox', `-1 -1 ${SIZE + 2} ${SIZE + 2}`);
  el.setAttribute('aria-hidden', 'true');
  el.setAttribute('focusable', 'false');
  for (const [x, y] of glyphCells(id)) {
    const r = document.createElementNS(NS, 'rect');
    for (const [k, v] of [['x', x], ['y', y], ['width', 1], ['height', 1]]) r.setAttribute(k, String(v));
    el.append(r);
  }
  return el;
}
