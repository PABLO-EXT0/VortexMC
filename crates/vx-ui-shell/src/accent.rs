//! Readable form of a wallpaper-matched accent, used for the app accent and the settings swatch.
//! The header logo keeps the raw accent, so this is applied only where the colour becomes the app accent.

/// Lightest the matched accent may be, so text drawn in it stays readable on glass.
const ACCENT_MIN_LIGHTNESS: f32 = 0.65;
/// Most saturated the matched accent may be, so it stays a soft pastel-ish tone.
const ACCENT_MAX_SATURATION: f32 = 0.9;
/// Least saturated a coloured accent may be: a dusky wallpaper's dominant tone (brown, mauve) is lifted
/// to a clear colour of the same hue, so buttons never come out beige or grey.
const ACCENT_MIN_SATURATION: f32 = 0.6;
/// Darkest-looking pastel cap: above this the accent turns washed out against white text.
const ACCENT_MAX_LIGHTNESS: f32 = 0.78;
/// Below this saturation the pick is grey and keeps its own (low) saturation.
const GREY_SATURATION: f32 = 0.08;

/// Keeps the hue of `rgb` and clamps its lightness and saturation into a clear, readable band.
pub(crate) fn readable_accent(rgb: (u8, u8, u8)) -> (u8, u8, u8) {
    let (h, s, l) = rgb_to_hsl(rgb.0, rgb.1, rgb.2);
    let min_s = if s < GREY_SATURATION {
        s
    } else {
        ACCENT_MIN_SATURATION
    };
    let s2 = s.clamp(min_s, ACCENT_MAX_SATURATION);
    let l2 = l.clamp(ACCENT_MIN_LIGHTNESS, ACCENT_MAX_LIGHTNESS);
    if (s2 - s).abs() < f32::EPSILON && (l2 - l).abs() < f32::EPSILON {
        return rgb;
    }
    hsl_to_rgb(h, s2, l2)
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
    fn readable_accent_leaves_an_in_band_colour_alone() {
        let clear = hsl_to_rgb(210.0, 0.7, 0.7);
        assert_eq!(readable_accent(clear), clear);
    }

    #[test]
    fn readable_accent_turns_a_dusky_beige_into_a_clear_colour() {
        // The dominant tone of a dusk lake wallpaper: a muddy beige that made every button look grey-brown.
        let (h0, _, _) = rgb_to_hsl(0xC8, 0x9B, 0x84);
        let out = readable_accent((0xC8, 0x9B, 0x84));
        let (h, s, l) = rgb_to_hsl(out.0, out.1, out.2);
        assert!(s >= ACCENT_MIN_SATURATION - 0.01, "saturation {s}");
        assert!(l <= ACCENT_MAX_LIGHTNESS + 0.01, "lightness {l}");
        assert!(hue_gap(h, h0) < 2.0, "hue {h} vs {h0}");
    }

    #[test]
    fn readable_accent_keeps_grey_grey() {
        let (_, s, _) = {
            let g = readable_accent((0x80, 0x80, 0x84));
            rgb_to_hsl(g.0, g.1, g.2)
        };
        assert!(s < GREY_SATURATION, "saturation {s}");
    }
}
