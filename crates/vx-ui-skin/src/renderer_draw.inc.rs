/// The frame buffers of one view, allocated once and reused by every frame: `px` is what the screen shows
/// (straight-alpha RGBA, w x h), `col` and `z` are the working planes drawn at `ss` times that size and
/// averaged down into `px` (so silhouettes are anti-aliased without keeping any past frame).
#[derive(Default)]
pub struct Buffer {
    pub w: usize,
    pub h: usize,
    /// RGBA bytes.
    pub px: Vec<u8>,
    z: Vec<f32>,
    col: Vec<[u8; 4]>,
    ss: usize,
    /// Working rows and columns the last frame drew on (first, past the last): only these are cleared and averaged.
    rows: (usize, usize),
    cols: (usize, usize),
}

/// Above this many output pixels the figure is drawn without supersampling (keeps the working planes small).
const SS_MAX_PIXELS: usize = 700_000;

impl Buffer {
    pub fn size(&mut self, w: usize, h: usize) {
        if w == self.w && h == self.h {
            return;
        }
        self.w = w;
        self.h = h;
        self.ss = if w * h <= SS_MAX_PIXELS { 2 } else { 1 };
        self.px = vec![0; w * h * 4];
        self.z = vec![0.0; w * h * self.ss * self.ss];
        self.col = vec![[0; 4]; w * h * self.ss * self.ss];
        self.forget();
    }
    fn forget(&mut self) {
        (self.rows, self.cols) = ((usize::MAX, 0), (usize::MAX, 0));
    }
    /// Wipes what the last frame drew.
    fn clear(&mut self) {
        if self.rows.0 >= self.rows.1 || self.cols.0 >= self.cols.1 {
            return self.forget();
        }
        let s = self.ss.max(1);
        let ws = self.w * s;
        for y in self.rows.0..self.rows.1 {
            let row = y * ws;
            self.col[row + self.cols.0..row + self.cols.1].fill([0; 4]);
            self.z[row + self.cols.0..row + self.cols.1].fill(0.0);
        }
        for y in self.rows.0 / s..self.rows.1.div_ceil(s) {
            let row = y * self.w;
            self.px[(row + self.cols.0 / s) * 4..(row + self.cols.1.div_ceil(s)) * 4].fill(0);
        }
        self.forget();
    }
    /// Release the arrays (the viewer was closed).
    pub fn free(&mut self) {
        *self = Self::default();
    }
    /// Bytes held by the planes.
    fn bytes(&self) -> usize {
        self.px.len() + self.z.len() * 4 + self.col.len() * 4
    }
    /// Average the working planes into `px`: colour of the covered samples, alpha = covered share.
    fn resolve(&mut self) {
        let s = self.ss.max(1);
        let ws = self.w * s;
        let n = (s * s) as u32;
        if self.rows.0 >= self.rows.1 || self.cols.0 >= self.cols.1 {
            return;
        }
        for y in self.rows.0 / s..self.rows.1.div_ceil(s) {
            for x in self.cols.0 / s..self.cols.1.div_ceil(s) {
                let at = y * s * ws + x * s;
                let first = self.col[at];
                // Most of the figure is flat texels: four equal samples need no averaging.
                if s == 2
                    && first == self.col[at + 1]
                    && first == self.col[at + ws]
                    && first == self.col[at + ws + 1]
                {
                    let o = (y * self.w + x) * 4;
                    self.px[o..o + 4].copy_from_slice(&first);
                    continue;
                }
                let (mut r, mut g, mut b, mut c) = (0u32, 0u32, 0u32, 0u32);
                for sy in 0..s {
                    let row = (y * s + sy) * ws + x * s;
                    for p in &self.col[row..row + s] {
                        if p[3] != 0 {
                            r += p[0] as u32;
                            g += p[1] as u32;
                            b += p[2] as u32;
                            c += 1;
                        }
                    }
                }
                let o = (y * self.w + x) * 4;
                let c1 = c.max(1);
                self.px[o] = ((r + c1 / 2) / c1) as u8;
                self.px[o + 1] = ((g + c1 / 2) / c1) as u8;
                self.px[o + 2] = ((b + c1 / 2) / c1) as u8;
                self.px[o + 3] = ((c * 255 + n / 2) / n) as u8;
            }
        }
    }
}

