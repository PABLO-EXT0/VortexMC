//! Colour maths for the token resolver: sRGB with alpha, hex/rgb() parsing, and CSS `color-mix()` in srgb and
//! oklch (premultiplied alpha, shorter hue arc), as the engine computes it for the webview UI.

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rgba {
    pub r: f64,
    pub g: f64,
    pub b: f64,
    pub a: f64,
}

impl Rgba {
    pub const TRANSPARENT: Rgba = Rgba {
        r: 0.0,
        g: 0.0,
        b: 0.0,
        a: 0.0,
    };
    pub const WHITE: Rgba = Rgba {
        r: 1.0,
        g: 1.0,
        b: 1.0,
        a: 1.0,
    };
    pub const BLACK: Rgba = Rgba {
        r: 0.0,
        g: 0.0,
        b: 0.0,
        a: 1.0,
    };

    pub fn rgb8(r: u8, g: u8, b: u8, a: f64) -> Self {
        Rgba {
            r: r as f64 / 255.0,
            g: g as f64 / 255.0,
            b: b as f64 / 255.0,
            a,
        }
    }

    /// `#rgb`, `#rgba`, `#rrggbb`, `#rrggbbaa`, and the names the stylesheets use.
    pub fn parse_simple(s: &str) -> Option<Rgba> {
        let s = s.trim();
        match s.to_ascii_lowercase().as_str() {
            "white" => return Some(Self::WHITE),
            "black" => return Some(Self::BLACK),
            "transparent" => return Some(Self::TRANSPARENT),
            _ => {}
        }
        let h = s.strip_prefix('#')?;
        if !h.chars().all(|c| c.is_ascii_hexdigit()) {
            return None;
        }
        let byte = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).ok();
        let nib = |i: usize| u8::from_str_radix(&h[i..i + 1], 16).ok().map(|v| v * 17);
        match h.len() {
            3 => Some(Self::rgb8(nib(0)?, nib(1)?, nib(2)?, 1.0)),
            4 => Some(Self::rgb8(
                nib(0)?,
                nib(1)?,
                nib(2)?,
                nib(3)? as f64 / 255.0,
            )),
            6 => Some(Self::rgb8(byte(0)?, byte(2)?, byte(4)?, 1.0)),
            8 => Some(Self::rgb8(
                byte(0)?,
                byte(2)?,
                byte(4)?,
                byte(6)? as f64 / 255.0,
            )),
            _ => None,
        }
    }

    pub fn to_u8(self) -> [u8; 4] {
        let q = |v: f64| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
        [q(self.r), q(self.g), q(self.b), q(self.a)]
    }

    pub fn to_hex(self) -> String {
        let [r, g, b, a] = self.to_u8();
        if a == 255 {
            format!("#{r:02x}{g:02x}{b:02x}")
        } else {
            format!("#{r:02x}{g:02x}{b:02x}{a:02x}")
        }
    }

    /// WCAG relative luminance.
    pub fn luminance(self) -> f64 {
        let l = |v: f64| lin(v);
        0.2126 * l(self.r) + 0.7152 * l(self.g) + 0.0722 * l(self.b)
    }
}

