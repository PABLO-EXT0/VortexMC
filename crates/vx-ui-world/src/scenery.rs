//! The sky, the ground and the colours for a wallpaper: painted on a worker, shown on the UI thread.
use slint::{Color, ComponentHandle, Image, Rgb8Pixel, Rgba8Pixel, SharedPixelBuffer};
use vx_ui_slint::{AppWindow, Tokens, World};
use vx_world::palette::{self, Palette};
use vx_world::{ground, sky, Rgb, Rgba};

/// Everything a wallpaper gives the window, ready to hand to the UI thread.
pub struct Scenery {
    pub palette: Palette,
    pub name: String,
    strip: SharedPixelBuffer<Rgb8Pixel>,
    shore: SharedPixelBuffer<Rgb8Pixel>,
    earth: SharedPixelBuffer<Rgb8Pixel>,
    flora: SharedPixelBuffer<Rgba8Pixel>,
    map: SharedPixelBuffer<Rgba8Pixel>,
}

fn opaque(p: &Rgb) -> SharedPixelBuffer<Rgb8Pixel> {
    SharedPixelBuffer::clone_from_slice(&p.data, p.width, p.height)
}

fn clear(p: &Rgba) -> SharedPixelBuffer<Rgba8Pixel> {
    SharedPixelBuffer::clone_from_slice(&p.data, p.width, p.height)
}

/// `tropical-cove` as `Tropical cove`. Uploaded pictures have an id for a name, which says nothing: those stay blank.
fn title(key: &str) -> String {
    let stem = key.rsplit(['/', '\\']).next().unwrap_or(key);
    let stem = stem.split('.').next().unwrap_or(stem);
    let words = stem.replace(['-', '_'], " ");
    if words.chars().any(|c| c.is_ascii_digit()) || words.len() > 28 {
        return String::new();
    }
    let mut chars = words.chars();
    chars
        .next()
        .map_or_else(String::new, |c| c.to_uppercase().chain(chars).collect())
}

/// Paints the scenery for a window of `size` physical pixels from its sharp and blurred wallpaper. `key` is the
/// wallpaper's path or bundled name. Slow (about 0.1 s): call it on a worker.
pub fn paint(key: &str, sharp: &Rgba, blurred: &Rgba, size: (u32, u32)) -> Scenery {
    let palette = palette::bundled(key).unwrap_or_else(|| {
        palette::from_pixels(
            sharp
                .data
                .as_chunks::<4>()
                .0
                .iter()
                .step_by(7)
                .map(|p| [p[0], p[1], p[2]]),
        )
    });
    let sky = sky::sky(sharp, blurred, palette.field2, size);
    let tiles = f64::from(size.0) * ground::ROWS as f64 / f64::from(size.1.max(1));
    let ground = ground::ground(&palette, (tiles.round() as usize).clamp(26, 96));
    Scenery {
        palette,
        name: title(key),
        strip: opaque(&sky.strip),
        shore: opaque(&sky.shore),
        earth: opaque(&ground.earth),
        flora: clear(&ground.flora),
        map: clear(&ground.map),
    }
}

pub fn color(rgb: u32) -> Color {
    Color::from_argb_encoded(0xFF00_0000 | rgb)
}

/// Recolours the window. The accent is the caller's: the user may have picked their own.
pub fn recolor(ui: &AppWindow, p: &Palette) {
    let tokens = ui.global::<Tokens>();
    tokens.set_deep(color(p.deep));
    tokens.set_base(color(p.base));
    tokens.set_lift(color(p.lift));
    tokens.set_lift2(color(p.lift2));
    tokens.set_field(color(p.field));
    tokens.set_field2(color(p.field2));
    tokens.set_ink(color(p.ink));
    tokens.set_muted(color(p.muted));
}

/// Shows the scenery in its colours.
pub fn show(ui: &AppWindow, scenery: Scenery) {
    recolor(ui, &scenery.palette);
    let world = ui.global::<World>();
    world.set_wallpaper_name(scenery.name.into());
    world.set_sky(Image::from_rgb8(scenery.strip));
    world.set_shore(Image::from_rgb8(scenery.shore));
    world.set_earth(Image::from_rgb8(scenery.earth));
    world.set_flora(Image::from_rgba8(scenery.flora));
    world.set_map(Image::from_rgba8(scenery.map));
    if world.get_abyss().size().width == 0 {
        world.set_abyss(Image::from_rgb8(opaque(&sky::void())));
        world.set_plinth(Image::from_rgb8(opaque(&ground::plinth())));
    }
    world.set_ready(true);
}

#[cfg(test)]
mod tests {
    use super::title;

    #[test]
    fn a_wallpaper_is_named_after_its_file() {
        assert_eq!(
            title("/home/a/wallpapers/tropical-cove.webp"),
            "Tropical cove"
        );
        assert_eq!(title("file-C:\\x\\windmill-dusk.webp"), "Windmill dusk");
        assert_eq!(title("/x/9f3a77.webp"), "");
    }
}
