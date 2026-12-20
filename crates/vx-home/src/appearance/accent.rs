//! Wallpaper accent for the Home swatches and the matched accent. The rules live in `vx_accent` (the same crate
//! `vx_ui_skin::wallpaper::accent` calls), so both sides agree. This file only adapts an image to those pixels.

/// Dominant vivid colour as `#RRGGBB`, readable as an accent fill.
pub(super) fn accent_from_pixels(image: &image::RgbImage) -> String {
    let (r, g, b) =
        vx_accent::dominant_rgb(image.pixels().map(|p| p.0)).unwrap_or(vx_accent::FALLBACK_RGB);
    let (r, g, b) = vx_accent::readable_accent((r, g, b));
    format!("#{r:02X}{g:02X}{b:02X}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn is_blue(hex: &str) -> bool {
        let v = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).unwrap();
        let (r, g, b) = (v(1), v(3), v(5));
        b > r && b > g
    }

    #[test]
    fn blue_sky_with_a_few_red_roses_gives_a_blue_swatch() {
        let mut image = image::RgbImage::from_pixel(100, 100, image::Rgb([70, 130, 215]));
        for y in 0..100 {
            for x in 0..5 {
                image.put_pixel(x, y, image::Rgb([230, 20, 30]));
            }
        }
        for y in 0..100 {
            for x in 5..10 {
                image.put_pixel(x, y, image::Rgb([128, 128, 128]));
            }
        }
        let hex = accent_from_pixels(&image);
        assert!(is_blue(&hex), "{hex}");
    }

    #[test]
    fn mostly_green_image_gives_a_green_swatch() {
        let image = image::RgbImage::from_pixel(64, 64, image::Rgb([60, 160, 50]));
        let hex = accent_from_pixels(&image);
        let (r, g, b) = (
            u8::from_str_radix(&hex[1..3], 16).unwrap(),
            u8::from_str_radix(&hex[3..5], 16).unwrap(),
            u8::from_str_radix(&hex[5..7], 16).unwrap(),
        );
        assert!(g > r && g > b, "{hex}");
    }

    #[test]
    fn grey_image_falls_back_to_the_amber_default() {
        let image = image::RgbImage::from_pixel(8, 8, image::Rgb([120, 120, 120]));
        let hex = accent_from_pixels(&image);
        let r = u8::from_str_radix(&hex[1..3], 16).unwrap();
        let b = u8::from_str_radix(&hex[5..7], 16).unwrap();
        assert!(r > 200 && r > b, "{hex}");
    }
}
