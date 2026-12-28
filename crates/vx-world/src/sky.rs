//! The sky half of the world: night over Settings, then the blurred wallpaper over three screens with the haze each
//! page needs already painted in, and the sharp wallpaper that shows behind Servers. All of it is opaque, so a page
//! change only moves a few pictures. The void under the world (Trash) is here too.
use crate::{mix, shade, Rgb, Rgba, Rng};

/// Screens the strip covers: Settings, Instances, Home. Servers, the fourth, shows `Sky::shore`.
pub const SCREENS: u32 = 3;

/// Part of a screen the sharp picture covers, from the top of the Servers screen down to the grass.
pub const SHORE: f32 = 800.0 / 912.0;

/// Half the height of the band at a screen edge where one copy of the picture dissolves into the next, in screens.
const BLEND: f32 = 0.15;

pub struct Sky {
    /// `SCREENS` tall at half size: it is blurred, so the missing pixels never show.
    pub strip: Rgb,
    /// The Servers screen's sharp picture, `SHORE` screens tall at full size.
    pub shore: Rgb,
}

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// How thick the haze is at `x` (0..1) and `y` (0..4 screens).
fn haze(x: f32, y: f32) -> f32 {
    let home = |y: f32| {
        let side = 0.7 * (1.0 - x / 0.55).max(0.0);
        let floor = 0.75 * ((y - 0.55) / 0.45).clamp(0.0, 1.0);
        1.0 - (1.0 - side) * (1.0 - floor)
    };
    const SEAM: f32 = 0.12;
    let into_home = smooth((y - 2.0) / SEAM);
    let past_home = smooth((y - 3.0 + SEAM) / (2.0 * SEAM));
    let above = 0.5 + (home((y - 2.0).clamp(0.0, 1.0)) - 0.5) * into_home;
    above + (0.22 - above) * past_home
}

fn sample(src: &Rgba, x: f32, y: f32) -> [f32; 3] {
    let (w, h) = (src.width as usize, src.height as usize);
    let (x, y) = ((x * w as f32 - 0.5).max(0.0), (y * h as f32 - 0.5).max(0.0));
    let (x0, y0) = ((x as usize).min(w - 1), (y as usize).min(h - 1));
    let (x1, y1) = ((x0 + 1).min(w - 1), (y0 + 1).min(h - 1));
    let (fx, fy) = ((x - x0 as f32).min(1.0), (y - y0 as f32).min(1.0));
    let at = |x: usize, y: usize, c: usize| f32::from(src.data[(y * w + x) * 4 + c]);
    [0, 1, 2].map(|c| {
        let top = at(x0, y0, c) * (1.0 - fx) + at(x1, y0, c) * fx;
        let low = at(x0, y1, c) * (1.0 - fx) + at(x1, y1, c) * fx;
        top * (1.0 - fy) + low * fy
    })
}

/// The blurred picture at `x` (0..1) and `y` (0..4 screens). It hangs the right way up on every screen: at an edge the
/// bottom of the one above dissolves into the top of the one below, so there is no seam.
fn soft(src: &Rgba, x: f32, y: f32) -> [f32; 3] {
    let edge = y.round();
    if edge < 1.0 || (y - edge).abs() >= BLEND {
        return sample(src, x, y.fract());
    }
    let into = smooth((y - edge + BLEND) / (2.0 * BLEND));
    let dy = y - edge;
    let above_y = if dy <= 0.0 {
        (1.0 + dy).clamp(0.0, 1.0)
    } else {
        (1.0 - dy).clamp(0.0, 1.0)
    };
    let below_y = if dy >= 0.0 {
        dy.clamp(0.0, 1.0)
    } else {
        (-dy).clamp(0.0, 1.0)
    };
    let above = sample(src, x, above_y);
    let below = sample(src, x, below_y);
    [0, 1, 2].map(|c| above[c] + (below[c] - above[c]) * into)
}

fn tint(color: [f32; 3], over: [u8; 3], amount: f32) -> [u8; 3] {
    let mut out = [0; 3];
    for c in 0..3 {
        out[c] = (color[c] + (f32::from(over[c]) - color[c]) * amount)
            .round()
            .clamp(0.0, 255.0) as u8;
    }
    out
}

/// Paints the sky for a `width` x `height` window from its sharp and blurred wallpaper. `field` is the haze colour.
pub fn sky(sharp: &Rgba, blurred: &Rgba, field: u32, (width, height): (u32, u32)) -> Sky {
    let over = crate::shade(field, 1.0);
    let (w, h) = ((width / 2).max(1), (height / 2).max(1));
    let mut strip = Vec::with_capacity((w * h * SCREENS * 3) as usize);
    for row in 0..h * SCREENS {
        let y = (row as f32 + 0.5) / h as f32;
        for col in 0..w {
            let x = (col as f32 + 0.5) / w as f32;
            strip.extend(tint(soft(blurred, x, y), over, haze(x, y)));
        }
    }
    night(&mut strip, (w, h), over);
    let tall = (height as f32 * SHORE).round().max(1.0) as u32;
    let mut shore = Vec::with_capacity((width * tall * 3) as usize);
    for row in 0..tall {
        let y = (row as f32 + 0.5) / height as f32;
        // The sharp picture fades in below the top edge.
        let clear = (y / (300.0 / 912.0)).min(1.0);
        for col in 0..width {
            let x = (col as f32 + 0.5) / width as f32;
            let crisp = sample(sharp, x, 0.05 + y);
            let color = if clear < 1.0 {
                let soft = soft(blurred, x, 3.0 + y);
                [0, 1, 2].map(|c| soft[c] + (crisp[c] - soft[c]) * clear)
            } else {
                crisp
            };
            shore.extend(tint(color, over, haze(x, 3.0 + y)));
        }
    }
    Sky {
        strip: Rgb {
            data: strip,
            width: w,
            height: h * SCREENS,
        },
        shore: Rgb {
            data: shore,
            width,
            height: tall,
        },
    }
}

