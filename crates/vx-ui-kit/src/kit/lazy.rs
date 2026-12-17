//! components/lazy.js + live.js + dom.js (the parts that survive): `whenVisible` runs a load once, when the element
//! first comes within 240 px of the screen; `announce` is `overlay::Announcer`. There is no DOM to build here:
//! `h()` text-never-parsed-as-HTML is true by construction in Slint (text is always text).

pub const ROOT_MARGIN: f32 = 240.0;

/// Whether an element at [top, bottom] is within the margin of a viewport of height `view_h`.
pub fn near(top: f32, bottom: f32, view_h: f32) -> bool {
    bottom >= -ROOT_MARGIN && top <= view_h + ROOT_MARGIN
}

/// Run `load` once, the first time `near` becomes true.
#[derive(Default)]
pub struct WhenVisible {
    done: bool,
}

impl WhenVisible {
    pub fn check(&mut self, top: f32, bottom: f32, view_h: f32) -> bool {
        if self.done || !near(top, bottom, view_h) {
            return false;
        }
        self.done = true;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn near_has_a_240px_margin() {
        assert!(near(0.0, 50.0, 800.0));
        assert!(near(1039.0, 1100.0, 800.0));
        assert!(!near(1041.0, 1100.0, 800.0));
        assert!(near(-300.0, -239.0, 800.0));
        assert!(!near(-300.0, -241.0, 800.0));
    }

    #[test]
    fn loads_once() {
        let mut w = WhenVisible::default();
        assert!(!w.check(2000.0, 2100.0, 800.0));
        assert!(w.check(900.0, 1000.0, 800.0));
        assert!(!w.check(900.0, 1000.0, 800.0));
    }

    #[test]
    fn live_regions_replace_the_last_message() {
        let mut a = vx_ui_base::overlay::Announcer::default();
        a.announce("one", false);
        a.announce("two", false);
        a.announce("", false);
        a.announce("bad", true);
        assert_eq!((a.polite.as_str(), a.assertive.as_str()), ("two", "bad"));
    }
}
