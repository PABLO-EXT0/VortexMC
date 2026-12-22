//! The launcher's colours for a wallpaper: dark panels in its main hue, and one accent that stands out against them.

/// `0xRRGGBB` colours.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Palette {
    /// Darkest tone: wells and shadows.
    pub deep: u32,
    /// Panels.
    pub base: u32,
    /// Raised things on a panel, and menus.
    pub lift: u32,
    pub lift2: u32,
    /// Flat fields and the haze over the sky.
    pub field: u32,
    pub field2: u32,
    pub line: u32,
    pub ink: u32,
    pub muted: u32,
    pub accent: u32,
    /// The accent, darker: progress on a button.
    pub accent_deep: u32,
    /// Text on the accent.
    pub accent_ink: u32,
}

/// The hand-picked colours of the bundled wallpapers, by file name.
const BUNDLED: [(&str, Palette); 4] = [
    (
        "tropical-cove",
        Palette {
            deep: 0x071c1e,
            base: 0x0b2629,
            lift: 0x123437,
            lift2: 0x1a4548,
            field: 0x0d565a,
            field2: 0x0a4448,
            line: 0x24565a,
            ink: 0xf3fbf8,
            muted: 0x9dc0be,
            accent: 0xff8360,
            accent_deep: 0xc4492a,
            accent_ink: 0x2f0c02,
        },
    ),
    (
        "windmill-dusk",
        Palette {
            deep: 0x17101c,
            base: 0x211827,
            lift: 0x2e2235,
            lift2: 0x3d2e45,
            field: 0x553553,
            field2: 0x432941,
            line: 0x4d3b55,
            ink: 0xfdf6ee,
            muted: 0xc0adbd,
            accent: 0xffcc4d,
            accent_deep: 0xb9801a,
            accent_ink: 0x2c1b00,
        },
    ),
    (
        "aurora",
        Palette {
            deep: 0x08121d,
            base: 0x0e1b29,
            lift: 0x162838,
            lift2: 0x1f3649,
            field: 0x17465a,
            field2: 0x113646,
            line: 0x2a4558,
            ink: 0xf0f8fb,
            muted: 0x9bb4c4,
            accent: 0x6ce8b4,
            accent_deep: 0x289a6c,
            accent_ink: 0x032417,
        },
    ),
    (
        "lakeside",
        Palette {
            deep: 0x0e121b,
            base: 0x161c28,
            lift: 0x212938,
            lift2: 0x2d374a,
            field: 0x364765,
            field2: 0x2a384f,
            line: 0x3a465c,
            ink: 0xf5f6fa,
            muted: 0xa5afc0,
            accent: 0xffab5c,
            accent_deep: 0xbd6420,
            accent_ink: 0x2c1300,
        },
    ),
];

/// The colours of a bundled wallpaper, when `key` (its path or id) names one.
pub fn bundled(key: &str) -> Option<Palette> {
    BUNDLED
        .iter()
        .find(|(name, _)| key.contains(name))
        .map(|(_, p)| *p)
}

const BINS: usize = 24;

/// Colours for any other picture: panels in its commonest hue, accent in the strongest hue that is far from it.
pub fn from_pixels(pixels: impl Iterator<Item = [u8; 3]>) -> Palette {
    let mut weight = [0f32; BINS];
    let (mut colorful, mut count) = (0f32, 0f32);
    for px in pixels {
        let (h, s, l) = hsl(px);
        let vivid = s * (1.0 - (2.0 * l - 1.0).abs());
        weight[(h / 360.0 * BINS as f32) as usize % BINS] += vivid;
        colorful += vivid;
        count += 1.0;
    }
    if count == 0.0 {
        return BUNDLED[1].1;
    }
    let near =
        |i: usize| weight[i] + 0.5 * (weight[(i + 1) % BINS] + weight[(i + BINS - 1) % BINS]);
    let best = |allowed: &dyn Fn(usize) -> bool| {
        (0..BINS)
            .filter(|i| allowed(*i))
            .max_by(|a, b| near(*a).total_cmp(&near(*b)))
            .unwrap_or(0)
    };
    let main = best(&|_| true);
    let away = |i: usize| {
        let d = i.abs_diff(main);
        d.min(BINS - d)
    };
    let other = best(&|i| away(i) >= 5);
    let hue = |i: usize| (i as f32 + 0.5) * 360.0 / BINS as f32;
    // A second hue that hardly shows is noise; the opposite of the main one reads better.
    let accent_hue = if near(other) > colorful * 0.05 {
        hue(other)
    } else {
        (hue(main) + 165.0) % 360.0
    };
    let soft = (colorful / count * 3.2).clamp(0.12, 0.62);
    derive(hue(main), soft, accent_hue)
}

