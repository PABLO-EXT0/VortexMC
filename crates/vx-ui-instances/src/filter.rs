//! The Instances filter chips: which instances a chip shows, and which chips the toolbar offers.
use crate::Instance;

/// "Recent" covers instances played within this many seconds (one week).
pub const RECENT_WINDOW_S: i64 = 7 * 24 * 3600;

/// Loaders in the order their chips appear; any other loader follows, alphabetically.
const LOADER_ORDER: [&str; 5] = ["Fabric", "Forge", "NeoForge", "Quilt", "Horizon"];

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Filter {
    #[default]
    All,
    /// Played within `RECENT_WINDOW_S` of now.
    Recent,
    /// Any loader other than vanilla.
    Modded,
    Vanilla,
    /// Playing right now.
    Running,
    /// One loader, by its lowercase id ("fabric", "neoforge", ...).
    Loader(String),
}

impl Filter {
    /// Whether an instance belongs to this filter. `now` is the clock the Recent window counts from.
    pub fn matches(&self, instance: &Instance, now: i64) -> bool {
        match self {
            Filter::All => true,
            Filter::Recent => {
                instance.last_played_s > 0 && now - instance.last_played_s <= RECENT_WINDOW_S
            }
            Filter::Modded => instance.loader != "Vanilla",
            Filter::Vanilla => instance.loader == "Vanilla",
            Filter::Running => instance.running,
            Filter::Loader(id) => instance.loader.to_ascii_lowercase() == *id,
        }
    }
}

/// The filter a chip key names. An unknown loader key matches nothing; the page falls back to All when a key has no chip.
pub fn filter_from_key(key: &str) -> Filter {
    match key.to_ascii_lowercase().as_str() {
        "" | "all" => Filter::All,
        "recent" => Filter::Recent,
        "modded" => Filter::Modded,
        "vanilla" => Filter::Vanilla,
        "running" => Filter::Running,
        other => Filter::Loader(other.to_owned()),
    }
}

/// The chips for these instances as (key, label). "All" is always first. Recent, Modded and Vanilla appear
/// only when at least one instance matches; each loader present gets its own chip. Running and Issues always
/// follow, so the two states can be found at any time.
pub fn chips(instances: &[Instance], now: i64) -> Vec<(String, String)> {
    let mut chips = vec![("all".to_owned(), "All".to_owned())];
    for (filter, key, label) in [
        (Filter::Recent, "recent", "Recent"),
        (Filter::Modded, "modded", "Modded"),
        (Filter::Vanilla, "vanilla", "Vanilla"),
    ] {
        if instances.iter().any(|i| filter.matches(i, now)) {
            chips.push((key.to_owned(), label.to_owned()));
        }
    }
    let mut loaders: Vec<&str> = Vec::new();
    for instance in instances {
        let loader = instance.loader.as_str();
        if loader != "Vanilla" && !loaders.contains(&loader) {
            loaders.push(loader);
        }
    }
    loaders.sort_by_key(|loader| {
        let rank = LOADER_ORDER
            .iter()
            .position(|known| known == loader)
            .unwrap_or(LOADER_ORDER.len());
        (rank, loader.to_owned())
    });
    chips.extend(
        loaders
            .into_iter()
            .map(|loader| (loader.to_ascii_lowercase(), loader.to_owned())),
    );
    // Issues is answered by the page: a broken folder, or an instance whose last launch failed.
    chips.push(("running".to_owned(), "Running".to_owned()));
    chips.push(("issues".to_owned(), "Issues".to_owned()));
    chips
}

#[cfg(test)]
mod tests {
    use super::*;

    fn instance(loader: &str, last_played_s: i64) -> Instance {
        Instance {
            loader: loader.into(),
            last_played_s,
            ..Instance::default()
        }
    }

    #[test]
    fn recent_means_played_within_the_window() {
        let now = 1_000_000;
        let fresh = instance("Fabric", now - 60);
        let stale = instance("Fabric", now - RECENT_WINDOW_S - 1);
        let never = instance("Fabric", 0);
        assert!(Filter::Recent.matches(&fresh, now));
        assert!(!Filter::Recent.matches(&stale, now));
        assert!(!Filter::Recent.matches(&never, now));
    }

    #[test]
    fn modded_is_every_non_vanilla_loader_including_horizon() {
        assert!(Filter::Modded.matches(&instance("Horizon", 0), 0));
        assert!(Filter::Modded.matches(&instance("Quilt", 0), 0));
        assert!(!Filter::Modded.matches(&instance("Vanilla", 0), 0));
        assert!(Filter::Vanilla.matches(&instance("Vanilla", 0), 0));
    }

    #[test]
    fn loader_chip_matches_its_loader_only() {
        let forge = instance("Forge", 0);
        assert!(filter_from_key("forge").matches(&forge, 0));
        assert!(!filter_from_key("fabric").matches(&forge, 0));
        assert_eq!(
            filter_from_key("NeoForge"),
            Filter::Loader("neoforge".into())
        );
        assert_eq!(filter_from_key(""), Filter::All);
    }

    #[test]
    fn chips_show_only_what_is_present_in_loader_order() {
        let now = 1_000_000;
        let instances = vec![
            instance("Vanilla", 0),
            instance("NeoForge", now - 10),
            instance("Fabric", 0),
            instance("Horizon", 0),
            instance("Zeta", 0),
        ];
        let keys: Vec<String> = chips(&instances, now).into_iter().map(|(k, _)| k).collect();
        assert_eq!(
            keys,
            [
                "all", "recent", "modded", "vanilla", "fabric", "neoforge", "horizon", "zeta",
                "running", "issues"
            ]
        );
    }

    #[test]
    fn running_filter_matches_only_running_instances() {
        let mut playing = instance("Fabric", 0);
        playing.running = true;
        assert!(Filter::Running.matches(&playing, 0));
        assert!(!Filter::Running.matches(&instance("Fabric", 0), 0));
        assert_eq!(filter_from_key("running"), Filter::Running);
    }

    #[test]
    fn chips_without_recent_or_vanilla_leave_them_out() {
        let instances = vec![instance("Fabric", 0)];
        let labels: Vec<String> = chips(&instances, 0).into_iter().map(|(_, l)| l).collect();
        assert_eq!(labels, ["All", "Modded", "Fabric", "Running", "Issues"]);
        assert_eq!(chips(&[], 0).len(), 3);
    }
}
