//! Wallpaper accent extraction, deliberately run on a small image.

pub(super) fn accent_from_pixels(image: &image::RgbImage) -> String {
    let mut bins = [0.0f64; 24];
    for pixel in image.pixels() {
        let [r, g, b] = [
            pixel[0] as f64 / 255.0,
            pixel[1] as f64 / 255.0,
            pixel[2] as f64 / 255.0,
        ];
        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        let delta = max - min;
        let saturation = if max == 0.0 { 0.0 } else { delta / max };
        if saturation < 0.28 || !(0.22..=0.96).contains(&max) {
            continue;
        }
        let hue = if delta == 0.0 {
            0.0
        } else if max == r {
            60.0 * (((g - b) / delta) % 6.0)
        } else if max == g {
            60.0 * ((b - r) / delta + 2.0)
        } else {
            60.0 * ((r - g) / delta + 4.0)
        };
        let bucket = ((hue.rem_euclid(360.0) / 15.0) as usize).min(23);
        let brightness_fit = 1.0 - ((max - 0.62).abs() / 0.62).min(1.0);
        bins[bucket] += saturation * (0.25 + brightness_fit);
    }
    let bin = bins
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.total_cmp(b.1))
        .map_or(0, |(i, _)| i);
    let mut best = [255u8, 188, 121];
    let mut score = -1.0f64;
    for p in image.pixels() {
        let [r, g, b] = [
            p[0] as f64 / 255.0,
            p[1] as f64 / 255.0,
            p[2] as f64 / 255.0,
        ];
        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        let delta = max - min;
        let sat = if max == 0.0 { 0.0 } else { delta / max };
        if sat < 0.28 || !(0.22..=0.96).contains(&max) {
            continue;
        }
        let h = if delta == 0.0 {
            0.0
        } else if max == r {
            60.0 * (((g - b) / delta) % 6.0)
        } else if max == g {
            60.0 * ((b - r) / delta + 2.0)
        } else {
            60.0 * ((r - g) / delta + 4.0)
        };
        if ((h.rem_euclid(360.0) / 15.0) as usize).min(23) != bin {
            continue;
        }
        let brightness_fit = 1.0 - ((max - 0.62).abs() / 0.62).min(1.0);
        let current = sat * (0.25 + brightness_fit);
        if current > score {
            score = current;
            best = [p[0], p[1], p[2]];
        }
    }
    format!("#{:02X}{:02X}{:02X}", best[0], best[1], best[2])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hue_histogram_prefers_saturated_image_color_and_ignores_grey() {
        let mut image = image::RgbImage::from_pixel(32, 32, image::Rgb([120, 120, 120]));
        for y in 0..32 {
            for x in 0..18 {
                image.put_pixel(x, y, image::Rgb([30, 190, 220]));
            }
        }
        assert_eq!(accent_from_pixels(&image), "#1EBEDC");
    }
}