/// Builds the set from a panel hue, how colourful panels are (0 to 1) and an accent hue.
fn derive(hue: f32, soft: f32, accent: f32) -> Palette {
    Palette {
        deep: rgb(hue, soft, 0.07),
        base: rgb(hue, soft * 0.95, 0.105),
        lift: rgb(hue, soft * 0.85, 0.15),
        lift2: rgb(hue, soft * 0.8, 0.2),
        field: rgb(hue, soft, 0.24),
        field2: rgb(hue, soft, 0.18),
        line: rgb(hue, soft * 0.7, 0.26),
        ink: rgb(hue, 0.4, 0.97),
        muted: rgb(hue, 0.2, 0.7),
        ..with_accent(BUNDLED[0].1, rgb(accent, 0.95, 0.68))
    }
}

/// The same panels with an accent the user chose.
pub fn with_accent(mut palette: Palette, accent: u32) -> Palette {
    let (h, s, l) = hsl(accent.to_be_bytes()[1..].try_into().unwrap_or([255; 3]));
    palette.accent = accent;
    palette.accent_deep = rgb(h, s * 0.8, l * 0.62);
    // Dark text on a light accent, light text on a dark one.
    let bright = luminance(accent) > 0.2;
    palette.accent_ink = if bright {
        rgb(h, s.min(0.9), 0.08)
    } else {
        0xffffff
    };
    palette
}

fn luminance(color: u32) -> f32 {
    let [_, r, g, b] = color
        .to_be_bytes()
        .map(|v| (f32::from(v) / 255.0).powf(2.2));
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

/// Hue in degrees, saturation and lightness in 0..1.
fn hsl([r, g, b]: [u8; 3]) -> (f32, f32, f32) {
    let [r, g, b] = [r, g, b].map(|v| f32::from(v) / 255.0);
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let (l, d) = ((max + min) / 2.0, max - min);
    if d <= 0.0 {
        return (0.0, 0.0, l);
    }
    let h = if max == r {
        ((g - b) / d).rem_euclid(6.0)
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    (h * 60.0, d / (1.0 - (2.0 * l - 1.0).abs()), l)
}

fn rgb(h: f32, s: f32, l: f32) -> u32 {
    let a = s * l.min(1.0 - l);
    let channel = |n: f32| {
        let k = (n + h / 30.0) % 12.0;
        ((l - a * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0)) * 255.0)
            .round()
            .clamp(0.0, 255.0) as u32
    };
    channel(0.0) << 16 | channel(8.0) << 8 | channel(4.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_green_picture_with_some_orange_gives_green_panels_and_a_warm_accent() {
        let green = std::iter::repeat_n([40u8, 130, 60], 900);
        let orange = std::iter::repeat_n([240u8, 140, 40], 100);
        let p = from_pixels(green.chain(orange));
        let [_, r, g, b] = p.base.to_be_bytes();
        assert!(g > r && g > b, "{:06x}", p.base);
        let [_, r, _, b] = p.accent.to_be_bytes();
        assert!(r > b, "{:06x}", p.accent);
    }

    #[test]
    fn text_on_the_accent_always_contrasts() {
        for accent in [0xff8360, 0x202060, 0xffffff, 0x6ce8b4, 0x7a1010] {
            let p = with_accent(BUNDLED[0].1, accent);
            let (a, b) = (luminance(p.accent) + 0.05, luminance(p.accent_ink) + 0.05);
            assert!(
                a.max(b) / a.min(b) > 4.0,
                "{accent:06x} on {:06x}",
                p.accent_ink
            );
        }
    }

    #[test]
    fn grey_pictures_stay_calm() {
        let p = from_pixels(std::iter::repeat_n([128u8, 128, 130], 500));
        let (_, s, _) = hsl(p.base.to_be_bytes()[1..].try_into().unwrap());
        assert!(s < 0.2, "{s}");
    }
}
