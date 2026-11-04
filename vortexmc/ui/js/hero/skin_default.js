// An original default player skin, painted in code (no Mojang art is bundled): a hooded explorer. Skin tone, hair,
// jacket and trousers come from a hash of the profile name, so each offline profile looks a little different; the
// collar, cuffs and buckle take the scene accent. Every face is shaded (lit from above, darker at the edges) with a
// fine cloth grain, and the second layer adds a hood and a jacket shell for depth. Returns a 64x64 canvas in the
// standard skin layout. Pure pixel maths in `paintSkin` (tests run it without a DOM).
import { hash, hslToRgb } from './scene.js';

const TONES = [[241, 201, 160], [224, 172, 122], [198, 138, 90], [168, 106, 67], [138, 82, 50], [246, 217, 189]];
const hsl = (h, s, l) => hslToRgb(((h % 360) + 360) % 360, s, l);
const hexRgb = (hex) => (/^#[0-9a-f]{6}$/i.test(hex ?? '') ? [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16)) : [110, 140, 230]);

// Box unwrap of one body part (w x t x d pixels, unwrap at u,v): face name -> [x, y, width, height].
const faces = (u, v, w, t, d) => ({
  top: [u + d, v, w, d], bottom: [u + d + w, v, w, d],
  right: [u, v + d, d, t], front: [u + d, v + d, w, t], left: [u + d + w, v + d, d, t], back: [u + d * 2 + w, v + d, w, t],
});

export function paintSkin(name, accent) {
  const seed = hash(name || 'player');
  const rnd = (x, y, k = 0) => ((Math.imul(hash(`${seed}:${x}:${y}:${k}`), 2654435761) >>> 0) / 4294967296);
  const px = new Uint8ClampedArray(64 * 64 * 4);
  const set = (x, y, [r, g, b], a = 255) => { const i = (y * 64 + x) * 4; px[i] = r; px[i + 1] = g; px[i + 2] = b; px[i + 3] = a; };
  const mul = ([r, g, b], f) => [r * f, g * f, b * f];
  // Light from above; faces turned away are darker; the outermost rows/columns get a soft edge; cloth has grain.
  const FACE_LIGHT = { top: 1.12, front: 1, right: 0.86, left: 0.86, back: 0.78, bottom: 0.62 };
  const shade = (base, face, x0, y0, w, h, grain = 0.06) => (x, y) => {
    const fy = h > 1 ? (y - y0) / (h - 1) : 0;
    const edge = (x === x0 || x === x0 + w - 1 ? 0.94 : 1) * (y === y0 + h - 1 ? 0.92 : 1);
    return mul(base, FACE_LIGHT[face] * (1.06 - fy * 0.14) * edge * (1 - grain / 2 + rnd(x, y) * grain));
  };
  // Paint every face of a part with `pick(face, x, y)` returning [rgb, alpha] or null (leave transparent).
  const part = (u, v, size, pick, grain) => {
    for (const [face, [x0, y0, w, h]] of Object.entries(faces(u, v, ...size))) {
      for (let y = y0; y < y0 + h; y++) {
        for (let x = x0; x < x0 + w; x++) {
          const got = pick(face, x - x0, y - y0, w, h);
          if (got) set(x, y, shade(got[0], face, x0, y0, w, h, grain)(x, y), got[1] ?? 255);
        }
      }
    }
  };

  const tone = TONES[seed % TONES.length];
  const hair = hsl(seed % 360, 0.32, 0.22);
  const jh = (seed >> 3) % 360;
  const jacket = hsl(jh, 0.36, 0.33);
  const lining = hsl(jh, 0.3, 0.2);
  const trousers = hsl((seed >> 6) % 360, 0.18, 0.2);
  const boots = hsl(28, 0.35, 0.18);
  const acc = hexRgb(accent);
  const iris = hsl((seed >> 9) % 360, 0.55, 0.42);

  // Head: face on the front, hair everywhere else.
  part(0, 0, [8, 8, 8], (f, x, y) => {
    if (f !== 'front') return [f === 'bottom' ? tone : hair];
    if (y < 2 || (y === 2 && (x === 0 || x === 7))) return [hair];            // fringe and sideburns
    if (y === 3 && (x === 1 || x === 2 || x === 5 || x === 6)) return [mul(hair, 1.1)];   // brows
    if (y === 4 && (x === 1 || x === 6)) return [[236, 236, 232]];            // eye whites (outer)
    if (y === 4 && (x === 2 || x === 5)) return [iris];                        // irises (inner)
    if (y === 5 && (x === 3 || x === 4)) return [mul(tone, 0.86)];            // nose shadow
    if (y === 6 && (x === 3 || x === 4)) return [mul(tone, 0.62)];            // mouth
    return [tone];
  }, 0.03);
  // Hood (second layer): frames the face, covers top, sides and back.
  part(32, 0, [8, 8, 8], (f, x, y, w) => {
    if (f === 'front') return y === 0 || x === 0 || x === w - 1 ? [jacket] : null;
    if (f === 'bottom') return null;
    return [y >= 6 && f !== 'top' ? lining : jacket];
  }, 0.08);
  // Body: jacket with zip, accent collar and a belt with a buckle.
  part(16, 16, [8, 12, 4], (f, x, y) => {
    if (f === 'top') return [y < 2 ? acc : jacket];
    if (f === 'front') {
      if (y === 0) return [acc];
      if (y === 9) return [x === 3 || x === 4 ? acc : mul(trousers, 0.8)];
      if (y > 9) return [trousers];
      if (x === 3 || x === 4) return [x === 3 ? mul(jacket, 0.72) : mul(jacket, 0.9)];   // zip
      if (y >= 5 && y <= 6 && (x === 1 || x === 6)) return [mul(jacket, 0.82)];         // pockets
      return [jacket];
    }
    return [y >= 9 ? (y === 9 ? mul(trousers, 0.8) : trousers) : jacket];
  });
  // Jacket shell (second layer): a slightly raised collar only.
  part(16, 32, [8, 12, 4], (f, x, y) => (y === 0 && f !== 'bottom' && f !== 'top' ? [mul(acc, 0.9)] : null));
  // Arms: sleeves, an accent cuff, then hands. Classic layout for both (the slim variant crops in the viewer).
  for (const [u, v] of [[40, 16], [32, 48]]) {
    part(u, v, [4, 12, 4], (f, x, y) => {
      if (f === 'top') return [jacket];
      if (f === 'bottom') return [tone];
      if (y === 8) return [acc];
      return [y > 8 ? tone : jacket];
    });
  }
  // Legs: trousers with a knee seam, boots with a lighter welt.
  for (const [u, v] of [[0, 16], [16, 48]]) {
    part(u, v, [4, 12, 4], (f, x, y) => {
      if (f === 'top') return [trousers];
      if (f === 'bottom') return [mul(boots, 0.8)];
      if (y >= 9) return [y === 9 ? mul(boots, 1.35) : boots];
      if (y === 5) return [mul(trousers, 0.85)];
      return [trousers];
    });
  }
  return px;
}

export function drawDefaultSkin(name, accent) {
  const c = document.createElement('canvas');
  c.width = 64; c.height = 64;
  c.getContext('2d').putImageData(new ImageData(paintSkin(name, accent), 64, 64), 0, 0);
  return c;
}
