// The player figure drawn on the CPU into a plain 2D canvas: no WebGL, so it looks and moves the same on every
// machine and webview (software GL, blocked GPUs, WebKitGTK). Pure: geometry from a skin picture, a pose in, pixels
// out. Units are skin pixels; y points down, the figure stands from y = -16 (top of the head) to y = 16 (feet).

// Rotation matrices, row-major 3x3.
const rx = (a) => { const c = Math.cos(a), s = Math.sin(a); return [1, 0, 0, 0, c, -s, 0, s, c]; };
const ry = (a) => { const c = Math.cos(a), s = Math.sin(a); return [c, 0, s, 0, 1, 0, -s, 0, c]; };
const rz = (a) => { const c = Math.cos(a), s = Math.sin(a); return [c, -s, 0, s, c, 0, 0, 0, 1]; };
const mul = (A, B) => [
  A[0] * B[0] + A[1] * B[3] + A[2] * B[6], A[0] * B[1] + A[1] * B[4] + A[2] * B[7], A[0] * B[2] + A[1] * B[5] + A[2] * B[8],
  A[3] * B[0] + A[4] * B[3] + A[5] * B[6], A[3] * B[1] + A[4] * B[4] + A[5] * B[7], A[3] * B[2] + A[4] * B[5] + A[5] * B[8],
  A[6] * B[0] + A[7] * B[3] + A[8] * B[6], A[6] * B[1] + A[7] * B[4] + A[8] * B[7], A[6] * B[2] + A[7] * B[5] + A[8] * B[8],
];
const app = (M, v) => [M[0] * v[0] + M[1] * v[1] + M[2] * v[2], M[3] * v[0] + M[4] * v[1] + M[5] * v[2], M[6] * v[0] + M[7] * v[1] + M[8] * v[2]];
export const matrix = { rx, ry, rz, mul, app };

/** Pixels of a picture as { data, w, h, k } (k = skin pixels to picture pixels: 1 for 64 wide, 2 for 128...). */
export function readTexture(image) {
  const w = image.naturalWidth || image.width; const hgt = image.naturalHeight || image.height;
  const c = document.createElement('canvas');
  c.width = w; c.height = hgt;
  const g = c.getContext('2d', { willReadFrequently: true });
  g.drawImage(image, 0, 0);
  return { data: g.getImageData(0, 0, w, hgt).data, w, h: hgt, k: Math.max(1, Math.round(w / 64)) };
}

// An old 64x32 skin often has an opaque block where the hat would be; the game ignores such a hat, and so do we.
function hatIsSolid(T) {
  const { data, w, k } = T;
  for (let y = 0; y < 8 * k; y++) for (let x = 32 * k; x < 64 * k; x++) if (data[(y * w + x) * 4 + 3] < 128) return false;
  return true;
}

// Where each bone turns from (a shoulder, a hip, the neck, the top of the cape).
export const pivots = (slim) => {
  const ax = 4 + (slim ? 3 : 4) / 2;
  return { head: [0, -8, 0], body: [0, 0, 0], armR: [-ax, -6, 0], armL: [ax, -6, 0], legR: [-2, 4, 0], legL: [2, 4, 0], cape: [0, -8, -2] };
};