#[derive(Clone)]
pub struct Pose {
    pub yaw: f64,
    pub pitch: f64,
    /// Bone matrices; a bone not listed stays still.
    pub bones: [Option<M3>; 7],
    /// Share (0..1) of the height the figure fills.
    pub fit: f64,
    /// Skin pixels, + = down.
    pub lift: f64,
    pub rim: [f64; 3],
}

/// A corner on screen: x, y (working-plane pixels), 1/depth, u/depth, v/depth.
type Vtx = [f64; 5];

fn edge(a: &Vtx, b: &Vtx, x: f64, y: f64) -> f64 {
    (b[0] - a[0]) * (y - a[1]) - (b[1] - a[1]) * (x - a[0])
}

/// Top or left edge of a triangle wound so that `edge` is positive inside: a sample exactly on it belongs to this triangle.
fn top_left(a: &Vtx, b: &Vtx) -> bool {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    dy < 0.0 || (dy == 0.0 && dx > 0.0)
}

/// Narrows `span` (sample columns) to where `edge(a, b, ..)` can be positive on the row at `py`, with a sample to spare on
/// each side: the exact test runs on what is left.
fn narrow(a: &Vtx, b: &Vtx, py: f64, span: &mut (f64, f64)) {
    let dy = b[1] - a[1];
    if dy.abs() < 1e-9 {
        return;
    }
    let x = a[0] + (b[0] - a[0]) * (py - a[1]) / dy;
    if dy > 0.0 {
        span.1 = span.1.min(x + 1.0);
    } else {
        span.0 = span.0.max(x - 2.0);
    }
}

/// One triangle of a face: samples taken at pixel centres, the top-left fill rule (neighbouring triangles never
/// overlap or leave a gap), perspective-correct texel lookup (nearest), depth test on 1/z.
fn tri(b: &mut Buffer, v: [Vtx; 3], f: &Face, tex: &Texture, m: [f64; 3]) {
    let mut v = v;
    let mut area = edge(&v[0], &v[1], v[2][0], v[2][1]);
    if area.abs() < 1e-9 {
        return;
    }
    if area < 0.0 {
        v.swap(1, 2);
        area = -area;
    }
    let [a, bb, c] = v;
    let ws = b.w * b.ss;
    let hs = b.h * b.ss;
    let min_x = a[0].min(bb[0]).min(c[0]).floor().max(0.0) as usize;
    let max_x = (a[0].max(bb[0]).max(c[0]).ceil().max(0.0) as usize).min(ws.saturating_sub(1));
    let min_y = a[1].min(bb[1]).min(c[1]).floor().max(0.0) as usize;
    let max_y = (a[1].max(bb[1]).max(c[1]).ceil().max(0.0) as usize).min(hs.saturating_sub(1));
    let tl = [top_left(&bb, &c), top_left(&c, &a), top_left(&a, &bb)];
    let ia = 1.0 / area;
    if max_x < min_x || max_y < min_y {
        return;
    }
    b.rows = (b.rows.0.min(min_y), b.rows.1.max(max_y + 1));
    b.cols = (b.cols.0.min(min_x), b.cols.1.max(max_x + 1));
    let mul8 = |c: u8, k: f64| (c as f64 * k).min(255.0) as u8;
    for y in min_y..=max_y {
        let py = y as f64 + 0.5;
        let mut span = (min_x as f64, max_x as f64);
        for (from, to) in [(&bb, &c), (&c, &a), (&a, &bb)] {
            narrow(from, to, py, &mut span);
        }
        if span.0 > span.1 {
            continue;
        }
        for x in span.0 as usize..=span.1 as usize {
            let px = x as f64 + 0.5;
            let w = [edge(&bb, &c, px, py), edge(&c, &a, px, py), edge(&a, &bb, px, py)];
            if (0..3).any(|k| w[k] < 0.0 || (w[k] == 0.0 && !tl[k])) {
                continue;
            }
            let (l0, l1, l2) = (w[0] * ia, w[1] * ia, w[2] * ia);
            let iw = l0 * a[2] + l1 * bb[2] + l2 * c[2];
            let i = y * ws + x;
            if iw <= b.z[i] as f64 {
                continue;
            }
            let mut u = (l0 * a[3] + l1 * bb[3] + l2 * c[3]) / iw;
            let vv = (l0 * a[4] + l1 * bb[4] + l2 * c[4]) / iw;
            if f.flip {
                u = 1.0 - u;
            }
            let tx = f.rx + ((u * f.rw as f64).floor().max(0.0) as usize).min(f.rw - 1);
            let ty = f.ry + ((vv * f.rh as f64).floor().max(0.0) as usize).min(f.rh - 1);
            let t = (ty * tex.w + tx) * 4;
            // The base layer is opaque whatever its alpha; the second layer and the cape are alpha-tested.
            if f.overlay && tex.data[t + 3] < 128 {
                continue;
            }
            b.z[i] = iw as f32;
            b.col[i] = [
                mul8(tex.data[t], m[0]),
                mul8(tex.data[t + 1], m[1]),
                mul8(tex.data[t + 2], m[2]),
                255,
            ];
        }
    }
}