fn lin(v: f64) -> f64 {
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

fn gam(v: f64) -> f64 {
    if v <= 0.0031308 {
        v * 12.92
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    }
}

/// sRGB (0..1, gamma) to OKLCH (L, C, hue in degrees; hue is NaN when the colour is achromatic).
pub fn to_oklch(c: Rgba) -> (f64, f64, f64) {
    let (r, g, b) = (lin(c.r), lin(c.g), lin(c.b));
    let l = (0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b).cbrt();
    let m = (0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b).cbrt();
    let s = (0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b).cbrt();
    let big_l = 0.2104542553 * l + 0.7936177850 * m - 0.0040720468 * s;
    let a = 1.9779984951 * l - 2.4285922050 * m + 0.4505937099 * s;
    let bb = 0.0259040371 * l + 0.7827717662 * m - 0.8086757660 * s;
    let chroma = a.hypot(bb);
    let hue = if chroma < 4e-5 {
        f64::NAN
    } else {
        bb.atan2(a).to_degrees().rem_euclid(360.0)
    };
    (big_l, chroma, hue)
}

pub fn from_oklch(big_l: f64, chroma: f64, hue: f64, alpha: f64) -> Rgba {
    let h = if hue.is_nan() { 0.0 } else { hue.to_radians() };
    let (a, b) = (chroma * h.cos(), chroma * h.sin());
    let l = (big_l + 0.3963377774 * a + 0.2158037573 * b).powi(3);
    let m = (big_l - 0.1055613458 * a - 0.0638541728 * b).powi(3);
    let s = (big_l - 0.0894841775 * a - 1.2914855480 * b).powi(3);
    let r = 4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s;
    let g = -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s;
    let bl = -0.0041960863 * l - 0.7034186147 * m + 1.7076147010 * s;
    Rgba {
        r: gam(r).clamp(0.0, 1.0),
        g: gam(g).clamp(0.0, 1.0),
        b: gam(bl).clamp(0.0, 1.0),
        a: alpha,
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Space {
    Srgb,
    Oklch,
}

/// `color-mix(in <space>, c1 p1%, c2 p2%)` with the percentages already normalised to fractions (they may sum to
/// less than 1: the result is then more transparent, as in CSS).
pub fn mix(space: Space, c1: Rgba, p1: f64, c2: Rgba, p2: f64) -> Rgba {
    let total = p1 + p2;
    if total <= 0.0 {
        return Rgba::TRANSPARENT;
    }
    let alpha = c1.a * p1 + c2.a * p2;
    let (w1, w2) = (p1 / total, p2 / total);
    let out_alpha = (alpha / total).clamp(0.0, 1.0) * if total < 1.0 { total } else { 1.0 };
    let (w1a, w2a) = (w1 * c1.a, w2 * c2.a);
    let wsum = w1a + w2a;
    if wsum <= 0.0 {
        return Rgba {
            a: out_alpha,
            ..Rgba::TRANSPARENT
        };
    }
    match space {
        Space::Srgb => Rgba {
            r: (c1.r * w1a + c2.r * w2a) / wsum,
            g: (c1.g * w1a + c2.g * w2a) / wsum,
            b: (c1.b * w1a + c2.b * w2a) / wsum,
            a: out_alpha,
        },
        Space::Oklch => {
            let ((l1, k1, h1), (l2, k2, h2)) = (to_oklch(c1), to_oklch(c2));
            // an achromatic colour has no hue of its own: it takes the other's, so white/black keep the accent's hue
            let (h1, h2) = match (h1.is_nan(), h2.is_nan()) {
                (true, true) => (0.0, 0.0),
                (true, false) => (h2, h2),
                (false, true) => (h1, h1),
                _ => (h1, h2),
            };
            let mut d = h2 - h1;
            if d > 180.0 {
                d -= 360.0;
            } else if d < -180.0 {
                d += 360.0;
            }
            let hue = (h1 + d * (w2a / wsum)).rem_euclid(360.0);
            from_oklch(
                (l1 * w1a + l2 * w2a) / wsum,
                (k1 * w1a + k2 * w2a) / wsum,
                hue,
                out_alpha,
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_round_trip_and_names() {
        assert_eq!(Rgba::parse_simple("#f7a830").unwrap().to_hex(), "#f7a830");
        assert_eq!(Rgba::parse_simple("#fa3").unwrap().to_hex(), "#ffaa33");
        assert_eq!(
            Rgba::parse_simple("#00000080").unwrap().to_u8(),
            [0, 0, 0, 128]
        );
        assert_eq!(Rgba::parse_simple("White").unwrap(), Rgba::WHITE);
        assert!(
            Rgba::parse_simple("#12").is_none()
                && Rgba::parse_simple("#gggggg").is_none()
                && Rgba::parse_simple("red").is_none()
        );
    }

    #[test]
    fn oklch_round_trip() {
        for hex in ["#f7a830", "#081116", "#fd736f", "#13618d"] {
            let c = Rgba::parse_simple(hex).unwrap();
            let (l, k, h) = to_oklch(c);
            assert_eq!(from_oklch(l, k, h, 1.0).to_hex(), hex);
        }
    }

    #[test]
    fn srgb_mix_with_transparent_keeps_the_colour() {
        let acc = Rgba::parse_simple("#f7a830").unwrap();
        let m = mix(Space::Srgb, acc, 0.16, Rgba::TRANSPARENT, 0.84);
        assert_eq!(m.to_hex(), "#f7a83029");
        assert_eq!(
            mix(Space::Srgb, Rgba::WHITE, 0.5, Rgba::BLACK, 0.5).to_hex(),
            "#808080"
        );
    }
}