/** Every face of the figure: corner, two edges, normal, bone, and the texture rectangle it shows. */
export function buildFaces(T, slim = false, C = null) {
  const faces = [];
  const k = T.k; const legacy = T.h === 32 * k; const aw = slim ? 3 : 4; const ax = 4 + aw / 2;
  const part = (tex, u, v, w, h, d, c, bone, { grow = 0, mirror = false, cape = false } = {}) => {
    const hw = (w + grow) / 2; const hh = (h + grow) / 2; const hd = (d + grow) / 2; const [cx, cy, cz] = c;
    const kk = tex.k;
    const R = { top: [u + d, v, w, d], bottom: [u + d + w, v, w, d], right: [u, v + d, d, h],
      front: [u + d, v + d, w, h], left: [u + d + w, v + d, d, h], back: [u + d + w + d, v + d, w, h] };
    if (cape) { const f = R.front; R.front = R.back; R.back = f; }   // the cape's outside faces away from the body
    const pick = (n) => (mirror ? (n === 'right' ? 'left' : n === 'left' ? 'right' : n) : n);
    const add = (n, P0, U, V, N) => {
      const r = R[pick(n)];
      faces.push({ P0, U, V, N, bone, tex, flip: mirror, rx: r[0] * kk, ry: r[1] * kk, rw: r[2] * kk, rh: r[3] * kk });
    };
    add('front', [cx - hw, cy - hh, cz + hd], [2 * hw, 0, 0], [0, 2 * hh, 0], [0, 0, 1]);
    add('back', [cx + hw, cy - hh, cz - hd], [-2 * hw, 0, 0], [0, 2 * hh, 0], [0, 0, -1]);
    add('right', [cx - hw, cy - hh, cz - hd], [0, 0, 2 * hd], [0, 2 * hh, 0], [-1, 0, 0]);
    add('left', [cx + hw, cy - hh, cz + hd], [0, 0, -2 * hd], [0, 2 * hh, 0], [1, 0, 0]);
    add('top', [cx - hw, cy - hh, cz - hd], [2 * hw, 0, 0], [0, 0, 2 * hd], [0, -1, 0]);
    add('bottom', [cx - hw, cy + hh, cz + hd], [2 * hw, 0, 0], [0, 0, -2 * hd], [0, 1, 0]);
  };
  part(T, 0, 0, 8, 8, 8, [0, -12, 0], 'head');
  part(T, 16, 16, 8, 12, 4, [0, -2, 0], 'body');
  part(T, 40, 16, aw, 12, 4, [-ax, -2, 0], 'armR');
  if (legacy) part(T, 40, 16, aw, 12, 4, [ax, -2, 0], 'armL', { mirror: true }); else part(T, 32, 48, aw, 12, 4, [ax, -2, 0], 'armL');
  part(T, 0, 16, 4, 12, 4, [-2, 10, 0], 'legR');
  if (legacy) part(T, 0, 16, 4, 12, 4, [2, 10, 0], 'legL', { mirror: true }); else part(T, 16, 48, 4, 12, 4, [2, 10, 0], 'legL');
  if (!legacy || !hatIsSolid(T)) part(T, 32, 0, 8, 8, 8, [0, -12, 0], 'head', { grow: 1 });
  if (!legacy) {                                         // second layer: jacket, sleeves, trousers
    part(T, 16, 32, 8, 12, 4, [0, -2, 0], 'body', { grow: 0.5 });
    part(T, 40, 32, aw, 12, 4, [-ax, -2, 0], 'armR', { grow: 0.5 });
    part(T, 48, 48, aw, 12, 4, [ax, -2, 0], 'armL', { grow: 0.5 });
    part(T, 0, 32, 4, 12, 4, [-2, 10, 0], 'legR', { grow: 0.5 });
    part(T, 0, 48, 4, 12, 4, [2, 10, 0], 'legL', { grow: 0.5 });
  }
  if (C) part(C, 0, 0, 10, 16, 1, [0, 0, -2.6], 'cape', { cape: true });
  return faces;
}

const KEY = (() => { const v = [-0.35, -0.55, 0.75]; const l = Math.hypot(...v); return v.map((n) => n / l); })();   // upper left, in front
const RIM = (() => { const v = [0.8, -0.3, -0.5]; const l = Math.hypot(...v); return v.map((n) => n / l); })();     // right, from behind

/** A frame buffer that keeps its arrays between frames of the same size. */
export function newBuffer(ctx) {
  const B = { W: 0, H: 0, img: null, u32: null, z: null };
  B.size = (w, h) => {
    if (w === B.W && h === B.H) return;
    B.W = w; B.H = h;
    B.img = ctx.createImageData(w, h);
    B.u32 = new Uint32Array(B.img.data.buffer); B.z = new Float32Array(w * h);
  };
  return B;
}

