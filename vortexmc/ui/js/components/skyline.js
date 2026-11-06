// An instance's own skyline: two ridges of blocks and one small light, drawn from its id, so the same instance always
// wears the same shape. Neutral on purpose: the light is the only thing that takes the accent, and only while it runs.
const NS = 'http://www.w3.org/2000/svg';
const WIDTH = 480;
const HEIGHT = 72;
const COLUMN = 10;
const BLOCK = 6;   // a slice crop keeps blocks square at every size, so nothing stretches between a card and the plate

// FNV-1a, then mulberry32: small, stable, and no two runs differ.
export function hash(text) {
  let x = 2166136261;
  for (const ch of String(text)) x = Math.imul(x ^ ch.codePointAt(0), 16777619);
  return x >>> 0;
}
export function randomFrom(seed) {
  let a = seed;
  return () => {
    a = (a + 0x6d2b79f5) | 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

function ridge(random, low, high) {
  const heights = [];
  let level = low + Math.floor(random() * (high - low + 1));
  let hold = 0;
  for (let i = 0; i <= WIDTH / COLUMN; i++) {
    if (hold-- <= 0) {
      level = Math.max(low, Math.min(high, level + Math.round((random() - 0.5) * 4)));
      hold = Math.floor(random() * 4);
    }
    heights.push(level);
  }
  return heights;
}

const pathOf = (heights) => `M0 ${HEIGHT}${heights.map((n, i) => `V${HEIGHT - n * BLOCK}H${(i + 1) * COLUMN}`).join('')}V${HEIGHT}Z`;

// Pure, so a test can check that an id gives one shape and two ids give two.
export function skylineShape(id) {
  const random = randomFrom(hash(id));
  const far = ridge(random, 3, 8);
  const near = ridge(random, 1, 5);
  const column = 8 + Math.floor(random() * (near.length - 16));
  return { far: pathOf(far), near: pathOf(near), light: { x: column * COLUMN + 3, y: HEIGHT - near[column] * BLOCK - BLOCK } };
}

const svg = (tag, attrs) => {
  const el = document.createElementNS(NS, tag);
  for (const [k, v] of Object.entries(attrs)) el.setAttribute(k, String(v));
  return el;
};

export function skyline(id, { className = '' } = {}) {
  const shape = skylineShape(id);
  const el = svg('svg', { class: `sky ${className}`.trim(), viewBox: `0 0 ${WIDTH} ${HEIGHT}`, preserveAspectRatio: 'xMidYMax slice', 'aria-hidden': 'true', focusable: 'false' });
  el.append(svg('path', { class: 'sky-far', d: shape.far }), svg('path', { class: 'sky-near', d: shape.near }),
    svg('rect', { class: 'sky-light', x: shape.light.x, y: shape.light.y, width: 4, height: 4 }));
  return el;
}
