//! Pure helpers for the Trash page: rows built from the bridge's JSON, the summary line and the "deleted for good in"
//! text. Nothing here touches Slint or the bridge, so the tests run on plain values.

use serde_json::{json, Value};
use std::collections::HashMap;

const HOUR: f64 = 3_600.0;
const DAY: f64 = 86_400.0;

/// One row of either tab, as Slint shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub id: String,
    pub title: String,
    pub subtitle: String,
    pub size_text: String,
    pub left_text: String,
    pub can_restore: bool,
    /// The filter chip the row belongs to: instance, server, mod, pack, world or other.
    pub kind: &'static str,
    /// The kind as the bar names it, such as "Instance" or "Resource pack".
    pub kind_text: String,
    /// The island drawn for the row: `@id` or a design name for instances and servers, a block for the rest.
    pub island: String,
    /// Whole days until the entry is gone for good.
    pub days: i64,
}

/// What the two lists and their summary lines hold after one load.
#[derive(Clone, Debug, Default)]
pub struct Loaded {
    pub items: Vec<Row>,
    pub worlds: Vec<Row>,
    /// How many days an entry is kept before it is gone for good.
    pub keep_days: i64,
    pub all_summary: String,
    pub item_summary: String,
    pub world_summary: String,
}

/// The label of a kind in the general trash. Unknown kinds read as a file.
pub fn kind_label(kind: &str) -> &'static str {
    match kind {
        "mod" => "Mod",
        "pack" => "Pack",
        "screenshot" => "Screenshot",
        "world" => "World",
        "instance" => "Instance",
        "server" => "Server",
        _ => "File",
    }
}

fn plural(n: i64, one: &'static str, many: &'static str) -> &'static str {
    if n == 1 {
        one
    } else {
        many
    }
}

/// "512 B", "3.5 KB", "1.2 GB": binary units, one decimal place from KB up, a trailing ".0" dropped.
pub fn bytes_text(bytes: i64) -> String {
    const UNITS: [&str; 4] = ["B", "KB", "MB", "GB"];
    let bytes = bytes.max(0);
    let (mut value, mut unit) = (bytes as f64, 0);
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        return format!("{bytes} B");
    }
    let text = format!("{value:.1}");
    format!(
        "{} {}",
        text.strip_suffix(".0").unwrap_or(&text),
        UNITS[unit]
    )
}

/// "Deleted for good in 6 days", "… in 5 hours", or "… in less than an hour" for the seconds left.
pub fn left_text(seconds: f64) -> String {
    let s = seconds.max(0.0);
    if s >= DAY {
        let days = (s / DAY) as i64;
        format!("Deleted for good in {days} {}", plural(days, "day", "days"))
    } else if s >= HOUR {
        let hours = (s / HOUR) as i64;
        format!(
            "Deleted for good in {hours} {}",
            plural(hours, "hour", "hours")
        )
    } else {
        "Deleted for good in less than an hour".to_string()
    }
}

/// "3 items, 1.2 GB of 2 GB. Items are kept 7 days." The caps come from the bridge's stats.
pub fn summary(stats: &Value, one: &str, many: &str) -> String {
    let count = stats["count"].as_i64().unwrap_or(0);
    let size = bytes_text(stats["size"].as_i64().unwrap_or(0));
    let max = stats["max_bytes"].as_i64().unwrap_or(0);
    let keep = stats["keep_days"].as_i64().unwrap_or(0);
    let mut out = format!("{count} {}, {size}", if count == 1 { one } else { many });
    if max > 0 {
        out.push_str(&format!(" of {}", bytes_text(max)));
    }
    out.push('.');
    if keep > 0 {
        let cap = many[..1].to_uppercase() + &many[1..];
        out.push_str(&format!(
            " {cap} are kept {keep} {}.",
            plural(keep, "day", "days")
        ));
    }
    out
}

/// The stats of both trashes as one, for the Everything list. Each has its own cap, so none is named.
pub fn both(items: &Value, worlds: &Value) -> Value {
    let sum = |key: &str| items[key].as_i64().unwrap_or(0) + worlds[key].as_i64().unwrap_or(0);
    let keep = &items["keep_days"];
    json!({
        "count": sum("count"),
        "size": sum("size"),
        "keep_days": if *keep == worlds["keep_days"] { keep.clone() } else { json!(0) },
    })
}