function tri(B, a, b, c, F, mr, mg, mb) {
  const { W, H, u32, z } = B;
  const minX = Math.max(0, Math.floor(Math.min(a[0], b[0], c[0]))); const maxX = Math.min(W - 1, Math.ceil(Math.max(a[0], b[0], c[0])));
  const minY = Math.max(0, Math.floor(Math.min(a[1], b[1], c[1]))); const maxY = Math.min(H - 1, Math.ceil(Math.max(a[1], b[1], c[1])));
  const den = (b[1] - c[1]) * (a[0] - c[0]) + (c[0] - b[0]) * (a[1] - c[1]);
  if (Math.abs(den) < 1e-6) return;
  const id = 1 / den; const T = F.tex.data; const TW = F.tex.w;
  for (let y = minY; y <= maxY; y++) {
    const py = y + 0.5;
    for (let x = minX; x <= maxX; x++) {
      const px = x + 0.5;
      const l0 = ((b[1] - c[1]) * (px - c[0]) + (c[0] - b[0]) * (py - c[1])) * id;
      const l1 = ((c[1] - a[1]) * (px - c[0]) + (a[0] - c[0]) * (py - c[1])) * id;
      const l2 = 1 - l0 - l1;
      if (l0 < -1e-4 || l1 < -1e-4 || l2 < -1e-4) continue;
      const iw = l0 * a[2] + l1 * b[2] + l2 * c[2]; const i = y * W + x;
      if (iw <= z[i]) continue;
      let u = (l0 * a[3] + l1 * b[3] + l2 * c[3]) / iw;
      const v = (l0 * a[4] + l1 * b[4] + l2 * c[4]) / iw;
      if (F.flip) u = 1 - u;
      const tx = Math.min(F.rx + F.rw - 1, Math.max(F.rx, F.rx + Math.floor(u * F.rw)));
      const ty = Math.min(F.ry + F.rh - 1, Math.max(F.ry, F.ry + Math.floor(v * F.rh)));
      const t = (ty * TW + tx) * 4;
      if (T[t + 3] < 128) continue;                       // see-through pixel: the layer below (or the scene) shows
      z[i] = iw;
      u32[i] = 0xff000000 | (Math.min(255, T[t + 2] * mb) << 16) | (Math.min(255, T[t + 1] * mg) << 8) | Math.min(255, T[t] * mr);
    }
  }
}

/**
 * Draw one frame. pose: { yaw, pitch (camera, radians), bones: { name: matrix }, fit (0..1 of the height), lift
 * (skin pixels, + = down), rim: [r, g, b] 0..1 }. Bones not listed stay still.
 */
export function drawFrame(B, faces, slim, pose) {
  const { W, H, u32, z } = B;
  u32.fill(0); z.fill(0);
  const P = pivots(slim); const DIST = 100;
  const cam = mul(rx(pose.pitch), ry(pose.yaw));
  const f = Math.min(pose.fit * H / 32, pose.fit * W / 20) * DIST;
  const cx = W / 2; const cy = H / 2 + (pose.lift || 0) * f / DIST;
  const rim = pose.rim || [1, 1, 1];
  for (const F of faces) {
    const M = pose.bones[F.bone] || null; const p = P[F.bone];
    const place = (q) => {
      let r = q;
      if (M) { const d = app(M, [q[0] - p[0], q[1] - p[1], q[2] - p[2]]); r = [d[0] + p[0], d[1] + p[1], d[2] + p[2]]; }
      const v = app(cam, r);
      return [v[0], v[1], DIST - v[2]];
    };
    const n = M ? app(M, F.N) : F.N;
    const nv = app(cam, n); nv[2] = -nv[2];
    const pt = (du, dv) => place([F.P0[0] + F.U[0] * du + F.V[0] * dv, F.P0[1] + F.U[1] * du + F.V[1] * dv, F.P0[2] + F.U[2] * du + F.V[2] * dv]);
    const cen = pt(0.5, 0.5);
    if (nv[0] * cen[0] + nv[1] * cen[1] + nv[2] * cen[2] >= 0) continue;   // facing away
    const wn = app(cam, n);
    const key = Math.max(0, wn[0] * KEY[0] + wn[1] * KEY[1] + wn[2] * KEY[2]);
    const back = Math.max(0, wn[0] * RIM[0] + wn[1] * RIM[1] + wn[2] * RIM[2]);
    const s = 0.6 + 0.45 * key;
    const corner = (du, dv) => {
      const q = pt(du, dv);
      if (q[2] < 1) q[2] = 1;
      const iw = 1 / q[2];
      return [cx + f * q[0] * iw, cy + f * q[1] * iw, iw, du * iw, dv * iw];
    };
    const A = corner(0, 0); const Bc = corner(1, 0); const C = corner(1, 1); const D = corner(0, 1);
    const mr = s + 0.5 * back * rim[0]; const mg = s + 0.5 * back * rim[1]; const mb = s + 0.5 * back * rim[2];
    tri(B, A, Bc, C, F, mr, mg, mb); tri(B, A, C, D, F, mr, mg, mb);
  }
}