/// Draw one frame (soft_raster.js `drawFrame`) into the reused planes, then average them into `b.px`.
pub fn draw_frame(
    b: &mut Buffer,
    faces: &[Face],
    skin: &Texture,
    cape: Option<&Texture>,
    slim: bool,
    pose: &Pose,
) {
    // One soft key light from the upper left in front, plus ambient: top brightest, sides darker, nothing black.
    let key = norm([-0.35, -0.8, 0.5]);
    let rim_dir = norm([0.8, -0.3, -0.5]); // right, from behind
    b.clear();
    const DIST: f64 = 100.0;
    let cam = mul(&rx(pose.pitch), &ry(pose.yaw));
    let ss = b.ss.max(1) as f64;
    let (wf, hf) = (b.w as f64 * ss, b.h as f64 * ss);
    let f = (pose.fit * hf / 32.0).min(pose.fit * wf / 20.0) * DIST;
    let (cx, cy) = (wf / 2.0, hf / 2.0 + pose.lift * f / DIST);
    for fc in faces {
        let m = pose.bones[fc.bone as usize];
        let p = fc.bone.pivot(slim);
        let place = |q: V3| -> V3 {
            let r = match &m {
                Some(mm) => {
                    let d = app(mm, [q[0] - p[0], q[1] - p[1], q[2] - p[2]]);
                    [d[0] + p[0], d[1] + p[1], d[2] + p[2]]
                }
                None => q,
            };
            let v = app(&cam, r);
            [v[0], v[1], DIST - v[2]]
        };
        let n = match &m {
            Some(mm) => app(mm, fc.n),
            None => fc.n,
        };
        let mut nv = app(&cam, n);
        nv[2] = -nv[2];
        let pt = |du: f64, dv: f64| {
            place([
                fc.p0[0] + fc.u[0] * du + fc.v[0] * dv,
                fc.p0[1] + fc.u[1] * du + fc.v[1] * dv,
                fc.p0[2] + fc.u[2] * du + fc.v[2] * dv,
            ])
        };
        let cen = pt(0.5, 0.5);
        if nv[0] * cen[0] + nv[1] * cen[1] + nv[2] * cen[2] >= 0.0 {
            continue; // facing away
        }
        let wn = app(&cam, n);
        let kl = (wn[0] * key[0] + wn[1] * key[1] + wn[2] * key[2]).max(0.0);
        let back = (wn[0] * rim_dir[0] + wn[1] * rim_dir[1] + wn[2] * rim_dir[2]).max(0.0);
        let s = 0.55 + 0.45 * kl;
        let corner = |du: f64, dv: f64| -> Vtx {
            let mut q = pt(du, dv);
            if q[2] < 1.0 {
                q[2] = 1.0;
            }
            let iw = 1.0 / q[2];
            [cx + f * q[0] * iw, cy + f * q[1] * iw, iw, du * iw, dv * iw]
        };
        let (ca, cb, cc, cd) = (corner(0.0, 0.0), corner(1.0, 0.0), corner(1.0, 1.0), corner(0.0, 1.0));
        let mm = [
            s + 0.5 * back * pose.rim[0],
            s + 0.5 * back * pose.rim[1],
            s + 0.5 * back * pose.rim[2],
        ];
        let tex = if fc.cape { cape.unwrap_or(skin) } else { skin };
        tri(b, [ca, cb, cc], fc, tex, mm);
        tri(b, [ca, cc, cd], fc, tex, mm);
    }
    b.resolve();
}

