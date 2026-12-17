//! Glass without `backdrop-filter` (ADR 0001): the backdrop is painted once into a small pixel buffer (the chosen
//! picture, or backdrop.css's gradient, under the scrim), a blurred and saturated copy of it is made once, and every
//! glass panel draws that copy clipped to its own rectangle, with its tint, sheen and edges on top. Nothing is blurred
//! per frame; a change of picture, size, blur or theme remakes the two buffers. Both are half resolution (they are
//! soft anyway), so a 1400x900 window costs about 2.5 MB with glass and nothing without it.
//! Deviation D1: content that moves under a panel is not blurred, only the backdrop is.

use crate::colorcore as cc;
use serde_json::Value;

/// Straight RGBA8 pixels.
#[derive(Clone, Debug, PartialEq)]
pub struct Pixels {
    pub w: usize,
    pub h: usize,
    pub data: Vec<u8>,
}

impl Pixels {
    pub fn new(w: usize, h: usize) -> Self {
        Pixels {
            w,
            h,
            data: vec![255; w * h * 4],
        }
    }
    pub fn bytes(&self) -> usize {
        self.data.len()
    }
    pub fn px(&self, x: usize, y: usize) -> [u8; 4] {
        let i = (y * self.w + x) * 4;
        [
            self.data[i],
            self.data[i + 1],
            self.data[i + 2],
            self.data[i + 3],
        ]
    }
}

/// Box sizes whose three passes approximate a Gaussian of `sigma` ("Fast Gaussian Blur", Ivan Kutskir).
fn boxes_for_gauss(sigma: f64, n: usize) -> Vec<usize> {
    let w_ideal = ((12.0 * sigma * sigma / n as f64) + 1.0).sqrt();
    let mut wl = w_ideal.floor() as i64;
    if wl % 2 == 0 {
        wl -= 1;
    }
    let wu = wl + 2;
    let m_ideal = (12.0 * sigma * sigma
        - n as f64 * (wl * wl) as f64
        - 4.0 * n as f64 * wl as f64
        - 3.0 * n as f64)
        / (-4.0 * wl as f64 - 4.0);
    let m = m_ideal.round() as usize;
    (0..n)
        .map(|i| if i < m { wl } else { wu }.max(1) as usize)
        .collect()
}

/// One horizontal box blur of radius `r` over `channels` interleaved channels, edges clamped.
fn box_h(src: &[f32], dst: &mut [f32], w: usize, h: usize, r: usize, ch: usize) {
    let div = (2 * r + 1) as f32;
    for y in 0..h {
        let row = y * w * ch;
        for c in 0..ch {
            let at = |x: isize| src[row + (x.clamp(0, w as isize - 1) as usize) * ch + c];
            let mut acc = at(-(r as isize)) * 0.0;
            for k in -(r as isize)..=(r as isize) {
                acc += at(k);
            }
            for x in 0..w {
                dst[row + x * ch + c] = acc / div;
                acc += at(x as isize + r as isize + 1) - at(x as isize - r as isize);
            }
        }
    }
}

fn transpose(src: &[f32], w: usize, h: usize, ch: usize) -> Vec<f32> {
    let mut out = vec![0.0; src.len()];
    for y in 0..h {
        for x in 0..w {
            for c in 0..ch {
                out[(x * h + y) * ch + c] = src[(y * w + x) * ch + c];
            }
        }
    }
    out
}

/// Gaussian blur (three box passes per axis) of an RGBA buffer; `sigma` in pixels of this buffer.
pub fn blur(p: &Pixels, sigma: f64) -> Pixels {
    if sigma < 0.3 || p.w == 0 || p.h == 0 {
        return p.clone();
    }
    let ch = 4;
    let mut a: Vec<f32> = p.data.iter().map(|&v| v as f32).collect();
    let mut b = vec![0.0f32; a.len()];
    let (mut w, mut h) = (p.w, p.h);
    for pass in 0..2 {
        for bx in boxes_for_gauss(sigma, 3) {
            box_h(&a, &mut b, w, h, (bx - 1) / 2, ch);
            std::mem::swap(&mut a, &mut b);
        }
        a = transpose(&a, w, h, ch);
        std::mem::swap(&mut w, &mut h);
        b.resize(a.len(), 0.0);
        let _ = pass;
    }
    Pixels {
        w: p.w,
        h: p.h,
        data: a
            .iter()
            .map(|v| (v + 0.5).clamp(0.0, 255.0) as u8)
            .collect(),
    }
}

