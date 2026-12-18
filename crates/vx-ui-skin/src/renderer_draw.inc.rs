/// A frame buffer that keeps its arrays between frames of the same size.
#[derive(Default)]
pub struct Buffer {
    pub w: usize,
    pub h: usize,
    /// RGBA bytes.
    pub px: Vec<u8>,
    z: Vec<f32>,
}

impl Buffer {
    pub fn size(&mut self, w: usize, h: usize) {
        if w == self.w && h == self.h {
            return;
        }
        self.w = w;
        self.h = h;
        self.px = vec![0; w * h * 4];
        self.z = vec![0.0; w * h];
    }
    /// Release the arrays (the viewer was closed).
    pub fn free(&mut self) {
        *self = Self::default();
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

/// Brightness of a face's one-pixel edge (the rim that separates neighbouring cubes).
const EDGE_SHADE: f64 = 0.72;

#[allow(clippy::too_many_arguments)]
fn tri(
    b: &mut Buffer,
    a: [f64; 5],
    bb: [f64; 5],
    c: [f64; 5],
    f: &Face,
    tex: &Texture,
    m: [f64; 3],
    edge: [f64; 2],
) {
    let (w, h) = (b.w as i64, b.h as i64);
    let min_x = a[0].min(bb[0]).min(c[0]).floor().max(0.0) as i64;
    let max_x = (a[0].max(bb[0]).max(c[0]).ceil() as i64).min(w - 1);
    let min_y = a[1].min(bb[1]).min(c[1]).floor().max(0.0) as i64;
    let max_y = (a[1].max(bb[1]).max(c[1]).ceil() as i64).min(h - 1);
    let den = (bb[1] - c[1]) * (a[0] - c[0]) + (c[0] - bb[0]) * (a[1] - c[1]);
    if den.abs() < 1e-6 {
        return;
    }
    let id = 1.0 / den;
    for y in min_y..=max_y {
        let py = y as f64 + 0.5;
        for x in min_x..=max_x {
            let px = x as f64 + 0.5;
            let l0 = ((bb[1] - c[1]) * (px - c[0]) + (c[0] - bb[0]) * (py - c[1])) * id;
            let l1 = ((c[1] - a[1]) * (px - c[0]) + (a[0] - c[0]) * (py - c[1])) * id;
            let l2 = 1.0 - l0 - l1;
            if l0 < -1e-4 || l1 < -1e-4 || l2 < -1e-4 {
                continue;
            }
            let iw = l0 * a[2] + l1 * bb[2] + l2 * c[2];
            let i = (y * w + x) as usize;
            if iw <= b.z[i] as f64 {
                continue;
            }
            let mut u = (l0 * a[3] + l1 * bb[3] + l2 * c[3]) / iw;
            let v = (l0 * a[4] + l1 * bb[4] + l2 * c[4]) / iw;
            if f.flip {
                u = 1.0 - u;
            }
            let tx =
                (f.rx + (u * f.rw as f64).floor().max(0.0) as usize).clamp(f.rx, f.rx + f.rw - 1);
            let ty =
                (f.ry + (v * f.rh as f64).floor().max(0.0) as usize).clamp(f.ry, f.ry + f.rh - 1);
            let t = (ty * tex.w + tx) * 4;
            if tex.data[t + 3] < 128 {
                continue; // see-through pixel: the layer below (or the scene) shows
            }
            b.z[i] = iw as f32;
            // A one-pixel darker rim on every cube face, so the limbs and the head read apart.
            let rim = if u.min(1.0 - u) < edge[0] || v.min(1.0 - v) < edge[1] { EDGE_SHADE } else { 1.0 };
            let o = i * 4;
            b.px[o] = (tex.data[t] as f64 * m[0] * rim).min(255.0) as u8;
            b.px[o + 1] = (tex.data[t + 1] as f64 * m[1] * rim).min(255.0) as u8;
            b.px[o + 2] = (tex.data[t + 2] as f64 * m[2] * rim).min(255.0) as u8;
            b.px[o + 3] = 255;
        }
    }
}

/// Draw one frame (soft_raster.js `drawFrame`).
pub fn draw_frame(
    b: &mut Buffer,
    faces: &[Face],
    skin: &Texture,
    cape: Option<&Texture>,
    slim: bool,
    pose: &Pose,
) {
    let key = norm([-0.7, -0.45, 0.55]); // upper left, in front
    let rim_dir = norm([0.8, -0.3, -0.5]); // right, from behind
    b.px.fill(0);
    b.z.fill(0.0);
    const DIST: f64 = 100.0;
    let cam = mul(&rx(pose.pitch), &ry(pose.yaw));
    let (wf, hf) = (b.w as f64, b.h as f64);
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
        let s = 0.62 + 0.5 * kl; // ambient floor: faces turned from the key light stay readable on dark skins
        let corner = |du: f64, dv: f64| -> [f64; 5] {
            let mut q = pt(du, dv);
            if q[2] < 1.0 {
                q[2] = 1.0;
            }
            let iw = 1.0 / q[2];
            [cx + f * q[0] * iw, cy + f * q[1] * iw, iw, du * iw, dv * iw]
        };
        let (ca, cb, cc, cd) = (
            corner(0.0, 0.0),
            corner(1.0, 0.0),
            corner(1.0, 1.0),
            corner(0.0, 1.0),
        );
        let mm = [
            s + 0.5 * back * pose.rim[0],
            s + 0.5 * back * pose.rim[1],
            s + 0.5 * back * pose.rim[2],
        ];
        // One pixel in face coordinates, so the rim stays one pixel wide at any zoom.
        let wpx = ((ca[0] - cb[0]).powi(2) + (ca[1] - cb[1]).powi(2)).sqrt().max(1.0);
        let hpx = ((ca[0] - cd[0]).powi(2) + (ca[1] - cd[1]).powi(2)).sqrt().max(1.0);
        let edge = [(1.0 / wpx).min(0.5), (1.0 / hpx).min(0.5)];
        let tex = if fc.cape { cape.unwrap_or(skin) } else { skin };
        tri(b, ca, cb, cc, fc, tex, mm, edge);
        tri(b, ca, cc, cd, fc, tex, mm, edge);
    }
}

// ---- look.js ------------------------------------------------------------------------------------------------------

pub const MAX_YAW: f64 = 1.22; // about 70 degrees
pub const MAX_PITCH: f64 = 0.61; // about 35 degrees
pub const BODY_SHARE: f64 = 0.32; // how much of the turn the body takes
const REST: f64 = 0.002;