/// Paints stars and dark sky over the first screen, clearing towards its bottom edge.
fn night(strip: &mut [u8], (w, h): (u32, u32), field: [u8; 3]) {
    let (top, low) = (shade(0x070a18, 1.0), mix(shade(0x0b1026, 1.0), field, 0.35));
    let mut put = |x: u32, y: u32, color: [u8; 3], alpha: f64| {
        if x < w && y < h {
            let i = ((y * w + x) * 3) as usize;
            let old = [strip[i], strip[i + 1], strip[i + 2]];
            strip[i..i + 3].copy_from_slice(&mix(old, color, alpha));
        }
    };
    for y in 0..h {
        let t = f64::from(y) / f64::from(h);
        let color = mix(top, low, ((t - 0.2) / 0.58).clamp(0.0, 1.0));
        let alpha = ((1.0 - t) / 0.22).clamp(0.0, 1.0);
        for x in 0..w {
            put(x, y, color, alpha);
        }
    }
    stars(
        40,
        170,
        &[0xffffff, 0xcfe0ff, 0xffe9c4],
        (w, h),
        |x, y, color, shine| {
            put(
                x,
                y,
                color,
                ((1.0 - f64::from(y) / f64::from(h) * 1.2).max(0.0)) * (0.3 + shine * 0.7),
            );
        },
    );
}

/// Square stars, sized as if the screen were 408 pixels wide. `put` gets every pixel, its colour and brightness.
fn stars(
    seed: u32,
    count: u32,
    colors: &[u32],
    (w, h): (u32, u32),
    mut put: impl FnMut(u32, u32, [u8; 3], f64),
) {
    let mut rng = Rng::new(seed);
    let cell = (w / 408).max(1);
    for _ in 0..count {
        let (x, y) = (
            (rng.roll() * f64::from(w)) as u32,
            (rng.roll() * f64::from(h)) as u32,
        );
        let color = shade(rng.pick(colors), 1.0);
        let (shine, wide) = (rng.roll(), if rng.roll() < 0.12 { 2 } else { 1 });
        for dy in 0..cell {
            for dx in 0..cell * wide {
                put(x + dx, y + dy, color, shine);
            }
        }
    }
}

/// The void below the world, one small screen shown with hard pixels.
pub fn void() -> Rgb {
    const SIZE: (u32, u32) = (480, 270);
    let mut data = Vec::with_capacity((SIZE.0 * SIZE.1 * 3) as usize);
    for y in 0..SIZE.1 {
        for x in 0..SIZE.0 {
            let (x, y) = (
                f64::from(x) / f64::from(SIZE.0),
                f64::from(y) / f64::from(SIZE.1),
            );
            let far = ((x - 0.5) / 0.55).hypot((y - 1.08) / 0.33);
            let glow = mix(
                shade(0x0b0716, 1.0),
                shade(0x7a3fe0, 1.0),
                0.31 * (1.0 - far).max(0.0),
            );
            data.extend(mix(glow, [0; 3], (1.0 - y / 0.12).max(0.0) * 0.8));
        }
    }
    stars(
        41,
        240,
        &[0xb48cff, 0x7fe0c8, 0xffffff, 0x7a59c9],
        SIZE,
        |x, y, color, shine| {
            if x < SIZE.0 && y < SIZE.1 {
                let i = ((y * SIZE.0 + x) * 3) as usize;
                let old = [data[i], data[i + 1], data[i + 2]];
                data[i..i + 3].copy_from_slice(&mix(old, color, 0.25 + shine * 0.6));
            }
        },
    );
    Rgb {
        data,
        width: SIZE.0,
        height: SIZE.1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_haze_never_jumps_between_screens() {
        for x in [0.0, 0.3, 0.9] {
            for step in 0..4000 {
                let y = step as f32 / 1000.0;
                let d = (haze(x, y) - haze(x, y + 0.001)).abs();
                assert!(d < 0.02, "{d} at {x}, {y}");
            }
        }
    }

    /// A picture that fades from white at the top to black at the bottom.
    fn day() -> Rgba {
        Rgba {
            data: (0..64u8)
                .flat_map(|row| {
                    let v = 255 - row * 4;
                    [v, v, v, 255].repeat(8)
                })
                .collect(),
            width: 8,
            height: 64,
        }
    }

    #[test]
    fn the_picture_is_the_right_way_up_on_every_screen() {
        let px = day();
        for screen in 0..4 {
            let top = soft(&px, 0.5, screen as f32 + 0.25)[0];
            let low = soft(&px, 0.5, screen as f32 + 0.75)[0];
            assert!(top > low + 100.0, "screen {screen}: {top} over {low}");
        }
    }

    #[test]
    fn the_picture_never_jumps_between_screens() {
        let px = day();
        for step in 0..3999 {
            let y = step as f32 / 1000.0;
            let d = (soft(&px, 0.5, y)[0] - soft(&px, 0.5, y + 0.001)[0]).abs();
            assert!(d < 2.0, "{d} at {y}");
        }
    }

    #[test]
    fn sizes_follow_the_window() {
        let px = Rgba {
            data: vec![90; 8 * 4 * 4],
            width: 8,
            height: 4,
        };
        let sky = sky(&px, &px, 0x0a4448, (200, 100));
        assert_eq!((sky.strip.width, sky.strip.height), (100, 150));
        assert_eq!((sky.shore.width, sky.shore.height), (200, 88));
        assert_eq!(sky.strip.data.len(), 100 * 150 * 3);
        assert_eq!(sky.shore.data.len(), 200 * 88 * 3);
    }
}