/// Halve a buffer (2x2 average).
pub fn half(p: &Pixels) -> Pixels {
    let (w, h) = ((p.w / 2).max(1), (p.h / 2).max(1));
    let mut out = Pixels::new(w, h);
    for y in 0..h {
        for x in 0..w {
            let mut acc = [0u32; 4];
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                let q = p.px((2 * x + dx).min(p.w - 1), (2 * y + dy).min(p.h - 1));
                for c in 0..4 {
                    acc[c] += q[c] as u32;
                }
            }
            let i = (y * w + x) * 4;
            for c in 0..4 {
                out.data[i + c] = ((acc[c] + 2) / 4) as u8;
            }
        }
    }
    out
}

/// Cover-fit `src` into a `w` x `h` buffer (nearest-neighbour on a pre-halved source is enough: it is blurred after).
pub fn cover(src: &Pixels, w: usize, h: usize) -> Pixels {
    let mut out = Pixels::new(w, h);
    if src.w == 0 || src.h == 0 {
        return out;
    }
    let s = (w as f64 / src.w as f64).max(h as f64 / src.h as f64);
    let (ox, oy) = (
        (src.w as f64 * s - w as f64) / 2.0,
        (src.h as f64 * s - h as f64) / 2.0,
    );
    for y in 0..h {
        for x in 0..w {
            let sx = (((x as f64 + ox + 0.5) / s) as usize).min(src.w - 1);
            let sy = (((y as f64 + oy + 0.5) / s) as usize).min(src.h - 1);
            let q = src.px(sx, sy);
            let i = (y * w + x) * 4;
            out.data[i..i + 4].copy_from_slice(&q);
        }
    }
    out
}

/// CSS `saturate()`.
pub fn saturate(p: &mut Pixels, s: f64) {
    if (s - 1.0).abs() < 1e-6 {
        return;
    }
    let m = [
        0.213 + 0.787 * s,
        0.715 - 0.715 * s,
        0.072 - 0.072 * s,
        0.213 - 0.213 * s,
        0.715 + 0.285 * s,
        0.072 - 0.072 * s,
        0.213 - 0.213 * s,
        0.715 - 0.715 * s,
        0.072 + 0.928 * s,
    ];
    for px in p.data.chunks_exact_mut(4) {
        let (r, g, b) = (px[0] as f64, px[1] as f64, px[2] as f64);
        px[0] = (m[0] * r + m[1] * g + m[2] * b + 0.5).clamp(0.0, 255.0) as u8;
        px[1] = (m[3] * r + m[4] * g + m[5] * b + 0.5).clamp(0.0, 255.0) as u8;
        px[2] = (m[6] * r + m[7] * g + m[8] * b + 0.5).clamp(0.0, 255.0) as u8;
    }
}

fn over_px(dst: &mut [u8], rgb: [f64; 3], alpha: f64) {
    for c in 0..3 {
        dst[c] = (dst[c] as f64 * (1.0 - alpha) + rgb[c] * alpha + 0.5).clamp(0.0, 255.0) as u8;
    }
}

