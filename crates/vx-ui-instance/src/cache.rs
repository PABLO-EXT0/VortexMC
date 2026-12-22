//! The last loaded view model and pictures of the recently opened instances, kept on the UI thread.
//! The page shows a cached instance at once, and re-fills its lists (tab switches, reloads after an
//! action) from here, so no bridge round trip and no "loading" flash happens for those.
use crate::{Health, InstanceViewModel, Pictures};
use std::cell::RefCell;

/// Instances kept at once. The newest store is last; the oldest is dropped first.
const KEEP: usize = 8;

/// One loaded instance: its view model and the pictures decoded for it.
#[derive(Clone, Default)]
pub struct Cached {
    pub model: InstanceViewModel,
    pub pictures: Pictures,
}

thread_local! {
    static CACHE: RefCell<Vec<(String, Cached)>> = const { RefCell::new(Vec::new()) };
}

/// Keeps `model` and `pictures` as the cached view of instance `id`, the newest entry.
pub fn store(id: &str, model: InstanceViewModel, pictures: Pictures) {
    CACHE.with(|c| {
        let mut entries = c.borrow_mut();
        entries.retain(|(key, _)| key != id);
        entries.push((id.to_owned(), Cached { model, pictures }));
        let excess = entries.len().saturating_sub(KEEP);
        entries.drain(..excess);
    });
}

/// A copy of the cached view of instance `id`, if there is one.
pub fn get(id: &str) -> Option<Cached> {
    with(id, Cached::clone)
}

/// Runs `f` on the cached view of instance `id` without copying it. `f` must not call back into
/// this module.
pub fn with<R>(id: &str, f: impl FnOnce(&Cached) -> R) -> Option<R> {
    CACHE.with(|c| {
        c.borrow()
            .iter()
            .find(|(key, _)| key == id)
            .map(|(_, cached)| f(cached))
    })
}

/// Writes a finished health check into the cached view of instance `id`, so a later instant open shows it.
pub fn set_health(id: &str, health: &Health) {
    CACHE.with(|c| {
        if let Some((_, cached)) = c.borrow_mut().iter_mut().find(|(key, _)| key == id) {
            cached.model.apply_health(health);
        }
    });
}

/// Replaces the decoded image payload after the corresponding model has already been shown.
/// The UI applies the returned pages from the cached value, so current tab/search state is preserved.
pub fn set_pictures(id: &str, pictures: Pictures) -> bool {
    CACHE.with(|c| {
        if let Some((_, cached)) = c.borrow_mut().iter_mut().find(|(key, _)| key == id) {
            cached.pictures = pictures;
            true
        } else {
            false
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn model(id: &str, name: &str) -> InstanceViewModel {
        InstanceViewModel {
            instance_id: id.into(),
            name: name.into(),
            ..Default::default()
        }
    }

    #[test]
    fn store_replaces_the_entry_for_an_id_and_keeps_the_newest_last() {
        store("a", model("a", "First"), Pictures::default());
        store("b", model("b", "Second"), Pictures::default());
        store("a", model("a", "Again"), Pictures::default());
        assert_eq!(get("a").unwrap().model.name, "Again");
        let ids: Vec<String> = CACHE.with(|c| c.borrow().iter().map(|(k, _)| k.clone()).collect());
        assert_eq!(ids.last().map(String::as_str), Some("a"));
    }

    #[test]
    fn the_cache_keeps_only_the_newest_instances() {
        for n in 0..KEEP + 3 {
            store(
                &format!("i{n}"),
                model(&format!("i{n}"), "x"),
                Pictures::default(),
            );
        }
        assert!(get("i0").is_none());
        assert!(get(&format!("i{}", KEEP + 2)).is_some());
    }

    #[test]
    fn set_health_updates_only_the_cached_instance() {
        store("h", model("h", "Health"), Pictures::default());
        set_health("h", &Health::from_backend(&serde_json::Value::Null));
        assert_eq!(get("h").unwrap().model.health_title, "Health unavailable");
        assert!(get("missing").is_none());
    }

    #[test]
    fn late_picture_enrichment_only_updates_an_existing_instance() {
        store("pics", model("pics", "Pictures"), Pictures::default());
        assert!(set_pictures("pics", Pictures::default()));
        assert!(!set_pictures("expired", Pictures::default()));
    }
}
