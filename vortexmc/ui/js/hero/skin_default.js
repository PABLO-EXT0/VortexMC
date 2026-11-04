// An original default player skin, painted in code (no Mojang art is bundled). A hooded explorer with a visor in
// the profile's accent colour; skin tone, hair and jacket come from a hash of the profile name, so each offline
// profile looks a little different. Returns a 64x64 canvas in the standard skin layout.
import { hash, hslToRgb, toHex } from './scene.js';

const TONES = ['#f1c9a0', '#e0ac7a', '#c68a5a', '#a86a43', '#8a5232', '#f6d9bd'];
const hsl = (h, s, l) => toHex(hslToRgb(((h % 360) + 360) % 360, s, l));

// All six faces of one body part (a box of w x t x d skin pixels whose unwrap starts at u,v).
function part(g, u, v, [w, t, d], colors) {
  const rect = (name, x, y, rw, rh) => { g.fillStyle = colors[name] ?? colors.all; g.fillRect(x, y, rw, rh); };
  rect('top', u + d, v, w, d); rect('bottom', u + d + w, v, w, d);
  rect('right', u, v + d, d, t); rect('front', u + d, v + d, w, t);
  rect('left', u + d + w, v + d, d, t); rect('back', u + d * 2 + w, v + d, w, t);
}

export function drawDefaultSkin(name, accent) {
  const seed = hash(name || 'player');
  const tone = TONES[seed % TONES.length];
  const hair = hsl(seed % 360, 0.35, 0.24);
  const jacket = hsl((seed >> 3) % 360, 0.38, 0.34);
  const jacketDark = hsl((seed >> 3) % 360, 0.38, 0.24);
  const trousers = hsl((seed >> 6) % 360, 0.2, 0.2);
  const c = document.createElement('canvas');
  c.width = 64; c.height = 64;
  const g = c.getContext('2d');
  part(g, 0, 0, [8, 8, 8], { all: tone, top: hair, back: hair, right: hair, left: hair });
  g.fillStyle = hair; g.fillRect(8, 8, 8, 2);                       // fringe
  g.fillRect(8, 10, 1, 1); g.fillRect(15, 10, 1, 1);
  g.fillStyle = accent; g.fillRect(8, 11, 8, 2);                    // visor band
  g.fillStyle = hsl(seed % 360, 0.25, 0.1); g.fillRect(9, 11, 2, 2); g.fillRect(13, 11, 2, 2);
  g.fillStyle = hsl(seed % 360, 0.3, 0.38); g.fillRect(11, 14, 2, 1);
  part(g, 16, 16, [8, 12, 4], { all: jacket, back: jacketDark });
  g.fillStyle = accent; g.fillRect(23, 20, 2, 12);                  // zip stripe
  g.fillStyle = trousers; g.fillRect(20, 29, 8, 1);                 // belt
  for (const [u, v] of [[40, 16], [32, 48]]) {
    part(g, u, v, [4, 12, 4], { all: jacket });
    g.fillStyle = tone;
    for (const x of [u, u + 4, u + 8, u + 12]) g.fillRect(x, v + 13, 4, 3);    // hands, on every face
  }
  for (const [u, v] of [[0, 16], [16, 48]]) {
    part(g, u, v, [4, 12, 4], { all: trousers });
    g.fillStyle = accent;
    for (const x of [u, u + 4, u + 8, u + 12]) g.fillRect(x, v + 13, 4, 3);    // boots, on every face
  }
  return c;
}
