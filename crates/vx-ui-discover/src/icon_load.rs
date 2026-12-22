//! Discover card icons: fetches the pictures on screen in parallel, and puts each one on its row as soon as it is decoded.
use super::icon_pool::{self, ICON_WORKERS};
use super::{is_url, with, Ctl};
use crate::tint;
use slint::{ComponentHandle, Model};
use vx_ui_core::upgrade_in_event_loop;
use vx_ui_skin::cover::Picture;
use vx_ui_slint::AppWindow;

/// Decoded icons kept in memory for the session (about 100 KB each). Older ones are dropped and reload from disk.
const ICON_MEMORY: usize = 120;
/// The sizes tiles.slint and detail.slint draw an icon at.
const SMALL: f32 = 78.0;
const LARGE: f32 = 141.0;

/// A project's icon at both sizes, with the colour of its block.
#[derive(Clone, Default)]
pub(crate) struct Icon {
    pub small: slint::Image,
    pub large: slint::Image,
    pub tint: slint::Color,
}

/// An icon as the worker leaves it.
struct Decoded {
    small: Picture,
    large: Picture,
    tint: Option<slint::Color>,
}

impl Decoded {
    fn read(path: &str, scale: f32) -> Self {
        let at = |size: f32| {
            let px = ((size * scale).round() as u32).max(1);
            Picture::decode(path, (px, px))
        };
        let small = at(SMALL);
        Self {
            tint: tint::block_tint(&small),
            large: at(LARGE),
            small,
        }
    }
    fn wrap(self) -> Option<Icon> {
        Some(Icon {
            small: self.small.into_image()?,
            large: self.large.into_image()?,
            tint: self.tint.unwrap_or_default(),
        })
    }
}

/// Fetches the pictures of the cards on screen. Up to `ICON_WORKERS` run at once, and each one is shown as soon as
/// it is decoded. Each URL is requested once per session (until it leaves the memory limit), so a failed picture
/// stays blank instead of retrying on every push.
pub(super) fn fetch_missing_icons(ui: &AppWindow) {
    let Some((icons, urls)) = with(|c| {
        let icons = c.icons.clone()?;
        let mut urls: Vec<String> =
            c.vm.visible_results()
                .iter()
                .map(|i| i.icon.clone())
                .filter(|u| {
                    is_url(u) && !c.icon_pictures.contains_key(u) && !c.icon_inflight.contains(u)
                })
                .collect();
        urls.sort();
        urls.dedup();
        c.icon_inflight.extend(urls.iter().cloned());
        Some((icons, urls))
    }) else {
        return;
    };
    if urls.is_empty() {
        return;
    }
    let weak = ui.as_weak();
    let scale = ui.window().scale_factor();
    // Runs on a worker: the fetch (or disk read) and the decode happen off the UI thread.
    let work = move |url: String| {
        let picture = icons(&url).map(|path| Decoded::read(&path.to_string_lossy(), scale));
        upgrade_in_event_loop(weak.clone(), move |_ui| land_icon(url, picture));
    };
    icon_pool::run_jobs(urls, ICON_WORKERS, work);
}

/// Runs on the UI thread when one icon is ready (or has failed for good).
fn land_icon(url: String, picture: Option<Decoded>) {
    let icon = picture.and_then(Decoded::wrap);
    with(|c| {
        c.icon_inflight.remove(&url);
        remember_icon(c, url, icon);
    });
    show_landed_icons();
}

/// Stores a decoded icon, dropping the oldest ones past `ICON_MEMORY`.
fn remember_icon(c: &mut Ctl, url: String, icon: Option<Icon>) {
    if c.icon_pictures.insert(url.clone(), icon).is_none() {
        c.icon_order.push_back(url);
    }
    while c.icon_order.len() > ICON_MEMORY {
        if let Some(old) = c.icon_order.pop_front() {
            c.icon_pictures.remove(&old);
        }
    }
}

/// Sets the pictures that just arrived on the rows that are still blank. Other rows keep their state, so
/// the list does not rebuild and the cards that are already shown do not replay their entrance.
pub(super) fn show_landed_icons() {
    with(|c| {
        let Some(model) = c.results_model.clone() else {
            return;
        };
        for (i, url) in c.row_urls.iter().enumerate() {
            if url.is_empty() {
                continue;
            }
            let Some(mut item) = model.row_data(i) else {
                continue;
            };
            if item.icon.size().width > 0 {
                continue;
            }
            if let Some(Some(icon)) = c.icon_pictures.get(url) {
                item.icon = icon.small.clone();
                item.icon_large = icon.large.clone();
                item.tint = icon.tint;
                model.set_row_data(i, item);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_memory_keeps_the_newest_icons_and_drops_the_oldest() {
        let mut c = Ctl::default();
        for i in 0..ICON_MEMORY + 5 {
            remember_icon(&mut c, format!("https://cdn.modrinth.com/{i}.png"), None);
        }
        assert_eq!(c.icon_pictures.len(), ICON_MEMORY);
        assert_eq!(c.icon_order.len(), ICON_MEMORY);
        assert!(!c
            .icon_pictures
            .contains_key("https://cdn.modrinth.com/0.png"));
        assert!(c
            .icon_pictures
            .contains_key(&format!("https://cdn.modrinth.com/{}.png", ICON_MEMORY + 4)));
    }

    #[test]
    fn storing_the_same_url_twice_does_not_use_up_a_slot() {
        let mut c = Ctl::default();
        remember_icon(&mut c, "https://cdn.modrinth.com/a.png".into(), None);
        remember_icon(&mut c, "https://cdn.modrinth.com/a.png".into(), None);
        assert_eq!(c.icon_order.len(), 1);
        assert_eq!(c.icon_pictures.len(), 1);
    }
}