/// The instance names by id, from `list_instances`.
pub fn instance_names(list: &Value) -> HashMap<String, String> {
    list["instances"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|i| {
            Some((
                i["id"].as_str()?.to_string(),
                i["name"].as_str()?.to_string(),
            ))
        })
        .collect()
}

fn number(v: &Value) -> f64 {
    v.as_f64().unwrap_or(0.0)
}

/// Rows of the general trash. `now` is the Unix time the "left" text counts from.
/// Server islands, the designs a server takes when it has no island of its own.
const SERVERS: [&str; 7] = ["s0", "s1", "s2", "s3", "s4", "h0", "h1"];
/// Instance islands for an instance that is gone: a design picked by its id, so the same instance keeps its look.
const DESIGNS: [&str; 6] = ["lost", "fresh", "shop", "ore", "plate", "polarnight"];

/// The island of an instance that still exists is its own (`@id`); a deleted one takes a design.
fn island_for_instance(id: &str, names: &HashMap<String, String>) -> String {
    if names.contains_key(id) {
        format!("@{id}")
    } else {
        design_for(id, &DESIGNS)
    }
}

/// A design from `list` and a variant (`name~variant`), both chosen by the id's hash.
fn design_for(id: &str, list: &[&str]) -> String {
    let hash = id
        .bytes()
        .fold(7u32, |h, b| h.wrapping_mul(31).wrapping_add(u32::from(b)));
    let name = list[hash as usize % list.len()];
    match (hash / list.len() as u32) % 4 {
        0 => name.to_string(),
        variant => format!("{name}~{variant}"),
    }
}

/// Whole days left, never negative.
pub fn days_left(seconds: f64) -> i64 {
    (seconds.max(0.0) / DAY) as i64
}

pub fn item_rows(list: &Value, names: &HashMap<String, String>, now: f64) -> Vec<Row> {
    list["items"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|m| {
            let kind = m["kind"].as_str().unwrap_or("file");
            let label = kind_label(kind);
            let original = m["original"].as_str().unwrap_or("");
            let name = m["label"].as_str().map(str::trim).filter(|s| !s.is_empty());
            let title = name
                .or_else(|| original.rsplit('/').next().filter(|s| !s.is_empty()))
                .unwrap_or(label);
            let from = m["instance_id"]
                .as_str()
                .filter(|_| kind != "instance")
                .and_then(|id| names.get(id));
            let subtitle = match from {
                Some(instance) => format!("{label} from {instance}"),
                None => label.to_string(),
            };
            let seconds = number(&m["expires_at"]) - now;
            let id = m["id"].as_str().unwrap_or("").to_string();
            let instance = m["instance_id"].as_str().unwrap_or(id.as_str());
            let (chip, island) = match kind {
                "instance" => ("instance", island_for_instance(instance, names)),
                "server" => ("server", design_for(&id, &SERVERS)),
                "mod" => ("mod", "block:lamp".to_string()),
                "pack" => ("pack", "block:amethyst".to_string()),
                _ => ("other", "block:stone".to_string()),
            };
            Row {
                id,
                title: title.to_string(),
                subtitle,
                size_text: bytes_text(m["size"].as_i64().unwrap_or(0)),
                left_text: left_text(seconds),
                can_restore: true,
                kind: chip,
                kind_text: if kind == "pack" {
                    "Resource pack".to_string()
                } else {
                    label.to_string()
                },
                island,
                days: days_left(seconds),
            }
        })
        .collect()
}

