use serde_json::Value;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct InstanceViewModel {
    pub instance_id: String,
    pub name: String,
    pub subtitle: String,
    pub cover: String,
    pub instance_type: String,
    /// A Horizon instance's build channel: "nightly" or "native". Empty for other instances.
    pub horizon_channel: String,
    pub minecraft_version: String,
    pub loader: String,
    /// The raw loader id ("fabric", "neoforge"), for the bridge calls.
    pub loader_id: String,
    pub playtime: String,
    pub sessions: String,
    pub worlds: String,
    pub screenshots: String,
    pub last_played: String,
    /// The backend's instance state ("stopped", "preparing", "running" or "stopping"). Drives the Play button.
    pub state: String,
    /// An install, download or update runs on this instance: Play is off until it ends.
    pub downloading: bool,
    /// The name of the task holding the instance (the backend's `busy_task`), or None.
    pub busy_task: Option<String>,
    pub base_build: String,
    pub build_profile: String,
    pub health_title: String,
    pub health_detail: String,
    pub health_tone: String,
    /// Id of the first health finding, for "Open content". Empty when there is none.
    pub health_finding_id: String,
    pub java_options: String,
    /// Per-instance appearance preset id; empty means the global appearance.
    pub appearance_preset: String,
    pub mods: Vec<ContentItem>,
    pub resource_packs: Vec<ContentItem>,
    pub shaders: Vec<ContentItem>,
    pub status: PageStatus,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ContentItem {
    pub id: String,
    pub file: String,
    pub name: String,
    pub version: String,
    pub game_version: String,
    pub enabled: bool,
    pub icon: String,
    /// A picture file on disk (a mod's cached jar icon), decoded by the UI. Empty when there is none.
    pub icon_path: String,
    /// Where the mod came from ("modrinth", "curseforge", "manual"...) and its project and build ids, for Change version.
    pub source: String,
    pub project_id: String,
    pub version_id: String,
    /// The active health findings that name this mod, as their titles joined by "; ". Empty when none does.
    pub warning: String,
    /// "red" when one of those findings is red, "amber" otherwise. Empty when there is no warning.
    pub warning_tone: String,
    /// The active health findings' reasons (`detail`) joined by "; ". Empty when none does.
    pub detail: String,
    /// Titles of the other mods named alongside this mod in active findings, deduplicated.
    pub peers: Vec<String>,
}

/// One mod named by an active health finding: its file, the finding's title, detail, peer titles and its tone ("red" or "amber").
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ModFlag {
    pub file: String,
    pub title: String,
    pub detail: String,
    pub peers: Vec<String>,
    pub tone: String,
}

/// The health line of the overview. The check runs after the page is up (see `InstanceController::load_health`),
/// so a freshly loaded model starts with `Health::pending`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Health {
    pub title: String,
    pub detail: String,
    pub tone: String,
    /// Id of the first finding, for "Open content". Empty when there is none.
    pub finding_id: String,
    /// Every mod that an active (not ignored) finding names: the mod badges and the Mods banner read these.
    pub flags: Vec<ModFlag>,
}

impl Health {
    /// Reads a `check_health` reply. A null reply (the check failed or is missing) reads as unavailable.
    pub fn from_backend(health: &Value) -> Self {
        Self {
            title: health_title(health),
            detail: health_detail(health),
            tone: health_tone(health),
            finding_id: health_finding_id(health),
            flags: health_flags(health),
        }
    }

