//! hero/soft_raster.js + skin_model.js + look.js + gestures.js: the 3D player, drawn on the CPU into an RGBA buffer that the
//! window shows as an image (ADR 0001: no GPU context). Units are skin pixels; y points down, the figure stands from
//! y = -16 (top of the head) to y = 16 (feet). Pure maths: a skin and a pose in, pixels out. `Figure` is the model of
//! skin_model.js (walk in place, head follows the cursor, drag with inertia, wave, held pose, adaptive resolution); the
//! host drives it with a timer only while the viewer is visible, and drops it (and its buffers) when the page closes.

use crate::motion::{step_spring, Spring, SpringState};

type M3 = [f64; 9];
type V3 = [f64; 3];

pub fn rx(a: f64) -> M3 {
    let (s, c) = a.sin_cos();
    [1.0, 0.0, 0.0, 0.0, c, -s, 0.0, s, c]
}
pub fn ry(a: f64) -> M3 {
    let (s, c) = a.sin_cos();
    [c, 0.0, s, 0.0, 1.0, 0.0, -s, 0.0, c]
}
pub fn rz(a: f64) -> M3 {
    let (s, c) = a.sin_cos();
    [c, -s, 0.0, s, c, 0.0, 0.0, 0.0, 1.0]
}
pub fn mul(a: &M3, b: &M3) -> M3 {
    let mut o = [0.0; 9];
    for r in 0..3 {
        for c in 0..3 {
            o[r * 3 + c] = a[r * 3] * b[c] + a[r * 3 + 1] * b[3 + c] + a[r * 3 + 2] * b[6 + c];
        }
    }
    o
}
pub fn app(m: &M3, v: V3) -> V3 {
    [
        m[0] * v[0] + m[1] * v[1] + m[2] * v[2],
        m[3] * v[0] + m[4] * v[1] + m[5] * v[2],
        m[6] * v[0] + m[7] * v[1] + m[8] * v[2],
    ]
}
const IDENT: M3 = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];

/// Pixels of a picture (RGBA) with `k` = skin pixels to picture pixels (1 for 64 wide, 2 for 128...).
#[derive(Clone, Debug)]
pub struct Texture {
    pub data: Vec<u8>,
    pub w: usize,
    pub h: usize,
    pub k: usize,
}

/// Base64 PNG (`get_account_skin`'s `data`) to a texture; None when either step fails.
pub fn decode_png_b64(data: &str) -> Option<Texture> {
    use base64::Engine;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(data.trim())
        .ok()?;
    Texture::decode_png(&bytes).ok()
}

impl Texture {
    pub fn from_rgba(data: Vec<u8>, w: usize, h: usize) -> Self {
        Self {
            data,
            w,
            h,
            k: (w as f64 / 64.0).round().max(1.0) as usize,
        }
    }

    /// Decode a PNG (the bytes the backend sent). Any colour type becomes RGBA.
    pub fn decode_png(bytes: &[u8]) -> Result<Self, String> {
        let mut dec = png::Decoder::new(std::io::Cursor::new(bytes));
        dec.set_transformations(
            png::Transformations::normalize_to_color8() | png::Transformations::ALPHA,
        );
        let mut r = dec.read_info().map_err(|e| e.to_string())?;
        let mut buf = vec![0; r.output_buffer_size().ok_or("too large")?];
        let info = r.next_frame(&mut buf).map_err(|e| e.to_string())?;
        let (w, h) = (info.width as usize, info.height as usize);
        let src = &buf[..info.buffer_size()];
        let mut data = Vec::with_capacity(w * h * 4);
        match info.color_type {
            png::ColorType::Rgba => data.extend_from_slice(src),
            png::ColorType::Rgb => src
                .chunks_exact(3)
                .for_each(|p| data.extend_from_slice(&[p[0], p[1], p[2], 255])),
            png::ColorType::GrayscaleAlpha => src
                .chunks_exact(2)
                .for_each(|p| data.extend_from_slice(&[p[0], p[0], p[0], p[1]])),
            png::ColorType::Grayscale => src
                .iter()
                .for_each(|&g| data.extend_from_slice(&[g, g, g, 255])),
            png::ColorType::Indexed => return Err("indexed colour was not expanded".into()),
        }
        Ok(Self::from_rgba(data, w, h))
    }

    pub fn alpha(&self, x: usize, y: usize) -> u8 {
        self.data[(y * self.w + x) * 4 + 3]
    }
}

/// An old 64x32 skin often has an opaque block where the hat would be; the game ignores such a hat, and so do we.
fn hat_is_solid(t: &Texture) -> bool {
    (0..8 * t.k).all(|y| (32 * t.k..64 * t.k).all(|x| t.alpha(x, y) >= 128))
}

/// Where each bone turns from (a shoulder, a hip, the neck, the top of the cape).
pub const BONE_COUNT: usize = 9;

