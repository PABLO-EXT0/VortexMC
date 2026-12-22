//! The skin figure's idle preview: a CPU figure ticked at the idle cadence, fading from the previous skin.
use crate::{Figure, Texture};
use vx_ui_skin_motion::swap;

/// A persistent CPU figure; callers tick at the renderer's idle cadence and copy rendered RGBA into a Slint image.
/// A figure that replaces one with another skin celebrates (a wave) and fades in from the old picture.
pub struct IdlePreview {
    figure: Figure,
    key: u64,
    /// The old skin's picture, faded out over `motion::FADE_MS` from `fade_start`.
    fade_from: Option<slint::SharedPixelBuffer<slint::Rgba8Pixel>>,
    fade_start: Option<f64>,
}
impl IdlePreview {
    pub fn new(
        width: f64,
        height: f64,
        dpr: f64,
        skin: Texture,
        slim: bool,
        accent: &str,
        cape: Option<Texture>,
    ) -> Self {
        let key = swap::skin_key(&skin.data, skin.w, skin.h, skin.k, slim);
        // Reduced motion shows the new skin at once, so no fade is kept.
        let fade_from = swap::take_previous(key).filter(|_| !crate::is_motion_still());
        let mut figure = Figure::new(
            width, height, dpr, skin, slim, accent, cape, -1.0, 0.88, 0.0,
        );
        figure.set_rest_turn(0.8);
        Self {
            figure,
            key,
            fade_from,
            fade_start: None,
        }
    }
    /// Reduced motion: no wave, no walk and no fade; the new skin shows at once.
    pub fn set_still(&mut self, on: bool) {
        self.figure.set_still(on);
        if on {
            self.fade_from = None;
        }
    }
    /// The pointer is over the figure (true) or has left it (false): the walk cycle eases in or out.
    pub fn set_walking(&mut self, now_ms: f64, on: bool) {
        self.figure.set_walking(now_ms, on);
    }
    /// One wave of the arm (the Wave pose). Reduced motion shows nothing.
    pub fn wave(&mut self, now_ms: f64) {
        self.figure.do_wave(now_ms);
    }
    /// True while the crossfade runs or the figure still plays out the player's last action. The owner's clock keeps
    /// running then, even without keyboard focus, so the fade always reaches its last frame; otherwise it can stop.
    pub fn restless(&self, now_ms: f64) -> bool {
        self.fade_from.is_some() || self.figure.restless(now_ms)
    }
    pub fn tick(&mut self, now_ms: f64) -> bool {
        self.set_still(crate::is_motion_still());
        self.figure.tick(now_ms)
    }
    pub fn turn_quarter(&mut self, now_ms: f64, direction: f64) {
        self.figure
            .turn(now_ms, direction * std::f64::consts::FRAC_PI_2);
    }
    pub fn carry_view(&mut self, from: &IdlePreview, now_ms: f64) {
        self.figure.carry_view(&from.figure, now_ms);
    }
    pub fn drag_start(&mut self, now_ms: f64, x: f64, y: f64) {
        self.figure.drag_start(now_ms, x, y);
    }
    pub fn drag_move(&mut self, now_ms: f64, x: f64, y: f64) {
        self.figure.drag_move(now_ms, x, y);
    }
    pub fn drag_end(&mut self, now_ms: f64) {
        self.figure.drag_end(now_ms);
    }
    pub fn set_active(&mut self, now_ms: f64, active: bool) {
        self.figure.set_active(now_ms, active);
    }
    /// Follows the window's scale, so the picture is shown pixel for pixel.
    pub fn set_dpr(&mut self, dpr: f64) {
        self.figure.set_dpr(dpr);
    }
    /// A frame of this figure is being drawn on the worker.
    pub fn drawing(&self) -> bool {
        self.figure.drawing()
    }
    /// The pose at `now_ms` as a frame for a worker, with the key `finish` asks for.
    pub fn job(&mut self, now_ms: f64) -> (u64, crate::Job) {
        self.begin_fade(now_ms);
        (self.key, self.figure.job(now_ms))
    }
    /// The picture of a drawn `job`. None when another figure took over since.
    pub fn finish(&mut self, key: u64, now_ms: f64, frame: crate::Buffer) -> Option<slint::Image> {
        if key != self.key {
            return None;
        }
        let picture =
            slint::SharedPixelBuffer::clone_from_slice(&frame.px, frame.w as u32, frame.h as u32);
        self.figure
            .give_back(frame)
            .then(|| self.show(now_ms, picture))
    }
    pub fn render(&mut self, now_ms: f64) -> slint::Image {
        self.begin_fade(now_ms);
        let (rgba, w, h) = self.figure.render(now_ms);
        let picture = slint::SharedPixelBuffer::clone_from_slice(rgba, w as u32, h as u32);
        self.show(now_ms, picture)
    }
    /// A changed skin fades in and waves once.
    fn begin_fade(&mut self, now_ms: f64) {
        if self.fade_from.is_some() && self.fade_start.is_none() {
            self.fade_start = Some(now_ms);
            self.figure.do_wave(now_ms);
        }
    }
    fn show(
        &mut self,
        now_ms: f64,
        mut picture: slint::SharedPixelBuffer<slint::Rgba8Pixel>,
    ) -> slint::Image {
        let finished = match (self.fade_start, self.fade_from.as_ref()) {
            (Some(start), Some(old)) => {
                let t = (now_ms - start) / crate::motion::FADE_MS;
                if t >= 1.0 || old.width() != picture.width() || old.height() != picture.height() {
                    true
                } else {
                    swap::blend(old.as_slice(), picture.make_mut_slice(), t);
                    false
                }
            }
            _ => false,
        };
        if finished {
            self.fade_from = None;
        }
        swap::remember(self.key, &picture);
        slint::Image::from_rgba8(picture)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn skin(seed: u8) -> Texture {
        let (w, h) = (64, 64);
        let d = (0..w * h * 4)
            .map(|i| {
                if i % 4 == 3 {
                    255
                } else {
                    seed.wrapping_add((i / 4) as u8)
                }
            })
            .collect();
        Texture::from_rgba(d, w, h)
    }

    /// A figure over a remembered, different skin stays restless until its fade and wave are over, then goes quiet.
    /// A drag makes it restless again.
    #[test]
    fn restless_until_the_fade_and_wave_end_then_quiet() {
        // The old skin's picture, drawn at the same size the new figure will use, is what the new one fades from.
        let mut before = IdlePreview::new(200.0, 400.0, 1.0, skin(10), false, "", None);
        before.render(0.0);

        let mut p = IdlePreview::new(200.0, 400.0, 1.0, skin(90), false, "", None);
        assert!(p.restless(0.0), "the old picture fades in");
        let mut t = 0.0;
        while t < 1000.0 && p.restless(t) && t < crate::motion::FADE_MS + 40.0 {
            p.render(t);
            t += 16.0;
        }
        assert!(p.fade_from.is_none(), "the fade reached its end");
        assert!(p.restless(t), "the wave still plays out");

        let quiet_at = 6000.0;
        assert!(!p.restless(quiet_at), "quiet once the wave has passed");

        p.drag_start(quiet_at, 10.0, 10.0);
        assert!(p.restless(quiet_at + 1.0), "a drag is restless");
        p.drag_end(quiet_at + 50.0);
        assert!(
            p.restless(quiet_at + 100.0),
            "the wake after a drag is restless"
        );
        assert!(
            !p.restless(quiet_at + 50.0 + 3500.0),
            "quiet again after a few seconds"
        );
    }
}