/// Rows of the trashed worlds. A world whose instance is gone cannot be restored until the instance is.
pub fn world_rows(list: &Value) -> Vec<Row> {
    list["items"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|m| {
            let exists = m["instance_exists"].as_bool().unwrap_or(false);
            let instance = m["instance_name"].as_str().filter(|s| !s.is_empty());
            let subtitle = match (exists, instance) {
                (false, _) => "Its instance was deleted. Restore the instance first.".to_string(),
                (true, Some(name)) => format!("World from {name}"),
                (true, None) => "World".to_string(),
            };
            let id = m["id"].as_str().unwrap_or("").to_string();
            let seconds = number(&m["seconds_left"]);
            Row {
                island: "block:grass".to_string(),
                id,
                title: m["world_name"].as_str().unwrap_or("").to_string(),
                subtitle,
                size_text: bytes_text(m["size"].as_i64().unwrap_or(0)),
                left_text: left_text(seconds),
                can_restore: exists,
                kind: "world",
                kind_text: "World".to_string(),
                days: days_left(seconds),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_read_in_binary_units() {
        assert_eq!(bytes_text(0), "0 B");
        assert_eq!(bytes_text(512), "512 B");
        assert_eq!(bytes_text(1024), "1 KB");
        assert_eq!(bytes_text(3584), "3.5 KB");
        assert_eq!(bytes_text(1024 * 1024 * 1024 * 6 / 5), "1.2 GB");
        assert_eq!(bytes_text(-4), "0 B");
    }

    #[test]
    fn left_text_uses_days_then_hours() {
        assert_eq!(left_text(6.5 * DAY), "Deleted for good in 6 days");
        assert_eq!(left_text(DAY), "Deleted for good in 1 day");
        assert_eq!(left_text(5.2 * HOUR), "Deleted for good in 5 hours");
        assert_eq!(left_text(HOUR), "Deleted for good in 1 hour");
        assert_eq!(left_text(90.0), "Deleted for good in less than an hour");
        assert_eq!(left_text(-5.0), "Deleted for good in less than an hour");
    }

    #[test]
    fn summary_names_the_caps_and_the_keep_time() {
        let stats =
            json!({"count": 3, "size": 1288490189, "max_bytes": 2147483648i64, "keep_days": 7});
        assert_eq!(
            summary(&stats, "item", "items"),
            "3 items, 1.2 GB of 2 GB. Items are kept 7 days."
        );
        let one = json!({"count": 1, "size": 0, "max_bytes": 0, "keep_days": 1});
        assert_eq!(
            summary(
                &both(&stats, &json!({"count": 2, "keep_days": 7})),
                "item",
                "items"
            ),
            "5 items, 1.2 GB. Items are kept 7 days."
        );
        assert_eq!(
            summary(&one, "world", "worlds"),
            "1 world, 0 B. Worlds are kept 1 day."
        );
    }

    #[test]
    fn item_rows_take_the_kind_instance_and_expiry() {
        let list = json!({"items": [
            {"id": "a", "kind": "mod", "label": "sodium.jar", "original": "instances/i1/mods/sodium.jar",
             "size": 2048, "expires_at": 1000.0 + 2.0 * DAY, "instance_id": "i1"},
            {"id": "b", "kind": "server", "label": "", "original": "servers/s1", "size": 0,
             "expires_at": 1000.0, "instance_id": ""},
        ]});
        let names = HashMap::from([("i1".to_string(), "Survival".to_string())]);
        let rows = item_rows(&list, &names, 1000.0);
        assert_eq!(rows[0].title, "sodium.jar");
        assert_eq!(rows[0].subtitle, "Mod from Survival");
        assert_eq!(rows[0].size_text, "2 KB");
        assert_eq!(rows[0].left_text, "Deleted for good in 2 days");
        assert!(rows[0].can_restore);
        assert_eq!(rows[1].title, "s1");
        assert_eq!(rows[1].subtitle, "Server");
        assert_eq!(rows[1].left_text, "Deleted for good in less than an hour");
    }

    #[test]
    fn world_rows_block_restore_when_the_instance_is_gone() {
        let list = json!({"items": [
            {"id": "w1", "world_name": "Spawn", "instance_exists": true, "instance_name": "Survival",
             "size": 1024, "seconds_left": 3.0 * DAY},
            {"id": "w2", "world_name": "Old", "instance_exists": false, "instance_name": "Gone",
             "size": 0, "seconds_left": 10.0},
        ]});
        let rows = world_rows(&list);
        assert_eq!(rows[0].subtitle, "World from Survival");
        assert!(rows[0].can_restore);
        assert_eq!(
            rows[1].subtitle,
            "Its instance was deleted. Restore the instance first."
        );
        assert!(!rows[1].can_restore);
        assert_eq!(rows[1].left_text, "Deleted for good in less than an hour");
    }

    #[test]
    fn days_left_counts_whole_days_and_never_goes_negative() {
        assert_eq!(days_left(28.5 * DAY), 28);
        assert_eq!(days_left(DAY), 1);
        assert_eq!(days_left(-5.0), 0);
    }

    #[test]
    fn a_live_instance_is_its_own_island_and_a_gone_one_takes_a_design() {
        let names: HashMap<String, String> =
            HashMap::from([("i1".to_string(), "Northstar".to_string())]);
        assert_eq!(island_for_instance("i1", &names), "@i1");
        let gone = island_for_instance("i9", &names);
        assert!(DESIGNS
            .iter()
            .any(|d| gone == *d || gone.starts_with(&format!("{d}~"))));
        assert_eq!(design_for("i9", &DESIGNS), gone);
    }
}
