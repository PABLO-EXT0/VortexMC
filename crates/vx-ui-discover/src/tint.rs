//! The colour of a project's block on the Discover wall: its icon's own main colour, darkened so white text reads.
use slint::Color;
use vx_ui_skin::cover::Picture;

/// The lightest the block may be. White text reads on this, and a bright icon is pulled down to it.
const MAX_LIGHTNESS: f32 = 0.36;
/// The darkest the block may be, so a near-black icon still reads as a colour.
const MIN_LIGHTNESS: f32 = 0.22;

/// The block colour for a decoded icon: the average of its opaque pixels, darkened to a lightness where white
/// text reads. None when the icon did not decode or has no opaque pixels.
pub fn block_tint(picture: &Picture) -> Option<Color> {
    let pixels = picture.pixels.as_ref().ok()?;
    let (mut r, mut g, mut b, mut n) = (0u64, 0u64, 0u64, 0u64);
    for p in pixels.as_slice().iter().filter(|p| p.a >= 128) {
        r += u64::from(p.r);
        g += u64::from(p.g);
        b += u64::from(p.b);
        n += 1;
    }
    if n == 0 {
        return None;
    }
    let rgb = [(r / n) as u8, (g / n) as u8, (b / n) as u8];
    Some(darkened(rgb))
}

/// Keeps the hue and saturation of `rgb` and moves its lightness into the readable band.
fn darkened(rgb: [u8; 3]) -> Color {
    let (h, s, l) = to_hsl(rgb);
    let l = l.clamp(MIN_LIGHTNESS, MAX_LIGHTNESS);
    let [r, g, b] = from_hsl(h, s, l);
    Color::from_rgb_u8(r, g, b)
}

fn to_hsl([r, g, b]: [u8; 3]) -> (f32, f32, f32) {
    let (r, g, b) = (
        f32::from(r) / 255.0,
        f32::from(g) / 255.0,
        f32::from(b) / 255.0,
    );
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = (max + min) / 2.0;
    let d = max - min;
    if d < f32::EPSILON {
        return (0.0, 0.0, l);
    }
    let s = d / (1.0 - (2.0 * l - 1.0).abs());
    let h = if max == r {
        ((g - b) / d).rem_euclid(6.0)
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    (h * 60.0, s, l)
}

fn from_hsl(h: f32, s: f32, l: f32) -> [u8; 3] {
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let x = c * (1.0 - ((h / 60.0).rem_euclid(2.0) - 1.0).abs());
    let m = l - c / 2.0;
    let (r, g, b) = match (h / 60.0) as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let to = |v: f32| ((v + m) * 255.0).round().clamp(0.0, 255.0) as u8;
    [to(r), to(g), to(b)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bright_green_is_pulled_down_to_a_readable_green() {
        let [r, g, b] = from_hsl(120.0, 0.5, MAX_LIGHTNESS);
        let c = darkened([120, 230, 120]);
        assert!(c.green() > c.red() && c.green() > c.blue(), "still green");
        let (_, _, l) = to_hsl([c.red(), c.green(), c.blue()]);
        assert!(l <= MAX_LIGHTNESS + 0.01, "lightness {l}");
        assert!(g > r && g > b);
    }

    #[test]
    fn hsl_round_trips_a_mid_colour() {
        let rgb = [108u8, 59, 155];
        let (h, s, l) = to_hsl(rgb);
        let back = from_hsl(h, s, l);
        for (a, b) in rgb.iter().zip(back.iter()) {
            assert!(
                (i32::from(*a) - i32::from(*b)).abs() <= 1,
                "{rgb:?} vs {back:?}"
            );
        }
    }

    #[test]
    fn grey_stays_grey() {
        let c = darkened([128, 128, 128]);
        assert_eq!(c.red(), c.green());
        assert_eq!(c.green(), c.blue());
    }
}