/// backdrop.css `body::before` for a look without a picture: three radial glows over the background (light glass:
/// over the gradient's own pale tones). `strength` is `--backdrop-strength` (0 for AMOLED and high contrast).
pub fn gradient(w: usize, h: usize, ui: &Value) -> Pixels {
    let theme = ui["theme"].as_str().unwrap_or("dark");
    let pal = cc::palette(ui);
    let tones = cc::backdrop_tones(ui);
    let strength = if theme == "amoled" || theme == "high-contrast" {
        0.0
    } else {
        1.0
    };
    let bg = cc::hex_to_rgb(pal.get("bg"));
    let glass_light = cc::is_light(theme) && cc::surface_of(ui) != "solid";
    let t = tones.each_ref().map(|s| cc::hex_to_rgb(s));
    let mut out = Pixels::new(w, h);
    // (centre x, centre y, radius x, radius y, fade end, tone)
    let glows = [
        (0.32, 0.20, 0.55, 0.65, 0.70, t[0]),
        (0.90, 0.58, 0.50, 0.62, 0.72, t[1]),
        (0.14, 1.00, 0.62, 0.55, 0.70, t[2]),
    ];
    // linear-gradient(155deg, a 40% bg, b 55% bg at 55%, c 70% bg)
    let mixbg = |tone: [f64; 3], k: f64| [0, 1, 2].map(|i| tone[i] * k + bg[i] * (1.0 - k));
    let stops = [
        (0.0, mixbg(t[0], 0.4)),
        (0.55, mixbg(t[1], 0.55)),
        (1.0, mixbg(t[2], 0.7)),
    ];
    let ang = 155.0f64.to_radians();
    let (dx, dy) = (ang.sin(), -ang.cos());
    let len = (w as f64 * dx.abs() + h as f64 * dy.abs()).max(1.0);
    for y in 0..h {
        for x in 0..w {
            let (fx, fy) = ((x as f64 + 0.5) / w as f64, (y as f64 + 0.5) / h as f64);
            let mut px = bg;
            if glass_light {
                let pos = ((x as f64 + 0.5 - w as f64 / 2.0) * dx
                    + (y as f64 + 0.5 - h as f64 / 2.0) * dy)
                    / len
                    + 0.5;
                let pos = pos.clamp(0.0, 1.0);
                let i = if pos < stops[1].0 { 0 } else { 1 };
                let f = (pos - stops[i].0) / (stops[i + 1].0 - stops[i].0);
                px = [0, 1, 2].map(|c| stops[i].1[c] * (1.0 - f) + stops[i + 1].1[c] * f);
            }
            // The first glow is on top, so paint last to first.
            for (cx, cy, rx, ry, end, tone) in glows.iter().rev() {
                let d = (((fx - cx) / rx).powi(2) + ((fy - cy) / ry).powi(2)).sqrt();
                let a = (1.0 - d / end).clamp(0.0, 1.0) * strength;
                if a > 0.0 {
                    px = [0, 1, 2].map(|c| px[c] * (1.0 - a) + tone[c] * a);
                }
            }
            let i = (y * w + x) * 4;
            out.data[i..i + 3].copy_from_slice(&px.map(|v| (v + 0.5).clamp(0.0, 255.0) as u8));
        }
    }
    out
}

/// What the glass panels need: the backdrop as it shows (picture or gradient, blurred by `bg_blur`, under the scrim)
/// and a blurred, saturated copy of it. Both are `scale` times smaller than the window.
#[derive(Clone, Debug)]
pub struct Textures {
    pub backdrop: Pixels,
    pub glass: Option<Pixels>,
    pub scale: usize,
}

impl Textures {
    pub fn bytes(&self) -> usize {
        self.backdrop.bytes() + self.glass.as_ref().map_or(0, Pixels::bytes)
    }
}

/// The glass uses the blurred copy only when the look is translucent and nothing asks for solid (reduced transparency,
/// the OS setting, Lite): `html[data-glass="on"]`.
pub fn glass_on(ui: &Value) -> bool {
    cc::surface_of(ui) != "solid"
        && !ui["reduced_transparency"].as_bool().unwrap_or(false)
        && !ui["lite"].as_bool().unwrap_or(false)
}

