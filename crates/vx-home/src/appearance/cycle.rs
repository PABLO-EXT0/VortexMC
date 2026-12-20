//! Wallpaper stepping: the previous or next picture in list order, or a random one that is never the current picture.

use super::Appearance;
use rand::Rng;
use serde_json::{json, Value};
use vx_core::{VxError, VxResult};

/// How the selection moves through the wallpaper list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Step {
    Previous,
    Next,
    Random,
}

/// The list index to move to. `current` is None when the selected id is not in the list.
/// `roll` returns a uniform number in `0..n`; it is only called for `Step::Random`.
pub(super) fn target_index(
    len: usize,
    current: Option<usize>,
    step: Step,
    roll: impl FnOnce(usize) -> usize,
) -> usize {
    match step {
        Step::Next => (current.unwrap_or(0) + 1) % len,
        Step::Previous => (current.unwrap_or(0) + len - 1) % len,
        Step::Random => {
            // Draw from every other entry: one slot fewer when the current picture is in the list.
            let pool = if current.is_some() { len - 1 } else { len };
            if pool == 0 {
                return current.unwrap_or(0);
            }
            let pick = roll(pool).min(pool - 1);
            match current {
                Some(now) if pick >= now => pick + 1,
                _ => pick,
            }
        }
    }
}

impl Appearance {
    /// The next wallpaper in list order, wrapping at the end.
    pub fn next_wallpaper(&self) -> VxResult<Value> {
        self.step_wallpaper(Step::Next)
    }

    /// The previous wallpaper in list order, wrapping at the start.
    pub fn prev_wallpaper(&self) -> VxResult<Value> {
        self.step_wallpaper(Step::Previous)
    }

    /// A random wallpaper, never the one showing when there is more than one.
    pub fn random_wallpaper(&self) -> VxResult<Value> {
        self.step_wallpaper(Step::Random)
    }

    fn step_wallpaper(&self, step: Step) -> VxResult<Value> {
        let all = self.list_wallpapers()?;
        let rows = all["wallpapers"].as_array().cloned().unwrap_or_default();
        if rows.is_empty() {
            return Err(VxError::validation("No wallpapers are available."));
        }
        let current = all["selected"].as_str().unwrap_or("lakeside");
        let position = rows.iter().position(|w| w["id"] == current);
        let index = target_index(rows.len(), position, step, |n| {
            rand::thread_rng().gen_range(0..n)
        });
        let chosen = rows[index]["id"].as_str().unwrap_or("lakeside");
        let config = self.apply_config_patch(json!({"appearance":{"wallpaper":chosen}}))?;
        Ok(json!({"wallpaper":chosen,"config":config["appearance"]}))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn next_and_previous_wrap_in_list_order() {
        assert_eq!(target_index(4, Some(1), Step::Next, |_| 0), 2);
        assert_eq!(target_index(4, Some(3), Step::Next, |_| 0), 0);
        assert_eq!(target_index(4, Some(1), Step::Previous, |_| 0), 0);
        assert_eq!(target_index(4, Some(0), Step::Previous, |_| 0), 3);
        // An unknown current id starts from the first entry, as the old next step did.
        assert_eq!(target_index(4, None, Step::Next, |_| 0), 1);
    }

    #[test]
    fn random_never_repeats_the_current_picture() {
        for len in 2..8 {
            for current in 0..len {
                for roll in 0..len {
                    let picked =
                        target_index(len, Some(current), Step::Random, |n| roll.min(n - 1));
                    assert_ne!(picked, current, "len {len} current {current} roll {roll}");
                    assert!(picked < len);
                }
            }
        }
    }

    #[test]
    fn random_covers_every_other_picture() {
        let picks: Vec<usize> = (0..3)
            .map(|roll| target_index(4, Some(2), Step::Random, |_| roll))
            .collect();
        assert_eq!(picks, vec![0, 1, 3]);
    }

    #[test]
    fn random_with_one_picture_keeps_it() {
        assert_eq!(target_index(1, Some(0), Step::Random, |_| 0), 0);
        assert_eq!(target_index(1, None, Step::Random, |_| 0), 0);
    }

    #[test]
    fn random_without_a_known_current_uses_the_whole_list() {
        assert_eq!(target_index(3, None, Step::Random, |n| n - 1), 2);
    }
}