    /// Shown until the health check answers.
    pub fn pending() -> Self {
        Self {
            title: "Checking health…".into(),
            detail: String::new(),
            tone: "warning".into(),
            finding_id: String::new(),
            flags: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum PageStatus {
    #[default]
    Loading,
    Ready,
    Empty,
    Failed,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ViewError {
    Backend(String),
}

impl InstanceViewModel {
    /// Replaces the health fields (the page's health line) with a finished or pending check.
    pub fn apply_health(&mut self, health: &Health) {
        self.health_title = health.title.clone();
        self.health_detail = health.detail.clone();
        self.health_tone = health.tone.clone();
        self.health_finding_id = health.finding_id.clone();
        mark_items(&mut self.mods, &health.flags);
    }

    pub(crate) fn from_backend(
        instance: &Value,
        mods: &Value,
        packs: &Value,
        horizon: &Value,
        health: &Value,
    ) -> Result<Self, ViewError> {
        if !instance.is_object() {
            return Err(ViewError::Backend(
                "Instance response was not an object".into(),
            ));
        }
        let mut model = Self {
            instance_id: str_at(instance, "id"),
            name: str_at(instance, "name"),
            subtitle: str_at(instance, "horizon_subtitle"),
            cover: str_at(instance, "cover"),
            instance_type: str_at(instance, "type"),
            horizon_channel: str_at(instance, "horizon_channel"),
            minecraft_version: str_at(instance, "mc_version"),
            loader: display_label(&str_at(instance, "loader")),
            loader_id: str_at(instance, "loader"),
            playtime: format_duration(instance["playtime_s"].as_f64().unwrap_or(0.0)),
            sessions: count_or_blank(instance, "sessions"),
            worlds: count_or_blank(instance, "world_count"),
            screenshots: count_or_blank(instance, "screenshot_count"),
            last_played: relative_time(instance["last_played"].as_f64()),
            state: str_at(instance, "state"),
            downloading: instance["downloading"].as_bool().unwrap_or(false),
            busy_task: instance["busy_task"]
                .as_str()
                .filter(|s| !s.is_empty())
                .map(str::to_owned),
            base_build: str_at(horizon, "base_title"),
            build_profile: display_label(&str_at(horizon, "profile")),
            health_title: health_title(health),
            health_detail: health_detail(health),
            health_tone: health_tone(health),
            health_finding_id: health_finding_id(health),
            java_options: str_at(instance, "jvm_args"),
            appearance_preset: str_at(instance, "appearance_preset"),
            mods: if instance["type"] == "horizon" {
                rows(Some(&horizon_mods(horizon)))
            } else {
                rows(mods.get("mods"))
            },
            resource_packs: rows(packs.get("resource")),
            shaders: rows(packs.get("shader")),
            status: PageStatus::Ready,
        };
        if model.loader.is_empty() {
            // Vanilla and other loader-less instances: name the type instead of leaving the loader blank.
            model.loader = match model.instance_type.as_str() {
                "vanilla" | "" => "Vanilla".into(),
                other => display_label(other),
            };
        }
        if model.last_played.is_empty() {
            model.last_played = "Never".into();
        }
        if model.subtitle.is_empty() {
            model.subtitle = format!("{}   /   {}", model.loader, model.minecraft_version);
        }
        if model.mods.is_empty() && model.resource_packs.is_empty() && model.shaders.is_empty() {
            model.status = PageStatus::Empty;
        }
        Ok(model)
    }
}

fn str_at(value: &Value, key: &str) -> String {
    value
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

fn count_or_blank(value: &Value, key: &str) -> String {
    value
        .get(key)
        .and_then(Value::as_u64)
        .map(|n| n.to_string())
        .unwrap_or_default()
}

/// Horizon's rows that are mods: native and content mods. Shader packs belong to the Shaders tab (they come from
/// the pack list too) and modpacks (.hpack) are not mods, so neither is listed here.
fn horizon_mods(horizon: &Value) -> Value {
    let kept: Vec<Value> = horizon
        .get("mods")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|row| {
            matches!(
                row.get("kind").and_then(Value::as_str),
                None | Some("native" | "content")
            )
        })
        .cloned()
        .collect();
    Value::Array(kept)
}

/// Each mod's warning: the titles and reasons of the flags that name it, once each, peer titles, and "red" when any of them is red.
fn mark_items(items: &mut [ContentItem], flags: &[ModFlag]) {
    for item in items {
        let mine: Vec<&ModFlag> = flags.iter().filter(|f| f.file == item.file).collect();
        let mut titles: Vec<&str> = mine.iter().map(|f| f.title.as_str()).collect();
        titles.sort_unstable();
        titles.dedup();
        item.warning = titles.join("; ");
        let mut details: Vec<&str> = mine
            .iter()
            .map(|f| f.detail.as_str())
            .filter(|d| !d.is_empty())
            .collect();
        details.sort_unstable();
        details.dedup();
        item.detail = details.join("; ");
        let mut peers: Vec<String> = Vec::new();
        for f in &mine {
            for peer in &f.peers {
                if !peer.is_empty() && !peers.contains(peer) {
                    peers.push(peer.clone());
                }
            }
        }
        peers.sort();
        peers.dedup();
        item.peers = peers;
        item.warning_tone = if mine.is_empty() {
            String::new()
        } else if mine.iter().any(|f| f.tone == "red") {
            "red".into()
        } else {
            "amber".into()
        };
    }
}

fn health_flags(health: &Value) -> Vec<ModFlag> {
    let mut flags = Vec::new();
    for finding in health["findings"].as_array().into_iter().flatten() {
        let title = str_at(finding, "title");
        let detail = str_at(finding, "detail");
        let tone = if str_at(finding, "severity") == "red" {
            "red"
        } else {
            "amber"
        };
        let involved: Vec<&Value> = finding["mods_involved"]
            .as_array()
            .into_iter()
            .flatten()
            .collect();
        for (idx, m) in involved.iter().enumerate() {
            let file = str_at(m, "path");
            if !file.is_empty() {
                let mut peers = Vec::new();
                for (other_idx, other) in involved.iter().enumerate() {
                    if other_idx == idx || str_at(other, "path") == file {
                        continue;
                    }
                    let peer_title = str_at(other, "title");
                    if !peer_title.is_empty() && !peers.contains(&peer_title) {
                        peers.push(peer_title);
                    }
                }
                flags.push(ModFlag {
                    file,
                    title: title.clone(),
                    detail: detail.clone(),
                    peers,
                    tone: tone.into(),
                });
            }
        }
    }
    flags
}

fn rows(value: Option<&Value>) -> Vec<ContentItem> {
    let mut result = value
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|row| ContentItem {
            id: str_at(row, "id"),
            file: str_at(row, "path").if_empty_else(str_at(row, "file")),
            name: str_at(row, "title").if_empty_else(str_at(row, "name")),
            version: str_at(row, "version"),
            game_version: str_at(row, "mc_version"),
            enabled: row.get("enabled").and_then(Value::as_bool).unwrap_or(false)
                || row.get("active").and_then(Value::as_bool).unwrap_or(false),
            icon: str_at(row, "icon"),
            icon_path: str_at(row, "icon_path"),
            source: str_at(row, "source"),
            project_id: str_at(row, "project_id"),
            version_id: str_at(row, "version_id"),
            warning: String::new(),
            warning_tone: String::new(),
            detail: String::new(),
            peers: Vec::new(),
        })
        .collect::<Vec<_>>();
    result.sort_by_key(|row| row.name.to_lowercase());
    result
}

trait EmptyFallback {
    fn if_empty_else(self, other: String) -> String;
}

impl EmptyFallback for String {
    fn if_empty_else(self, other: String) -> String {
        if self.is_empty() {
            other
        } else {
            self
        }
    }
}

fn health_finding_id(health: &Value) -> String {
    health["findings"]
        .as_array()
        .and_then(|f| f.first())
        .map(|f| str_at(f, "id"))
        .unwrap_or_default()
}

fn health_title(health: &Value) -> String {
    if health.is_null() {
        return "Health unavailable".into();
    }
    let findings = health.get("findings").and_then(Value::as_array);
    let count = findings.map_or(0, Vec::len);
    let counts = &health["summary"]["counts"];
    let red = counts["red"].as_u64().unwrap_or(0);
    let amber = counts["amber"].as_u64().unwrap_or(0);
    let blue = counts["blue"].as_u64().unwrap_or(0);
    if count == 0 {
        "All good".into()
    } else if red > 0 {
        format!("{red} error{}", if red == 1 { "" } else { "s" })
    } else if amber > 0 && amber == 1 {
        "1 warning".into()
    } else if amber > 1 {
        format!("{amber} warnings")
    } else if blue > 0 && blue == 1 {
        "1 notice".into()
    } else if blue > 1 {
        format!("{blue} notices")
    } else {
        format!("{count} findings")
    }
}

fn health_detail(health: &Value) -> String {
    if health.is_null() {
        return "The health check could not be loaded.".into();
    }
    if health["findings"].as_array().is_some_and(Vec::is_empty) {
        return "No issues found in the last check.".into();
    }
    health
        .get("findings")
        .and_then(Value::as_array)
        .and_then(|rows| rows.first())
        .and_then(|row| {
            row.get("detail")
                .or_else(|| row.get("message"))
                .or_else(|| row.get("title"))
        })
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

fn health_tone(health: &Value) -> String {
    if health.is_null() {
        "warning".into()
    } else if health["summary"]["counts"]["red"].as_u64().unwrap_or(0) > 0 {
        "error".into()
    } else if health["summary"]["counts"]["amber"].as_u64().unwrap_or(0) > 0 {
        "warning".into()
    } else {
        "good".into()
    }
}

pub fn format_duration(seconds: f64) -> String {
    let minutes = (seconds.max(0.0) / 60.0).floor() as u64;
    let hours = minutes / 60;
    let remain = minutes % 60;
    if hours > 0 {
        format!("{hours}h {remain:02}m")
    } else {
        format!("{remain}m")
    }
}

pub fn relative_time(timestamp: Option<f64>) -> String {
    let Some(timestamp) = timestamp.filter(|v| *v > 0.0) else {
        return String::new();
    };
    vx_ui_core::age::relative_age((now_epoch() - timestamp).max(0.0) as u64)
}

/// Display name for a raw loader, build profile or instance type id: "horizon" becomes "Horizon".
pub fn display_label(raw: &str) -> String {
    let raw = raw.trim();
    match raw.to_ascii_lowercase().as_str() {
        "" => String::new(),
        "neoforge" => "NeoForge".into(),
        _ => {
            let mut chars = raw.chars();
            match chars.next() {
                Some(first) => first
                    .to_uppercase()
                    .chain(chars.flat_map(|c| c.to_lowercase()))
                    .collect(),
                None => String::new(),
            }
        }
    }
}

fn now_epoch() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn display_labels_capitalise_raw_ids() {
        assert_eq!(display_label("horizon"), "Horizon");
        assert_eq!(display_label("performance"), "Performance");
        assert_eq!(display_label("neoforge"), "NeoForge");
        assert_eq!(display_label(""), "");
    }

    #[test]
    fn health_detail_says_so_when_nothing_is_found() {
        let clean =
            json!({"findings": [], "summary": {"counts": {"red": 0, "amber": 0, "blue": 0}}});
        assert_eq!(health_detail(&clean), "No issues found in the last check.");
    }

    #[test]
    fn duration_and_relative_time_are_human_readable() {
        assert_eq!(
            relative_time(Some(now_epoch() - 86_400.0 - 600.0)),
            "Yesterday"
        );
        assert_eq!(
            relative_time(Some(now_epoch() - 3.0 * 86_400.0)),
            "3 days ago"
        );
        assert_eq!(format_duration(84.0 * 3600.0 + 12.0 * 60.0), "84h 12m");
        assert_eq!(relative_time(None), "");
        assert_eq!(relative_time(Some(now_epoch() - 12.0 * 60.0)), "12 min ago");
    }

    #[test]
    fn content_rows_sort_without_losing_backend_enabled_state() {
        let value = json!({"mods": [
            {"title":"Zulu","path":"z.jar","enabled":false},
            {"title":"Alpha","path":"a.jar","enabled":true}
        ]});
        let result = rows(value.get("mods"));
        assert_eq!(result[0].name, "Alpha");
        assert!(result[0].enabled);
        assert_eq!(result[1].file, "z.jar");
    }

    #[test]
    fn horizon_rows_map_their_cached_picture_into_icon_path() {
        let horizon = json!({"mods": [
            {"name":"Jade","file":"mods-content/jade.hmod","icon":"https://horizon-rust.github.io/x.png",
             "icon_path":"/cache/modicons/abc.png","enabled":true},
            {"name":"Bare","file":"mods-native/bare.hnmod","icon":"","icon_path":""}
        ]});
        let mut instance = json!({"id":"h1","name":"H","type":"horizon"});
        instance["loader"] = json!("fabric");
        let model = InstanceViewModel::from_backend(
            &instance,
            &Value::Null,
            &json!({}),
            &horizon,
            &Value::Null,
        )
        .unwrap();
        let jade = model.mods.iter().find(|m| m.name == "Jade").unwrap();
        assert_eq!(jade.icon_path, "/cache/modicons/abc.png");
        assert_eq!(jade.file, "mods-content/jade.hmod");
        let bare = model.mods.iter().find(|m| m.name == "Bare").unwrap();
        assert!(bare.icon_path.is_empty());
    }

    #[test]
    fn if_empty_else_prefers_the_first_non_empty_value() {
        assert_eq!("a".to_string().if_empty_else("b".into()), "a");
        assert_eq!(String::new().if_empty_else("b".into()), "b");
    }

    #[test]
    fn horizon_mod_list_leaves_out_shader_packs_and_modpacks() {
        let horizon = json!({"mods": [
            {"name":"Jade","file":"mods-content/jade.hmod","kind":"content"},
            {"name":"Bridge","file":"mods-native/bridge.hnmod","kind":"native"},
            {"name":"Bliss","file":"shaderpacks/bliss.hshader","kind":"shader"},
            {"name":"Starter","file":"horizon-packs/starter.hpack","kind":"pack"}
        ]});
        let mut instance = json!({"id":"h1","name":"H","type":"horizon"});
        instance["loader"] = json!("fabric");
        let model = InstanceViewModel::from_backend(
            &instance,
            &Value::Null,
            &json!({}),
            &horizon,
            &Value::Null,
        )
        .unwrap();
        let names: Vec<&str> = model.mods.iter().map(|m| m.name.as_str()).collect();
        assert_eq!(names, ["Bridge", "Jade"]);
    }

    #[test]
    fn health_flags_mark_only_the_mods_an_active_finding_names() {
        let reason = "Every native mod must pin the same Horizon commit: bridgingmod (1111111); chop (2222222).";
        let health = json!({"findings": [
            {"title": "These native mods cannot build together", "detail": reason, "severity": "red",
             "mods_involved": [{"path": "mods-native/bridgingmod.hnmod", "title": "bridgingmod"},
                               {"path": "mods-native/chop.hnmod", "title": "chop"}]},
            {"title": "Old note", "detail": "Unrelated jar note", "severity": "amber",
             "mods_involved": [{"path": "mods/chop.jar", "title": "chop"}]}
        ]});
        let flags = Health::from_backend(&health).flags;
        let mut model = InstanceViewModel {
            mods: vec![
                ContentItem {
                    name: "bridgingmod".into(),
                    file: "mods-native/bridgingmod.hnmod".into(),
                    ..Default::default()
                },
                ContentItem {
                    name: "chop".into(),
                    file: "mods-native/chop.hnmod".into(),
                    ..Default::default()
                },
                ContentItem {
                    name: "freecam".into(),
                    file: "mods-native/freecam.hnmod".into(),
                    ..Default::default()
                },
            ],
            ..Default::default()
        };
        model.apply_health(&Health {
            flags,
            ..Health::pending()
        });
        let bridge = &model.mods[0];
        assert_eq!(bridge.warning, "These native mods cannot build together");
        assert_eq!(bridge.warning_tone, "red");
        assert_eq!(bridge.detail, reason);
        assert_eq!(bridge.peers, vec!["chop".to_string()]);
        let chop = &model.mods[1];
        assert_eq!(chop.warning_tone, "red");
        assert_eq!(chop.detail, reason);
        assert_eq!(chop.peers, vec!["bridgingmod".to_string()]);
        assert!(
            model.mods[2].warning.is_empty()
                && model.mods[2].warning_tone.is_empty()
                && model.mods[2].detail.is_empty()
                && model.mods[2].peers.is_empty()
        );
        model.apply_health(&Health::pending());
        assert!(model.mods[0].warning.is_empty());
        assert!(model.mods[0].detail.is_empty());
        assert!(model.mods[0].peers.is_empty());
    }

    #[test]
    fn health_title_and_tone_follow_the_worst_count() {
        assert_eq!(health_title(&Value::Null), "Health unavailable");
        assert_eq!(health_tone(&Value::Null), "warning");
        let clean =
            json!({"findings": [], "summary": {"counts": {"red": 0, "amber": 0, "blue": 0}}});
        assert_eq!(health_title(&clean), "All good");
        assert_eq!(health_tone(&clean), "good");
        let red = json!({"findings": [{"detail": "x"}], "summary": {"counts": {"red": 2, "amber": 1, "blue": 0}}});
        assert_eq!(health_title(&red), "2 errors");
        assert_eq!(health_tone(&red), "error");
        let amber = json!({"findings": [{"detail": "x"}], "summary": {"counts": {"red": 0, "amber": 1, "blue": 0}}});
        assert_eq!(health_title(&amber), "1 warning");
        assert_eq!(health_tone(&amber), "warning");
    }
}