/// Render both textures for a window of `win_w` x `win_h` logical pixels. `picture` is the decoded wallpaper (any
/// size) when the player chose one. `os_reduced_transparency` is the system setting.
pub fn render(
    ui: &Value,
    win_w: usize,
    win_h: usize,
    picture: Option<&Pixels>,
    os_reduced_transparency: bool,
) -> Textures {
    let scale = 2;
    let (w, h) = ((win_w / scale).max(1), (win_h / scale).max(1));
    let pal = cc::palette(ui);
    let bg = cc::hex_to_rgb(pal.get("bg"));
    let mut backdrop = match picture {
        Some(p) => {
            let mut p = p.clone();
            while p.w > w * 3 && p.h > h * 3 {
                p = half(&p); // decode at display size: never keep a 4K picture in the pipeline
            }
            let mut c = cover(&p, w, h);
            let bg_blur = ui["bg_blur"].as_f64().unwrap_or(0.0) / scale as f64;
            c = blur(&c, bg_blur);
            c
        }
        None => gradient(w, h, ui),
    };
    let look = cc::glass_look(ui, None);
    let dim = ui["bg_dim"].as_f64().unwrap_or(0.0) / 100.0;
    let scrim = if picture.is_some() {
        dim.max(look.scrim)
    } else {
        look.scrim
    };
    for px in backdrop.data.chunks_exact_mut(4) {
        over_px(px, bg, scrim);
    }
    let glass = (glass_on(ui) && !os_reduced_transparency).then(|| {
        let mut g = blur(&backdrop, look.blur / scale as f64);
        saturate(&mut g, ui["glass_sat"].as_f64().unwrap_or(180.0) / 100.0);
        g
    });
    Textures {
        backdrop,
        glass,
        scale,
    }
}

// ---- glass_sheen.js ------------------------------------------------------------------------------------------------

/// Cursor-aware sheen: one soft light over the surface under the pointer. Off for solid looks, Lite, reduced motion and
/// reduced transparency; a resting window does no work (`moved` only returns a position when the light must move).
#[derive(Clone, Debug, Default)]
pub struct Sheen {
    host: Option<u64>,
    pos: (f64, f64),
}

impl Sheen {
    /// `allowed()` of glass_sheen.js, from the document attributes the theme holds.
    pub fn allowed(
        glass: bool,
        transparency_reduced: bool,
        lite: bool,
        motion_reduced: bool,
        fx_off: bool,
    ) -> bool {
        glass && !transparency_reduced && !lite && !motion_reduced && !fx_off
    }

    /// The pointer moved over `surface` (the outermost glass surface id under it, nested cards are solid), at the
    /// position in window coordinates, relative to that surface's origin. Returns the light's position when it draws.
    pub fn moved(
        &mut self,
        allowed: bool,
        surface: Option<u64>,
        x: f64,
        y: f64,
        origin: (f64, f64),
    ) -> Option<(f64, f64)> {
        if !allowed {
            self.host = None;
            return None;
        }
        self.host = surface;
        self.host?;
        self.pos = (x - origin.0, y - origin.1);
        Some(self.pos)
    }

