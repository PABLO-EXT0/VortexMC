//! Screenshot tour glue. The tour opens a route as `Route@state`; a page that finds a state for its
//! route shows that state's fixture instead of asking the bridge. The state is set only by the tour
//! timer (VORTEXMC_UI_TOUR), so none of this runs in a normal launch.
use slint::{ComponentHandle, Rgba8Pixel, SharedPixelBuffer};
use vx_ui_slint::{AppWindow, Chrome, Nav};

/// The bundled skin of the tour account "Pablo" (64x64 RGBA).
const PABLO_SKIN: &[u8] = include_bytes!("../fixtures/skin-endman.png");

/// The state the tour opened `route` with, or None on a normal visit.
pub fn state_for(ui: &AppWindow, route: &str) -> Option<String> {
    let state = ui.get_screenshot_state();
    (!state.is_empty() && ui.global::<Nav>().get_route() == route).then(|| state.to_string())
}

/// True when the screenshot tour is running.
pub fn enabled() -> bool {
    std::env::var_os("VORTEXMC_UI_TOUR").is_some()
}

/// Tour only: the header shows the signed-in account "Pablo" with his skin head (mockups 01-54).
pub fn sign_in_pablo(ui: &AppWindow) {
    let chrome = ui.global::<Chrome>();
    chrome.set_signed_in(true);
    chrome.set_account_name("Pablo".into());
    if let Some(head) = head_image(34) {
        chrome.set_avatar(head);
        chrome.set_has_avatar(true);
    }
}

/// The skin texture of the tour account, decoded once per call.
fn skin() -> Option<crate::Texture> {
    crate::Texture::decode_png(PABLO_SKIN).ok()
}

/// The front of the head (skin x 8..16, y 8..16) with the hat layer (x 40..48) over it, scaled to `size`.
fn head_image(size: u32) -> Option<slint::Image> {
    let texture = skin()?;
    let k = texture.k.max(1);
    let at = |x: usize, y: usize| {
        let i = (y * texture.w + x) * 4;
        [
            texture.data[i],
            texture.data[i + 1],
            texture.data[i + 2],
            texture.data[i + 3],
        ]
    };
    let mut buffer = SharedPixelBuffer::<Rgba8Pixel>::new(size, size);
    for (n, out) in buffer.make_mut_slice().iter_mut().enumerate() {
        let (x, y) = (n % size as usize, n / size as usize);
        let (sx, sy) = (8 + x * 8 / size as usize, 8 + y * 8 / size as usize);
        let base = at(sx * k, sy * k);
        let hat = at((sx + 32) * k, sy * k);
        let a = hat[3] as u32;
        let mix = |b: u8, h: u8| ((h as u32 * a + b as u32 * (255 - a)) / 255) as u8;
        *out = Rgba8Pixel {
            r: mix(base[0], hat[0]),
            g: mix(base[1], hat[1]),
            b: mix(base[2], hat[2]),
            a: 255,
        };
    }
    Some(slint::Image::from_rgba8(buffer))
}

/// Tour only: the hero figure of the tour account, rendered from the bundled skin.
pub fn hero_figure(accent: &str) -> Option<slint::Image> {
    let texture = skin()?;
    let mut figure = crate::Figure::new(
        240.0,
        320.0,
        1.0,
        texture,
        false,
        accent,
        None,
        crate::HERO_YAW,
        crate::HERO_ZOOM,
        0.0,
    );
    figure.set_shadow(true);
    figure.set_hero_pose();
    let (rgba, width, height) = figure.render(0.0);
    let mut buffer = SharedPixelBuffer::<Rgba8Pixel>::new(width as u32, height as u32);
    buffer.make_mut_bytes().copy_from_slice(rgba);
    Some(slint::Image::from_rgba8(buffer))
}

/// Tour only: the Home hero figure as a live figure. `wave` starts its one wave (Home opened); `frame` draws
/// the next picture for `now` (ms). With reduced motion the figure stays in its pose and `wave` does nothing.
pub struct HeroFigure {
    figure: crate::Figure,
}

impl HeroFigure {
    pub fn new(accent: &str, still: bool) -> Option<Self> {
        let texture = skin()?;
        let mut figure = crate::Figure::new(
            240.0,
            320.0,
            1.0,
            texture,
            false,
            accent,
            None,
            crate::HERO_YAW,
            crate::HERO_ZOOM,
            0.0,
        );
        figure.set_shadow(true);
        figure.set_hero_pose();
        figure.set_still(still);
        Some(Self { figure })
    }

    pub fn wave(&mut self, now: f64) {
        self.figure.do_wave(now);
    }

    pub fn frame(&mut self, now: f64) -> slint::Image {
        self.figure.tick(now);
        let (rgba, width, height) = self.figure.render(now);
        let mut buffer = SharedPixelBuffer::<Rgba8Pixel>::new(width as u32, height as u32);
        buffer.make_mut_bytes().copy_from_slice(rgba);
        slint::Image::from_rgba8(buffer)
    }
}
