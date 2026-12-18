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
                .as_chunks::<3>().0.iter()
                .for_each(|p| data.extend_from_slice(&[p[0], p[1], p[2], 255])),
            png::ColorType::GrayscaleAlpha => src
                .as_chunks::<2>().0.iter()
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
pub fn pivots(slim: bool) -> [(&'static str, V3); 7] {
    let ax = 4.0 + if slim { 3.0 } else { 4.0 } / 2.0;
    [
        ("head", [0.0, -8.0, 0.0]),
        ("body", [0.0, 0.0, 0.0]),
        ("armR", [-ax, -6.0, 0.0]),
        ("armL", [ax, -6.0, 0.0]),
        ("legR", [-2.0, 4.0, 0.0]),
        ("legL", [2.0, 4.0, 0.0]),
        ("cape", [0.0, -8.0, -2.0]),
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
    /// Second layer (hat, jacket, sleeves) or cape: alpha-tested. The base layer ignores alpha.
    overlay: bool,
    rx: usize,
    ry: usize,
    rw: usize,
    rh: usize,
}

/// Every face of the figure: corner, two edges, normal, bone, and the texture rectangle it shows.
pub fn build_faces(skin: &Texture, slim: bool, cape: Option<&Texture>) -> Vec<Face> {
    build_faces_with(skin, slim, cape, 1.0)
}

/// `build_faces` with the hat layer grown by `hat_grow` skin pixels (1.0 is the game's; the Home hero uses more for a visible brim).
pub fn build_faces_with(skin: &Texture, slim: bool, cape: Option<&Texture>, hat_grow: f64) -> Vec<Face> {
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
                overlay: is_cape || grow > 0.0,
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
            hat_grow,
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
    faces
}

fn norm(v: V3) -> V3 {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    [v[0] / l, v[1] / l, v[2] / l]
}