    pub fn leave(&mut self) {
        self.host = None;
    }
    pub fn host(&self) -> Option<u64> {
        self.host
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn flat(w: usize, h: usize, c: [u8; 3]) -> Pixels {
        let mut p = Pixels::new(w, h);
        for q in p.data.chunks_exact_mut(4) {
            q[..3].copy_from_slice(&c);
        }
        p
    }

    #[test]
    fn blur_keeps_flat_colour_and_spreads_an_edge() {
        let p = flat(40, 40, [90, 120, 200]);
        assert_eq!(blur(&p, 5.0), p);
        let mut e = flat(40, 40, [0, 0, 0]);
        for y in 0..40 {
            for x in 20..40 {
                let i = (y * 40 + x) * 4;
                e.data[i..i + 3].copy_from_slice(&[255, 255, 255]);
            }
        }
        let b = blur(&e, 4.0);
        let mid = b.px(20, 20)[0];
        assert!((100..160).contains(&mid), "edge centre is grey: {mid}");
        assert!(
            b.px(2, 20)[0] < 10 && b.px(37, 20)[0] > 245,
            "far ends stay put"
        );
        // monotone across the edge
        let row: Vec<u8> = (0..40).map(|x| b.px(x, 20)[0]).collect();
        assert!(row.windows(2).all(|w| w[0] <= w[1]));
        assert_eq!(
            b.px(20, 3),
            b.px(20, 36),
            "vertical blur of a vertical edge changes nothing"
        );
    }

    #[test]
    fn saturate_matches_the_css_matrix() {
        let mut p = flat(1, 1, [200, 100, 50]);
        saturate(&mut p, 1.0);
        assert_eq!(p.px(0, 0)[..3], [200, 100, 50]);
        saturate(&mut p, 0.0);
        let g = p.px(0, 0);
        assert!(g[0] == g[1] && g[1] == g[2], "saturate(0) is grey: {g:?}");
        let mut q = flat(1, 1, [200, 100, 50]);
        saturate(&mut q, 1.8);
        assert!(q.px(0, 0)[0] > 200 && q.px(0, 0)[2] < 50);
    }

    #[test]
    fn cover_and_half_sizes() {
        let src = flat(400, 100, [1, 2, 3]);
        let c = cover(&src, 50, 50);
        assert_eq!((c.w, c.h), (50, 50));
        assert_eq!(c.px(25, 25)[..3], [1, 2, 3]);
        let h = half(&flat(101, 51, [9, 9, 9]));
        assert_eq!((h.w, h.h), (50, 25));
    }

    #[test]
    fn gradient_shows_the_tones_and_amoled_stays_black() {
        let ui = json!({"theme": "glass-dark", "accent": "#f7a830"});
        let g = gradient(200, 120, &ui);
        // near the first glow's centre the accent-hued tone shows through
        let near = g.px(64, 24);
        let bg = cc::hex_to_rgb(cc::palette(&ui).get("bg"));
        assert!(
            near[0] as f64 > bg[0] + 20.0,
            "warm glow at top left: {near:?}"
        );
        let amoled = gradient(50, 30, &json!({"theme": "amoled", "accent": "#f7a830"}));
        assert!(amoled.data.chunks_exact(4).all(|q| q[..3] == [0, 0, 0]));
        let light = gradient(
            50,
            30,
            &json!({"theme": "glass-light", "accent": "#f7a830"}),
        );
        assert!(
            light.px(25, 15)[0] > 150,
            "light glass has pale tones, not a flat wall"
        );
    }

    #[test]
    fn glass_on_follows_the_switches() {
        assert!(glass_on(&json!({"theme": "glass-dark"})));
        assert!(!glass_on(&json!({"theme": "dark"})));
        assert!(glass_on(
            &json!({"theme": "dark", "surface_style": "glass"})
        ));
        assert!(!glass_on(&json!({"theme": "glass-dark", "lite": true})));
        assert!(!glass_on(
            &json!({"theme": "glass-dark", "reduced_transparency": true})
        ));
        assert!(!glass_on(
            &json!({"theme": "high-contrast", "surface_style": "glass"})
        ));
    }

    #[test]
    fn render_makes_both_textures_only_for_glass() {
        let on = render(
            &json!({"theme": "glass-dark", "accent": "#3ec9c1"}),
            1100,
            760,
            None,
            false,
        );
        assert!(on.glass.is_some());
        assert_eq!((on.backdrop.w, on.backdrop.h), (550, 380));
        let off = render(&json!({"theme": "dark"}), 1100, 760, None, false);
        assert!(off.glass.is_none());
        assert!(on.bytes() > off.bytes());
        let os = render(&json!({"theme": "glass-dark"}), 1100, 760, None, true);
        assert!(
            os.glass.is_none(),
            "the OS reduced-transparency setting turns glass off"
        );
        // a picture is decoded down to display size and dimmed under the scrim
        let pic = flat(3000, 2000, [255, 255, 255]);
        let t = render(
            &json!({"theme": "glass-dark", "bg_dim": 60}),
            800,
            600,
            Some(&pic),
            false,
        );
        assert!(t.backdrop.px(10, 10)[0] < 255 && t.backdrop.px(10, 10)[0] > 40);
    }

    #[test]
    fn sheen_is_off_unless_allowed_and_follows_the_outer_surface() {
        assert!(Sheen::allowed(true, false, false, false, false));
        assert!(!Sheen::allowed(true, true, false, false, false));
        assert!(!Sheen::allowed(true, false, false, true, false));
        let mut s = Sheen::default();
        assert_eq!(
            s.moved(true, Some(7), 110.0, 60.0, (100.0, 50.0)),
            Some((10.0, 10.0))
        );
        assert_eq!(s.host(), Some(7));
        assert_eq!(s.moved(true, None, 1.0, 1.0, (0.0, 0.0)), None);
        assert_eq!(s.host(), None);
        s.moved(true, Some(1), 0.0, 0.0, (0.0, 0.0));
        assert_eq!(s.moved(false, Some(1), 0.0, 0.0, (0.0, 0.0)), None);
        assert_eq!(s.host(), None);
        s.leave();
    }
}
