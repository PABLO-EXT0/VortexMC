//! Skin swaps in the preview. The last picture of the figure stays on this thread; a new figure with a different skin
//! starts from it (a crossfade over `motion::FADE_MS`) and celebrates with a wave. No caller has to say a skin changed.
use std::cell::RefCell;
use std::hash::{Hash, Hasher};

use slint::{Rgba8Pixel, SharedPixelBuffer};

use crate::motion;

type Picture = SharedPixelBuffer<Rgba8Pixel>;

thread_local! {
    static LAST: RefCell<Option<(u64, Picture)>> = const { RefCell::new(None) };
}

/// Identifies what the figure shows: the skin pixels (`data`, `w` x `h`, `k` skin-to-picture scale) and the arm model
/// (a model change is a new figure too).
pub fn skin_key(data: &[u8], w: usize, h: usize, k: usize, slim: bool) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    data.hash(&mut hasher);
    (w, h, k, slim).hash(&mut hasher);
    hasher.finish()
}

/// The last picture shown, when it showed a different skin than `key`. Taking it clears it.
pub fn take_previous(key: u64) -> Option<Picture> {
    LAST.with(|l| l.borrow_mut().take())
        .and_then(|(old, px)| (old != key).then_some(px))
}

/// Keeps `picture` as the one a later, different skin will fade from.
pub fn remember(key: u64, picture: &Picture) {
    LAST.with(|l| *l.borrow_mut() = Some((key, picture.clone())));
}

/// Blends `from` (the old picture) into `to` (the new one, same size) at `t` in 0..=1 of the fade: 0 is all `from`, 1 all `to`.
pub fn blend(from: &[Rgba8Pixel], to: &mut [Rgba8Pixel], t: f64) {
    let share = motion::crossfade(t);
    let mix = |o: u8, n: u8| (f64::from(o) * (1.0 - share) + f64::from(n) * share).round() as u8;
    for (o, n) in from.iter().zip(to.iter_mut()) {
        *n = Rgba8Pixel {
            r: mix(o.r, n.r),
            g: mix(o.g, n.g),
            b: mix(o.b, n.b),
            a: mix(o.a, n.a),
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 4 x 4 skin filled with `v`, at scale 1.
    fn key(v: u8, slim: bool) -> u64 {
        skin_key(&[v; 4 * 4 * 4], 4, 4, 1, slim)
    }

    #[test]
    fn the_key_changes_with_the_skin_and_the_arm_model() {
        assert_eq!(key(1, false), key(1, false));
        assert_ne!(key(1, false), key(2, false));
        assert_ne!(key(1, false), key(1, true));
    }

    #[test]
    fn a_new_skin_takes_the_old_picture_once() {
        let a = key(1, false);
        let b = key(2, false);
        let pic = SharedPixelBuffer::<Rgba8Pixel>::new(2, 2);
        remember(a, &pic);
        assert!(take_previous(a).is_none(), "the same skin is no change");
        remember(a, &pic);
        assert!(take_previous(b).is_some());
        assert!(take_previous(b).is_none(), "taken once");
    }

    #[test]
    fn the_blend_goes_from_the_old_pixels_to_the_new_ones() {
        let px = |r, g, b, a| Rgba8Pixel { r, g, b, a };
        let from = [px(0, 100, 200, 255)];
        let mut to = [px(255, 0, 0, 0)];
        blend(&from, &mut to, 0.0);
        assert_eq!(
            to,
            [px(0, 100, 200, 255)],
            "at the start the old picture shows"
        );
        let mut to = [px(255, 0, 0, 0)];
        blend(&from, &mut to, 1.0);
        assert_eq!(to, [px(255, 0, 0, 0)], "at the end the new one");
        let mut to = [px(255, 255, 255, 255)];
        blend(&[px(0, 0, 0, 0)], &mut to, 0.5);
        assert_eq!(to, [px(128, 128, 128, 128)]);
    }
}
