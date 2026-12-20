//! Readable form of a wallpaper-matched accent, used for the app accent and the settings swatch.
//! The header logo keeps the raw accent, so this is applied only where the colour becomes the app accent.

/// Lightest the matched accent may be, so text drawn in it stays readable on glass.
const ACCENT_MIN_LIGHTNESS: f32 = 0.65;
/// Most saturated the matched accent may be, so it stays a soft pastel-ish tone.
const ACCENT_MAX_SATURATION: f32 = 0.9;

/// Keeps the hue of `rgb` but raises its lightness to the minimum and caps its saturation.
pub(crate) fn readable_accent(rgb: (u8, u8, u8)) -> (u8, u8, u8) {
    let (h, s, l) = rgb_to_hsl(rgb.0, rgb.1, rgb.2);
    if l >= ACCENT_MIN_LIGHTNESS && s <= ACCENT_MAX_SATURATION {
        return rgb;
    }
    hsl_to_rgb(h, s.min(ACCENT_MAX_SATURATION), l.max(ACCENT_MIN_LIGHTNESS))
}

/// RGB to HSL: hue in degrees [0, 360), saturation and lightness in [0, 1].
fn rgb_to_hsl(r: u8, g: u8, b: u8) -> (f32, f32, f32) {
    let (r, g, b) = (r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = (max + min) / 2.0;
    let d = max - min;
    if d <= 0.0 {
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

/// HSL to RGB, the inverse of `rgb_to_hsl`.
fn hsl_to_rgb(h: f32, s: f32, l: f32) -> (u8, u8, u8) {
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let sector = h.rem_euclid(360.0) / 60.0;
    let x = c * (1.0 - (sector % 2.0 - 1.0).abs());
    let (r1, g1, b1) = match sector as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = l - c / 2.0;
    let to_u8 = |v: f32| ((v + m) * 255.0).round().clamp(0.0, 255.0) as u8;
    (to_u8(r1), to_u8(g1), to_u8(b1))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Smallest angle between two hues in degrees.
    fn hue_gap(a: f32, b: f32) -> f32 {
        let d = (a - b).rem_euclid(360.0);
        d.min(360.0 - d)
    }

    #[test]
    fn readable_accent_lifts_a_dark_wallpaper_colour_and_keeps_its_hue() {
        let dark = (0xB3, 0x4D, 0x01);
        let (h0, _, _) = rgb_to_hsl(dark.0, dark.1, dark.2);
        let lifted = readable_accent(dark);
        let (h, s, l) = rgb_to_hsl(lifted.0, lifted.1, lifted.2);
        assert!(l >= ACCENT_MIN_LIGHTNESS - 0.01, "lightness {l}");
        assert!(s <= ACCENT_MAX_SATURATION + 0.01, "saturation {s}");
        assert!(hue_gap(h, h0) < 2.0, "hue {h} vs {h0}");
        assert!(lifted.0 > lifted.2, "still an orange tone: {lifted:?}");
    }

    #[test]
    fn readable_accent_keeps_blues_greens_and_purples_readable() {
        for (name, dark) in [
            ("blue", (0x1E, 0x3A, 0x8A)),
            ("green", (0x14, 0x53, 0x2D)),
            ("purple", (0x4C, 0x1D, 0x95)),
        ] {
            let (h0, _, _) = rgb_to_hsl(dark.0, dark.1, dark.2);
            let lifted = readable_accent(dark);
            let (h, s, l) = rgb_to_hsl(lifted.0, lifted.1, lifted.2);
            assert!(l >= ACCENT_MIN_LIGHTNESS - 0.01, "{name} lightness {l}");
            assert!(s <= ACCENT_MAX_SATURATION + 0.01, "{name} saturation {s}");
            assert!(hue_gap(h, h0) < 2.0, "{name} hue {h} vs {h0}");
        }
    }

    #[test]
    fn readable_accent_leaves_an_already_readable_pastel_alone() {
        assert_eq!(readable_accent((0xC8, 0xB4, 0xE6)), (0xC8, 0xB4, 0xE6));
    }
}