pub fn pivots(slim: bool) -> [(&'static str, V3); BONE_COUNT] {
    let ax = 4.0 + (if slim { 3.0 } else { 4.0 }) / 2.0;
    [
        ("head", [0.0, -8.0, 0.0]),
        ("body", [0.0, 0.0, 0.0]),
        ("armR", [-ax, -6.0, 0.0]),
        ("armL", [ax, -6.0, 0.0]),
        ("legR", [-2.0, 4.0, 0.0]),
        ("legL", [2.0, 4.0, 0.0]),
        ("cape", [0.0, -8.0, -2.0]),
        ("forearmR", [-ax, 0.0, 0.0]),
        ("forearmL", [ax, 0.0, 0.0]),
    ]
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Bone {
    Head,
    Body,
    ArmR,
    ArmL,
    LegR,
    LegL,
    Cape,
    ForearmR,
    ForearmL,
}
impl Bone {
    fn pivot(self, slim: bool) -> V3 {
        pivots(slim)[self as usize].1
    }
}

#[derive(Clone, Debug)]
pub struct Face {
    p0: V3,
    u: V3,
    v: V3,
    n: V3,
    bone: Bone,
    cape: bool,
    flip: bool,
    rx: usize,
    ry: usize,
    rw: usize,
    rh: usize,
}

/// Every face of the figure: corner, two edges, normal, bone, and the texture rectangle it shows.
pub fn build_faces(skin: &Texture, slim: bool, cape: Option<&Texture>) -> Vec<Face> {
    let mut faces = Vec::new();
    let legacy = skin.h == 32 * skin.k;
    let aw = if slim { 3.0 } else { 4.0 };
    let ax = 4.0 + aw / 2.0;
    #[allow(clippy::too_many_arguments)]
    let mut part = |is_cape: bool,
                    tk: usize,
                    u: f64,
                    v: f64,
                    w: f64,
                    h: f64,
                    d: f64,
                    c: V3,
                    bone: Bone,
                    grow: f64,
                    mirror: bool| {
        let (hw, hh, hd) = ((w + grow) / 2.0, (h + grow) / 2.0, (d + grow) / 2.0);
        let [cx, cy, cz] = c;
        let k = tk as f64;
        // top, bottom, right, front, left, back: [x, y, w, h] in skin pixels
        let mut r = [
            [u + d, v, w, d],
            [u + d + w, v, w, d],
            [u, v + d, d, h],
            [u + d, v + d, w, h],
            [u + d + w, v + d, d, h],
            [u + d + w + d, v + d, w, h],
        ];
        if is_cape {
            r.swap(3, 5); // the cape's outside faces away from the body
        }
        let pick = |i: usize| {
            if mirror {
                match i {
                    2 => 4,
                    4 => 2,
                    n => n,
                }
            } else {
                i
            }
        };
        let mut add = |i: usize, p0: V3, uu: V3, vv: V3, n: V3| {
            let q = r[pick(i)];
            faces.push(Face {
                p0,
                u: uu,
                v: vv,
                n,
                bone,
                cape: is_cape,
                flip: mirror,
                rx: (q[0] * k) as usize,
                ry: (q[1] * k) as usize,
                rw: (q[2] * k) as usize,
                rh: (q[3] * k) as usize,
            });
        };
        add(
            3,
            [cx - hw, cy - hh, cz + hd],
            [2.0 * hw, 0.0, 0.0],
            [0.0, 2.0 * hh, 0.0],
            [0.0, 0.0, 1.0],
        ); // front
        add(
            5,
            [cx + hw, cy - hh, cz - hd],
            [-2.0 * hw, 0.0, 0.0],
            [0.0, 2.0 * hh, 0.0],
            [0.0, 0.0, -1.0],
        ); // back
        add(
            2,
            [cx - hw, cy - hh, cz - hd],
            [0.0, 0.0, 2.0 * hd],
            [0.0, 2.0 * hh, 0.0],
            [-1.0, 0.0, 0.0],
        ); // right
        add(
            4,
            [cx + hw, cy - hh, cz + hd],
            [0.0, 0.0, -2.0 * hd],
            [0.0, 2.0 * hh, 0.0],
            [1.0, 0.0, 0.0],
        ); // left
        add(
            0,
            [cx - hw, cy - hh, cz - hd],
            [2.0 * hw, 0.0, 0.0],
            [0.0, 0.0, 2.0 * hd],
            [0.0, -1.0, 0.0],
        ); // top
        add(
            1,
            [cx - hw, cy + hh, cz + hd],
            [2.0 * hw, 0.0, 0.0],
            [0.0, 0.0, -2.0 * hd],
            [0.0, 1.0, 0.0],
        ); // bottom
    };
    let k = skin.k;
    part(
        false,
        k,
        0.0,
        0.0,
        8.0,
        8.0,
        8.0,
        [0.0, -12.0, 0.0],
        Bone::Head,
        0.0,
        false,
    );
    part(
        false,
        k,
        16.0,
        16.0,
        8.0,
        12.0,
        4.0,
        [0.0, -2.0, 0.0],
        Bone::Body,
        0.0,
        false,
    );
    part(
        false,
        k,
        40.0,
        16.0,
        aw,
        12.0,
        4.0,
        [-ax, -2.0, 0.0],
        Bone::ArmR,
        0.0,
        false,
    );
    if legacy {
        part(
            false,
            k,
            40.0,
            16.0,
            aw,
            12.0,
            4.0,
            [ax, -2.0, 0.0],
            Bone::ArmL,
            0.0,
            true,
        );
    } else {
        part(
            false,
            k,
            32.0,
            48.0,
            aw,
            12.0,
            4.0,
            [ax, -2.0, 0.0],
            Bone::ArmL,
            0.0,
            false,
        );
    }
    part(
        false,
        k,
        0.0,
        16.0,
        4.0,
        12.0,
        4.0,
        [-2.0, 10.0, 0.0],
        Bone::LegR,
        0.0,
        false,
    );
    if legacy {
        part(
            false,
            k,
            0.0,
            16.0,
            4.0,
            12.0,
            4.0,
            [2.0, 10.0, 0.0],
            Bone::LegL,
            0.0,
            true,
        );
    } else {
        part(
            false,
            k,
            16.0,
            48.0,
            4.0,
            12.0,
            4.0,
            [2.0, 10.0, 0.0],
            Bone::LegL,
            0.0,
            false,
        );
    }
    if !legacy || !hat_is_solid(skin) {
        part(
            false,
            k,
            32.0,
            0.0,
            8.0,
            8.0,
            8.0,
            [0.0, -12.0, 0.0],
            Bone::Head,
            1.0,
            false,
        );
    }
    if !legacy {
        // second layer: jacket, sleeves, trousers
        part(
            false,
            k,
            16.0,
            32.0,
            8.0,
            12.0,
            4.0,
            [0.0, -2.0, 0.0],
            Bone::Body,
            0.5,
            false,
        );
        part(
            false,
            k,
            40.0,
            32.0,
            aw,
            12.0,
            4.0,
            [-ax, -2.0, 0.0],
            Bone::ArmR,
            0.5,
            false,
        );
        part(
            false,
            k,
            48.0,
            48.0,
            aw,
            12.0,
            4.0,
            [ax, -2.0, 0.0],
            Bone::ArmL,
            0.5,
            false,
        );
        part(
            false,
            k,
            0.0,
            32.0,
            4.0,
            12.0,
            4.0,
            [-2.0, 10.0, 0.0],
            Bone::LegR,
            0.5,
            false,
        );
        part(
            false,
            k,
            0.0,
            48.0,
            4.0,
            12.0,
            4.0,
            [2.0, 10.0, 0.0],
            Bone::LegL,
            0.5,
            false,
        );
    }
    if let Some(c) = cape {
        part(
            true,
            c.k,
            0.0,
            0.0,
            10.0,
            16.0,
            1.0,
            [0.0, 0.0, -2.6],
            Bone::Cape,
            0.0,
            false,
        );
    }
    split_arm_faces(faces)
}

/// Divide each arm and sleeve at the elbow while keeping the original skin UVs.
/// The two small joint faces close the gap when the forearm turns.
fn split_arm_faces(faces: Vec<Face>) -> Vec<Face> {
    let mut result = Vec::with_capacity(faces.len() + 24);
    for f in faces {
        let lower = match f.bone {
            Bone::ArmR => Bone::ForearmR,
            Bone::ArmL => Bone::ForearmL,
            _ => {
                result.push(f);
                continue;
            }
        };
        if f.n[1] == 0.0 {
            let mut bottom = f.clone();
            for (p, v) in bottom.p0.iter_mut().zip(f.v) {
                *p += v * 0.5;
            }
            for v in &mut bottom.v {
                *v *= 0.5;
            }
            bottom.bone = lower;
            bottom.ry += f.rh / 2;
            bottom.rh -= f.rh / 2;
            let mut top = f;
            for v in &mut top.v {
                *v *= 0.5;
            }
            top.rh /= 2;
            result.push(top);
            result.push(bottom);
        } else {
            let mut joint = f.clone();
            joint.p0[1] = 0.0;
            if f.n[1] < 0.0 {
                joint.bone = lower;
            } else {
                joint.bone = f.bone;
            }
            let mut outer = f;
            if outer.n[1] > 0.0 {
                outer.bone = lower;
            }
            result.push(outer);
            result.push(joint);
        }
    }
    result
}

fn norm(v: V3) -> V3 {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    [v[0] / l, v[1] / l, v[2] / l]
}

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
    pub bones: [Option<M3>; BONE_COUNT],
    /// Share (0..1) of the height the figure fills.
    pub fit: f64,
    /// Skin pixels, + = down.
    pub lift: f64,
    pub rim: [f64; 3],
    pub roll: f64,
    pub showcase: bool,
}

#[allow(clippy::too_many_arguments)]
fn tri(
    b: &mut Buffer,
    a: [f64; 5],
    bb: [f64; 5],
    c: [f64; 5],
    f: &Face,
    tex: &Texture,
    m: [f64; 3],
    light: [f64; 3],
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
            let o = i * 4;
            b.px[o] = (tex.data[t] as f64 * m[0] + light[0]).min(255.0) as u8;
            b.px[o + 1] = (tex.data[t + 1] as f64 * m[1] + light[1]).min(255.0) as u8;
            b.px[o + 2] = (tex.data[t + 2] as f64 * m[2] + light[2]).min(255.0) as u8;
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
    let key = norm([-0.35, -0.55, 0.75]); // upper left, in front
    let rim_dir = norm([0.8, -0.3, -0.5]); // right, from behind
    b.px.fill(0);
    b.z.fill(0.0);
    const DIST: f64 = 100.0;
    let cam = mul(&rz(pose.roll), &mul(&rx(pose.pitch), &ry(pose.yaw)));
    let (wf, hf) = (b.w as f64, b.h as f64);
    let f = (pose.fit * hf / 32.0).min(pose.fit * wf / 20.0) * DIST;
    let (cx, cy) = (wf / 2.0, hf / 2.0 + pose.lift * f / DIST);
    for fc in faces {
        let m = pose.bones[fc.bone as usize];
        let p = fc.bone.pivot(slim);
        let parent = match fc.bone {
            Bone::ForearmR => Some(Bone::ArmR),
            Bone::ForearmL => Some(Bone::ArmL),
            _ => None,
        };
        let rotate_about = |q: V3, rotation: Option<M3>, pivot: V3| -> V3 {
            match rotation {
                Some(r) => {
                    let d = app(&r, [q[0] - pivot[0], q[1] - pivot[1], q[2] - pivot[2]]);
                    [d[0] + pivot[0], d[1] + pivot[1], d[2] + pivot[2]]
                }
                None => q,
            }
        };
        let place = |q: V3| -> V3 {
            let mut r = rotate_about(q, m, p);
            if let Some(upper) = parent {
                r = rotate_about(r, pose.bones[upper as usize], upper.pivot(slim));
            }
            let v = app(&cam, r);
            [v[0], v[1], DIST - v[2]]
        };
        let mut n = match &m {
            Some(mm) => app(mm, fc.n),
            None => fc.n,
        };
        if let Some(upper) = parent {
            if let Some(rotation) = pose.bones[upper as usize] {
                n = app(&rotation, n);
            }
        }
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
        let s = 0.6 + 0.45 * kl;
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
        // A little reflected light keeps the silhouette legible on very dark skins.
        // Ordinary viewers retain their original lighting.
        let edge = if pose.showcase { back * 13.0 } else { 0.0 };
        let light = [
            edge * (0.72 + 0.28 * pose.rim[0]),
            edge * (0.72 + 0.28 * pose.rim[1]),
            edge * (0.72 + 0.28 * pose.rim[2]),
        ];
        let tex = if fc.cape { cape.unwrap_or(skin) } else { skin };
        tri(b, ca, cb, cc, fc, tex, mm, light);
        tri(b, ca, cc, cd, fc, tex, mm, light);
    }
}

// ---- look.js ------------------------------------------------------------------------------------------------------

pub const MAX_YAW: f64 = 1.22; // about 70 degrees
pub const MAX_PITCH: f64 = 0.61; // about 35 degrees
pub const BODY_SHARE: f64 = 0.32; // how much of the turn the body takes
const REST: f64 = 0.002;
const HEAD: Spring = Spring {
    k: 144.0,
    c: 24.0,
    m: 1.0,
};
const BODY: Spring = Spring {
    k: 49.0,
    c: 14.0,
    m: 1.0,
};

fn soft(x: f64) -> f64 {
    (x * 1.4) / (0.4 + x.abs())
}

/// Where the figure looks, from the cursor (`cx`, `cy`), the figure's box `rect` (left, top, width, height) and the window.
pub fn look_target(cx: f64, cy: f64, rect: (f64, f64, f64, f64), win: (f64, f64)) -> (f64, f64) {
    let ex = rect.0 + rect.2 / 2.0;
    let ey = rect.1 + rect.3 * 0.2; // eye line: the head is the top fifth of the figure
    let rx_ = ex.max(win.0 - ex).max(1.0);
    let ry_ = ey.max(win.1 - ey).max(1.0);
    let nx = ((cx - ex) / rx_).clamp(-1.0, 1.0);
    let ny = ((cy - ey) / ry_).clamp(-1.0, 1.0);
    (soft(nx) * MAX_YAW, soft(ny) * MAX_PITCH)
}

#[derive(Clone, Copy, Default)]
pub struct Look {
    pub yaw: SpringState,
    pub pitch: SpringState,
    pub body: SpringState,
    pub tyaw: f64,
    pub tpitch: f64,
}

pub fn step_look(s: &mut Look, dt: f64) {
    step_spring(&mut s.yaw, s.tyaw, dt, HEAD);
    step_spring(&mut s.pitch, s.tpitch, dt, HEAD);
    step_spring(&mut s.body, s.tyaw * BODY_SHARE, dt, BODY);
}

pub fn look_settled(s: &Look) -> bool {
    [
        (s.yaw, s.tyaw),
        (s.pitch, s.tpitch),
        (s.body, s.tyaw * BODY_SHARE),
    ]
    .iter()
    .all(|(v, to)| (v.x - to).abs() < REST && v.v.abs() < REST)
}

// ---- gestures.js --------------------------------------------------------------------------------------------------

pub const WAVE_MS: f64 = 1500.0;
/// 0 at the ends of the wave, 1 in the middle: the arm goes up, swings, comes down.
pub fn wave_envelope(t: f64) -> f64 {
    (t.min(1.0 - t) * 5.0).min(1.0)
}

/// What a press and release on the figure mean: a clean click (under 6 px, under 320 ms) waits 240 ms for a second one.
pub const CLICK_PX: f64 = 6.0;
pub const CLICK_MS: f64 = 320.0;
pub const DOUBLE_MS: f64 = 240.0;
pub fn is_clean_click(dx: f64, dy: f64, held_ms: f64) -> bool {
    dx.hypot(dy) < CLICK_PX && held_ms < CLICK_MS
}

// ---- skin_model.js ------------------------------------------------------------------------------------------------

const FAST_MS: f64 = 1000.0 / 60.0;
/// The walk goes on at this pace for as long as the figure is on screen.
const IDLE_MS: f64 = 1000.0 / 30.0;
/// How early the 16 ms timer may take a frame: without it two ticks (32 ms) miss the 33 ms pace and the walk judders.
const EARLY_MS: f64 = 3.0;
const BUSY_FOR_MS: f64 = 3000.0;
const WALK_SPEED: f64 = 0.0032;
const SWING: f64 = 0.5;
const PITCH: f64 = -0.14;
const SLOW_MS: f64 = 14.0;
const FAST_ENOUGH_MS: f64 = 5.0;
const SAMPLE: u32 = 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tier {
    High,
    Normal,
    Low,
}
const TIERS: [Tier; 3] = [Tier::High, Tier::Normal, Tier::Low];

/// Rendered pixels per logical pixel by tier: every pixel is drawn on the CPU, so this is the cost knob.
pub fn render_scale(dpr: f64, tier: Tier) -> f64 {
    let d = if dpr > 0.0 { dpr } else { 1.0 };
    match tier {
        Tier::Low => d.min(1.0),
        Tier::Normal => d.min(1.5),
        Tier::High => d.clamp(1.25, 2.0),
    }
}

/// The rim colour of an accent (`#rrggbb`), white when it is none.
pub fn rim_of(accent: &str) -> [f64; 3] {
    let h = accent.trim().trim_start_matches('#');
    if h.len() != 6 || !h.chars().all(|c| c.is_ascii_hexdigit()) {
        return [1.0, 1.0, 1.0];
    }
    let n = u32::from_str_radix(h, 16).unwrap_or(0xffffff);
    [
        (n >> 16 & 255) as f64 / 255.0,
        (n >> 8 & 255) as f64 / 255.0,
        (n & 255) as f64 / 255.0,
    ]
}

fn wrap(a: f64) -> f64 {
    a.sin().atan2(a.cos())
}

/// One frame to draw away from the figure: its pose, a copy of its model (tens of KB) and its pixel buffer.
pub struct Job {
    buf: Buffer,
    faces: Vec<Face>,
    skin: Texture,
    cape: Option<Texture>,
    slim: bool,
    pose: Pose,
}

impl Job {
    pub fn draw(mut self) -> Buffer {
        draw_frame(
            &mut self.buf,
            &self.faces,
            &self.skin,
            self.cape.as_ref(),
            self.slim,
            &self.pose,
        );
        self.buf
    }
}

pub struct Figure {
    /// A `Job` holds the pixel buffer.
    out: bool,
    skin: Texture,
    cape: Option<Texture>,
    slim: bool,
    faces: Vec<Face>,
    css_w: f64,
    css_h: f64,
    dpr: f64,
    pub tier: Tier,
    fit: f64,
    lift_px: f64,
    rim: [f64; 3],
    yaw: f64,
    spin: f64,
    tilt: f64,
    phase: f64,
    want: (f64, f64),
    look: Look,
    wave: f64,
    held: bool,
    pose_amount: f64,
    showcase: bool,
    buf: Buffer,
    active: bool,
    /// Reduced motion and Lite: nothing moves by itself, a frame is drawn only after a change (`dirty`).
    still: bool,
    dirty: bool,
    busy_until: f64,
    last: f64,
    stepped: f64,
    drag: Option<(f64, f64, f64)>,
    cost_sum: f64,
    cost_n: u32,
    pub painted: bool,
}

impl Figure {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        width: f64,
        height: f64,
        dpr: f64,
        skin: Texture,
        slim: bool,
        accent: &str,
        cape: Option<Texture>,
        start_yaw: f64,
        zoom: f64,
        lift: f64,
    ) -> Self {
        let faces = build_faces(&skin, slim, cape.as_ref());
        let mut f = Self {
            out: false,
            skin,
            cape,
            slim,
            faces,
            css_w: width,
            css_h: height,
            dpr,
            tier: Tier::Normal,
            fit: (zoom * 1.06).clamp(0.5, 0.95), // above ~0.95 the head and feet leave the bitmap and are cut flat
            lift_px: -lift,
            rim: rim_of(accent),
            yaw: start_yaw,
            spin: 0.0,
            tilt: PITCH,
            phase: 0.0,
            want: (0.0, 0.0),
            look: Look::default(),
            wave: 0.0,
            held: false,
            pose_amount: 0.0,
            showcase: false,
            buf: Buffer::default(),
            active: true,
            still: false,
            dirty: true,
            busy_until: 0.0,
            last: 0.0,
            stepped: 0.0,
            drag: None,
            cost_sum: 0.0,
            cost_n: 0,
            painted: false,
        };
        f.resize_buffer();
        f
    }

    fn resize_buffer(&mut self) {
        if self.out {
            return; // sized when the frame comes back
        }
        let r = render_scale(self.dpr, self.tier);
        self.buf.size(
            ((self.css_w * r).round() as usize).max(2),
            ((self.css_h * r).round() as usize).max(2),
        );
    }

    /// The window's scale factor changed (another monitor, the UI scale): true when the picture must be drawn again.
    pub fn set_dpr(&mut self, dpr: f64) -> bool {
        if (dpr - self.dpr).abs() < 1e-4 {
            return false;
        }
        self.dpr = dpr;
        self.resize_buffer();
        true
    }

    pub fn size(&self) -> (usize, usize) {
        (self.buf.w, self.buf.h)
    }

    /// Bytes held by the pixel buffers: what closing the viewer gives back.
    pub fn buffer_bytes(&self) -> usize {
        self.buf.px.len() + self.buf.z.len() * 4
    }

    fn pose(&self, now: f64) -> Pose {
        let sw = if self.showcase {
            0.0
        } else {
            self.phase.sin() * SWING
        };
        let p = self.pose_amount;
        let breath = if self.showcase && !self.still {
            (self.phase * 0.38).sin()
        } else {
            0.0
        };
        let mut bones: [Option<M3>; BONE_COUNT] = [None; BONE_COUNT];
        bones[Bone::Head as usize] = Some(mul(
            &ry((self.look.yaw.x - self.look.body.x).clamp(-1.2, 1.2)),
            &rx(-self.look.pitch.x),
        ));
        let mut arm_r = mul(&rz(0.04 + 0.18 * p), &rx(sw));
        bones[Bone::ArmL as usize] =
            Some(mul(&rz(-0.04 - 0.5 * p), &rx(-sw * (1.0 - p) + 0.2 * p)));
        bones[Bone::LegR as usize] = Some(rx(-sw));
        bones[Bone::LegL as usize] = Some(rx(sw));
        bones[Bone::Cape as usize] = Some(rx(-(0.12 + sw.abs() * 0.12)));
        if self.wave > 0.0 {
            let t = (now - self.wave) / WAVE_MS;
            if t < 1.0 {
                let e = wave_envelope(t);
                arm_r = mul(
                    &rz((0.04 + 0.18 * p) * (1.0 - e)
                        + (std::f64::consts::PI * 0.86 + (t * 22.0).sin() * 0.2) * e),
                    &rx(sw * (1.0 - e)),
                );
            }
        }
        bones[Bone::ArmR as usize] = Some(arm_r);
        if self.showcase {
            if self.wave == 0.0 {
                bones[Bone::ArmR as usize] = Some(mul(
                    &rz(0.10 + 0.025 * breath + 0.12 * p),
                    &rx(0.10 + 0.16 * p),
                ));
            }
            bones[Bone::ArmL as usize] = Some(mul(
                &rz(-0.15 - 0.025 * breath - 0.18 * p),
                &rx(-0.16 + 0.25 * p),
            ));
            bones[Bone::ForearmR as usize] = Some(rx(0.24 + 0.3 * p));
            bones[Bone::ForearmL as usize] = Some(rx(0.13 + 0.3 * p));
            bones[Bone::LegR as usize] = Some(mul(&rz(0.035), &rx(-0.07)));
            bones[Bone::LegL as usize] = Some(mul(&rz(-0.025), &rx(0.055)));
        }
        let _ = IDENT;
        Pose {
            yaw: self.yaw + self.look.body.x + if self.showcase { -0.10 } else { 0.0 },
            pitch: self.tilt,
            bones,
            fit: self.fit,
            lift: self.lift_px,
            rim: self.rim,
            roll: if self.showcase {
                0.035 + 0.008 * breath
            } else {
                0.0
            },
            showcase: self.showcase,
        }
    }

    /// Use a relaxed full-body pose for the Home showcase.
    pub fn set_showcase(&mut self, on: bool) {
        self.showcase = on;
        self.dirty = true;
    }

    /// Draw the current pose now; returns the RGBA bytes and their size.
    pub fn render(&mut self, now: f64) -> (&[u8], usize, usize) {
        let pose = self.pose(now);
        draw_frame(
            &mut self.buf,
            &self.faces,
            &self.skin,
            self.cape.as_ref(),
            self.slim,
            &pose,
        );
        self.painted = true;
        (&self.buf.px, self.buf.w, self.buf.h)
    }

    /// A frame is being drawn elsewhere (`job`).
    pub fn drawing(&self) -> bool {
        self.out
    }

    /// The current pose as a frame to draw on another thread; the buffer is away until `give_back`.
    pub fn job(&mut self, now: f64) -> Job {
        let pose = self.pose(now);
        self.out = true;
        self.painted = true;
        Job {
            buf: std::mem::take(&mut self.buf),
            faces: self.faces.clone(),
            skin: self.skin.clone(),
            cape: self.cape.clone(),
            slim: self.slim,
            pose,
        }
    }

    /// The buffer of a drawn `job`. False when this figure has none out (it replaced the one that asked): drop the frame.
    pub fn give_back(&mut self, buf: Buffer) -> bool {
        if !self.out {
            return false;
        }
        self.out = false;
        self.buf = buf;
        true
    }

    /// Apply a size asked for while the buffer was away (call after the frame was shown).
    pub fn catch_up(&mut self) {
        self.resize_buffer();
    }

    /// Something is still moving (a drag, the inertia after it, the head following the pointer, a wave, the pose change).
    fn in_motion(&self) -> bool {
        self.drag.is_some()
            || self.spin.abs() > 1e-5
            || !look_settled(&self.look)
            || self.wave > 0.0
            || (if self.held { 1.0 } else { 0.0 } - self.pose_amount).abs() > 0.01
    }

    pub fn set_still(&mut self, on: bool) {
        self.still = on;
        self.dirty = true;
    }

    /// A still figure with nothing new to show: the owner can stop its timer until the next change.
    pub fn asleep(&self) -> bool {
        self.still && !self.dirty
    }

    pub fn wants_frame(&self, now: f64) -> bool {
        let quick = self.still || now < self.busy_until || self.in_motion();
        self.active
            && !self.asleep()
            && now - self.last >= (if quick { FAST_MS } else { IDLE_MS }) - EARLY_MS
    }

    /// One animation frame at `now` (ms). Returns false when it is too early or the viewer is paused.
    pub fn tick(&mut self, now: f64) -> bool {
        if !self.wants_frame(now) {
            return false;
        }
        let dt = (now - if self.last == 0.0 { now } else { self.last }).min(50.0);
        self.last = now;
        if self.still {
            // only what the player did is shown: no stride, no inertia, no easing
            self.dirty = false;
            self.spin = 0.0;
            self.pose_amount = if self.held { 1.0 } else { 0.0 };
            return true;
        }
        self.phase += dt * WALK_SPEED;
        if self.drag.is_none() && self.spin.abs() > 1e-5 {
            self.yaw += self.spin * dt;
            self.spin *= 0.994f64.powf(dt);
        }
        self.look.tyaw = wrap(self.want.0 - self.yaw).clamp(-1.4, 1.4);
        self.look.tpitch = self.want.1;
        step_look(&mut self.look, ((now - self.stepped) / 1000.0).min(0.1));
        self.stepped = now;
        self.pose_amount +=
            ((if self.held { 1.0 } else { 0.0 }) - self.pose_amount) * (dt * 0.01).min(1.0);
        if self.wave > 0.0 && (now - self.wave) / WAVE_MS >= 1.0 {
            self.wave = 0.0;
        }
        true
    }

    /// Feed the cost (ms) of the frame just drawn: slow frames step the resolution down, fast ones back up.
    pub fn measure(&mut self, ms: f64) {
        self.cost_sum += ms;
        self.cost_n += 1;
        if self.cost_n < SAMPLE {
            return;
        }
        let avg = self.cost_sum / self.cost_n as f64;
        self.cost_sum = 0.0;
        self.cost_n = 0;
        let i = TIERS.iter().position(|t| *t == self.tier).unwrap_or(1);
        let next = if avg > SLOW_MS && i < 2 {
            TIERS[i + 1]
        } else if avg < FAST_ENOUGH_MS && i > 0 && self.tier != Tier::Low {
            TIERS[i - 1]
        } else {
            self.tier
        };
        if next != self.tier {
            self.tier = next;
            self.resize_buffer();
        }
    }

    pub fn wake(&mut self, now: f64, ms: f64) {
        self.dirty = true;
        self.busy_until = self.busy_until.max(now + ms);
    }
    pub fn wake_default(&mut self, now: f64) {
        self.wake(now, BUSY_FOR_MS)
    }

    pub fn look_at(&mut self, now: f64, yaw: f64, pitch: f64) {
        if self.still {
            return;
        }
        self.want = (yaw, pitch);
        if !look_settled(&self.look) || yaw != 0.0 || pitch != 0.0 {
            self.wake_default(now);
        }
    }
    pub fn do_wave(&mut self, now: f64) {
        if self.still {
            return;
        }
        self.wave = now;
        self.wake(now, 2400.0);
    }
    pub fn toggle_pose(&mut self, now: f64) {
        self.held = !self.held;
        self.wake(now, 1600.0);
    }
    pub fn holding_pose(&self) -> bool {
        self.held
    }
    pub fn turn(&mut self, now: f64, radians: f64) {
        self.yaw += radians;
        self.spin = 0.0;
        self.wake_default(now);
    }
    pub fn yaw(&self) -> f64 {
        self.yaw
    }
    pub fn tilt(&self) -> f64 {
        self.tilt
    }

    /// Drag to turn (and tilt a little); the turn keeps going and slows down after you let go.
    pub fn drag_start(&mut self, now: f64, x: f64, y: f64) {
        self.drag = Some((x, y, now));
        self.spin = 0.0;
        self.wake_default(now);
    }
    pub fn drag_move(&mut self, now: f64, x: f64, y: f64) {
        let Some((x0, y0, t0)) = self.drag else {
            return;
        };
        let dx = x - x0;
        self.yaw += dx * 0.012;
        self.tilt = (self.tilt - (y - y0) * 0.004).clamp(-0.45, 0.2);
        self.spin = (dx * 0.012) / (now - t0).max(8.0);
        self.drag = Some((x, y, now));
        self.wake_default(now);
    }
    pub fn drag_end(&mut self, now: f64) {
        if let Some((_, _, t0)) = self.drag.take() {
            if now - t0 > 80.0 {
                self.spin = 0.0;
            }
            self.wake_default(now);
        }
    }

    pub fn set_skin(&mut self, now: f64, skin: Texture, slim: bool) {
        self.skin = skin;
        self.slim = slim;
        self.faces = build_faces(&self.skin, self.slim, self.cape.as_ref());
        self.wake_default(now);
    }
    pub fn set_cape(&mut self, now: f64, cape: Option<Texture>) {
        self.cape = cape;
        self.faces = build_faces(&self.skin, self.slim, self.cape.as_ref());
        self.wake(now, 600.0);
    }
    pub fn resize(&mut self, now: f64, w: f64, h: f64) {
        if w < 2.0 || h < 2.0 {
            return;
        }
        self.css_w = w;
        self.css_h = h;
        self.resize_buffer();
        self.wake(now, 600.0);
    }
    /// Paused while hidden; on return it draws at once and walks on.
    pub fn set_active(&mut self, now: f64, on: bool) {
        self.active = on;
        if on {
            self.last = 0.0;
            self.wake_default(now);
        } else {
            self.drag = None;
        }
    }
    pub fn active(&self) -> bool {
        self.active
    }
    /// The viewer closed: the buffers go back to the allocator.
    pub fn dispose(&mut self) {
        self.active = false;
        self.out = false;
        self.buf.free();
        self.faces = Vec::new();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn skin(h: usize) -> Texture {
        // a recognisable skin: every pixel opaque, colour by position
        let w = 64;
        let mut d = vec![0u8; w * h * 4];
        for y in 0..h {
            for x in 0..w {
                let i = (y * w + x) * 4;
                d[i..i + 4].copy_from_slice(&[(x * 4) as u8, (y * 4) as u8, 128, 255]);
            }
        }
        Texture::from_rgba(d, w, h)
    }

    fn covered(b: &Buffer) -> usize {
        b.px.chunks_exact(4).filter(|p| p[3] == 255).count()
    }

    /// The picture has the screen's pixels: made at the window's scale, redrawn when it changes, capped by the tier.
    #[test]
    fn the_picture_follows_the_window_scale() {
        let tex = Texture::from_rgba(vec![0; 64 * 64 * 4], 64, 64);
        let mut f = Figure::new(200.0, 400.0, 1.5, tex, false, "", None, 0.0, 0.85, 0.0);
        assert_eq!(f.size(), (300, 600));
        assert!(!f.set_dpr(1.5));
        assert!(f.set_dpr(1.25));
        assert_eq!(f.size(), (250, 500));
        f.resize(0.0, 100.0, 200.0);
        assert_eq!(f.size(), (125, 250));
        assert!(f.set_dpr(3.0));
        assert_eq!(f.size(), (150, 300), "normal tier stops at 1.5");
    }

    #[test]
    fn face_counts_match_the_js_model() {
        // Each arm and sleeve has six additional faces after splitting at the elbow.
        assert_eq!(build_faces(&skin(64), false, None).len(), 12 * 6 + 4 * 6);
        let legacy = build_faces(&skin(32), false, None).len();
        assert!(
            legacy == 6 * 6 + 2 * 6 || legacy == 7 * 6 + 2 * 6,
            "{legacy}"
        );
        assert_eq!(
            build_faces(&skin(64), true, Some(&skin(32))).len(),
            13 * 6 + 4 * 6
        );
        // a legacy skin with a solid (opaque) hat area has no hat layer; one with a see-through area keeps it
        assert_eq!(build_faces(&skin(32), false, None).len(), 6 * 6 + 2 * 6);
        let mut open = skin(32);
        open.data[40 * 4 + 3] = 0;
        assert_eq!(build_faces(&open, false, None).len(), 7 * 6 + 2 * 6);
    }

    #[test]
    fn elbow_splits_preserve_the_skin_and_sleeve_uvs() {
        for slim in [false, true] {
            for height in [32, 64] {
                let t = skin(height);
                let faces = build_faces(&t, slim, None);
                for (upper, lower) in [(Bone::ArmR, Bone::ForearmR), (Bone::ArmL, Bone::ForearmL)] {
                    let sides: Vec<_> = faces
                        .iter()
                        .filter(|f| f.bone == upper && f.n[1] == 0.0)
                        .collect();
                    assert_eq!(sides.len(), if height == 64 { 8 } else { 4 });
                    for top in sides {
                        assert_eq!(top.rh, 6);
                        assert_eq!(
                            top.rw,
                            if top.n[0] != 0.0 {
                                4
                            } else if slim {
                                3
                            } else {
                                4
                            }
                        );
                        let bottom = faces
                            .iter()
                            .find(|f| {
                                f.bone == lower
                                    && f.n == top.n
                                    && f.rx == top.rx
                                    && f.ry == top.ry + top.rh
                            })
                            .expect("lower half follows the upper half in the atlas");
                        assert_eq!(bottom.rh, top.rh);
                        assert_eq!(bottom.flip, top.flip);
                    }
                }
            }
        }
    }

    #[test]
    fn showcase_is_relaxed_and_still_mode_stays_fixed() {
        let mut f = Figure::new(200.0, 300.0, 1.0, skin(64), true, "", None, -0.6, 0.8, 0.0);
        f.set_showcase(true);
        f.set_still(true);
        let a = f.pose(0.0);
        f.phase = 1.0;
        let b = f.pose(1000.0);
        assert!(a.showcase && a.roll != 0.0);
        assert_eq!(a.roll, b.roll);
        assert_eq!(a.bones, b.bones);
        assert!(a.bones[Bone::ForearmR as usize].is_some());
        assert!(a.bones[Bone::ForearmL as usize].is_some());
        f.set_still(false);
        assert_ne!(a.roll, f.pose(1000.0).roll);
        f.set_showcase(false);
        assert!(f.pose(1000.0).bones[Bone::ForearmR as usize].is_none());
    }

    #[test]
    fn a_frame_draws_the_figure_inside_its_box_and_nothing_outside() {
        let t = skin(64);
        let faces = build_faces(&t, false, None);
        let mut b = Buffer::default();
        b.size(200, 300);
        let pose = Pose {
            yaw: -0.6,
            pitch: -0.14,
            bones: [None; BONE_COUNT],
            fit: 0.85,
            lift: 0.0,
            rim: [1.0; 3],
            roll: 0.0,
            showcase: false,
        };
        draw_frame(&mut b, &faces, &t, None, false, &pose);
        let n = covered(&b);
        assert!(n > 4000 && n < 200 * 300 / 2, "covered {n}");
        // the corners stay empty
        for (x, y) in [(0, 0), (199, 0), (0, 299), (199, 299)] {
            assert_eq!(b.px[(y * 200 + x) * 4 + 3], 0);
        }
        // the middle row of the figure (the body) is drawn
        assert_eq!(b.px[(150 * 200 + 100) * 4 + 3], 255);
    }

    #[test]
    fn turning_around_shows_the_back_and_is_deterministic() {
        let t = skin(64);
        let faces = build_faces(&t, false, None);
        let pose = |yaw| Pose {
            yaw,
            pitch: 0.0,
            bones: [None; BONE_COUNT],
            fit: 0.85,
            lift: 0.0,
            rim: [1.0; 3],
            roll: 0.0,
            showcase: false,
        };
        let (mut a, mut c, mut d) = (Buffer::default(), Buffer::default(), Buffer::default());
        for b in [&mut a, &mut c, &mut d] {
            b.size(120, 180);
        }
        draw_frame(&mut a, &faces, &t, None, false, &pose(0.0));
        draw_frame(&mut c, &faces, &t, None, false, &pose(std::f64::consts::PI));
        draw_frame(&mut d, &faces, &t, None, false, &pose(0.0));
        assert_eq!(a.px, d.px);
        assert_ne!(a.px, c.px);
        assert!(
            (covered(&a) as i64 - covered(&c) as i64).abs() < 400,
            "front and back have about the same outline"
        );
    }

    #[test]
    fn transparent_pixels_show_what_is_below() {
        let mut t = skin(64);
        for y in 0..64 {
            for x in 0..64 {
                t.data[(y * 64 + x) * 4 + 3] = 0;
            }
        }
        let faces = build_faces(&t, false, None);
        let mut b = Buffer::default();
        b.size(100, 150);
        draw_frame(
            &mut b,
            &faces,
            &t,
            None,
            false,
            &Pose {
                yaw: 0.0,
                pitch: 0.0,
                bones: [None; BONE_COUNT],
                fit: 0.85,
                lift: 0.0,
                rim: [1.0; 3],
                roll: 0.0,
                showcase: false,
            },
        );
        assert_eq!(covered(&b), 0);
    }

    #[test]
    fn look_follows_the_cursor_with_a_soft_edge() {
        let rect = (400.0, 200.0, 200.0, 400.0);
        let (y0, p0) = look_target(500.0, 280.0, rect, (1100.0, 800.0));
        assert!(
            y0.abs() < 1e-9 && p0.abs() < 1e-9,
            "cursor on the eyes: no turn"
        );
        let (y, _) = look_target(1100.0, 280.0, rect, (1100.0, 800.0));
        assert!((y - MAX_YAW).abs() < 1e-9, "the far edge is a full turn");
        let (yl, _) = look_target(-50.0, 280.0, rect, (1100.0, 800.0));
        assert!(yl < 0.0);
        let mut s = Look {
            tyaw: 0.8,
            ..Look::default()
        };
        for _ in 0..240 {
            step_look(&mut s, 1.0 / 60.0);
        }
        assert!(
            look_settled(&s)
                && (s.yaw.x - 0.8).abs() < 0.01
                && (s.body.x - 0.8 * BODY_SHARE).abs() < 0.01
        );
    }

    #[test]
    fn gestures() {
        assert!(
            is_clean_click(2.0, 2.0, 100.0)
                && !is_clean_click(10.0, 0.0, 100.0)
                && !is_clean_click(1.0, 1.0, 400.0)
        );
        assert_eq!(wave_envelope(0.0), 0.0);
        assert_eq!(wave_envelope(0.5), 1.0);
        assert!(wave_envelope(0.1) < 1.0 && (wave_envelope(0.9) - wave_envelope(0.1)).abs() < 1e-9);
    }

    #[test]
    fn figure_runs_only_when_active_and_gives_memory_back() {
        let mut f = Figure::new(
            200.0,
            300.0,
            1.0,
            skin(64),
            false,
            "#6e8ce6",
            None,
            -0.6,
            0.78,
            0.0,
        );
        assert!(f.buffer_bytes() >= 200 * 300 * 4);
        assert!(f.tick(100.0));
        assert!(!f.tick(101.0), "too early: paced at 30 fps idle");
        f.drag_start(200.0, 0.0, 0.0);
        f.drag_move(216.0, 40.0, 10.0);
        let yaw = f.yaw();
        assert!(yaw > -0.6 + 0.4);
        assert!(f.tilt() < PITCH, "dragging down tilts");
        f.drag_end(220.0);
        assert!(f.tick(240.0));
        assert!(f.yaw() > yaw, "inertia keeps turning after release");
        let (px, w, h) = f.render(250.0);
        assert_eq!((w, h, px.len()), (200, 300, 200 * 300 * 4));
        assert!(px.chunks_exact(4).any(|p| p[3] == 255));
        f.set_active(300.0, false);
        assert!(!f.wants_frame(10_000.0), "paused while hidden");
        f.set_active(400.0, true);
        assert!(f.wants_frame(400.0));
        f.dispose();
        assert_eq!(f.buffer_bytes(), 0, "closing the viewer frees the buffers");
    }

    /// Frames a 16 ms timer gets out of the figure between `from` and `to` ms, as the app drives it.
    fn frames(f: &mut Figure, from: u32, to: u32) -> usize {
        (from..to)
            .step_by(16)
            .filter(|t| !f.asleep() && f.tick(f64::from(*t)))
            .count()
    }

    /// The owner saw the walk stutter after two seconds and then stop: it must keep going, evenly, for as long as it shows.
    #[test]
    fn the_walk_never_stops_while_the_figure_is_shown() {
        let mut f = Figure::new(
            200.0,
            300.0,
            1.0,
            skin(64),
            false,
            "",
            None,
            -0.6,
            0.78,
            0.0,
        );
        f.wake(0.0, 0.0);
        frames(&mut f, 16, 60_000);
        let late = frames(&mut f, 60_000, 70_000);
        assert!(
            (300..=330).contains(&late),
            "30 fps after a minute: {late} in 10 s"
        );
        let stride = f.phase;
        frames(&mut f, 70_000, 70_100);
        assert!(f.phase > stride && !f.asleep());
        f.set_active(71_000.0, false);
        assert_eq!(
            frames(&mut f, 71_000, 72_000),
            0,
            "hidden: nothing is drawn"
        );
    }

    #[test]
    fn a_still_figure_draws_only_what_the_player_changes() {
        let mut f = Figure::new(
            200.0,
            300.0,
            1.0,
            skin(64),
            false,
            "",
            None,
            -0.6,
            0.78,
            0.0,
        );
        f.set_still(true);
        assert_eq!(frames(&mut f, 16, 10_000), 1, "one picture, then asleep");
        assert!(f.asleep() && f.phase == 0.0);
        f.look_at(10_000.0, 0.5, 0.1);
        f.do_wave(10_000.0);
        assert!(f.asleep(), "no head following and no wave");
        f.turn(10_016.0, 0.3);
        assert_eq!(frames(&mut f, 10_032, 12_000), 1, "a turn is drawn once");
        f.drag_start(12_000.0, 0.0, 0.0);
        f.drag_move(12_016.0, 40.0, 0.0);
        f.drag_end(12_020.0);
        assert_eq!(
            frames(&mut f, 12_032, 14_000),
            1,
            "and no inertia after a drag"
        );
    }

    #[test]
    fn slow_frames_step_the_resolution_down_and_fast_ones_up() {
        let mut f = Figure::new(200.0, 300.0, 2.0, skin(64), false, "", None, 0.0, 0.8, 0.0);
        assert_eq!((f.tier, f.size()), (Tier::Normal, (300, 450)));
        for _ in 0..20 {
            f.measure(30.0);
        }
        assert_eq!((f.tier, f.size()), (Tier::Low, (200, 300)));
        for _ in 0..20 {
            f.measure(1.0);
        }
        assert_eq!(f.tier, Tier::Low, "low never climbs back on its own");
        assert_eq!(render_scale(3.0, Tier::High), 2.0);
        assert_eq!(render_scale(1.0, Tier::High), 1.25);
        assert_eq!(rim_of("#ff8000"), [1.0, 128.0 / 255.0, 0.0]);
        assert_eq!(rim_of("nope"), [1.0; 3]);
    }

    #[test]
    fn png_bytes_decode_to_rgba() {
        let mut out = Vec::new();
        {
            let mut enc = png::Encoder::new(&mut out, 64, 32);
            enc.set_color(png::ColorType::Rgba);
            enc.set_depth(png::BitDepth::Eight);
            let mut w = enc.write_header().unwrap();
            let mut px = vec![0u8; 64 * 32 * 4];
            px[3] = 255;
            px[0] = 9;
            w.write_image_data(&px).unwrap();
        }
        let t = Texture::decode_png(&out).unwrap();
        assert_eq!(
            (t.w, t.h, t.k, t.data[0], t.alpha(0, 0)),
            (64, 32, 1, 9, 255)
        );
        assert!(Texture::decode_png(b"not a png").is_err());
    }
}
