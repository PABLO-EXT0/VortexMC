//! pages/trash.js, trash/items.js, trash/worlds.js, trash/world_restore.js: two tabs. All items (mods, packs, screenshots,
//! instances: the M16b trash) and Worlds (the P10 world trash, its own retention and countdowns). Restore never overwrites
//! without asking; deleting a world for good asks to type its name (the gate is checked here, not only in the view).

use super::port::*;
use crate::bridge::ApiError;
use crate::i18n::{t, t_count, t_with};
use crate::kit::format::{format_bytes, time_ago};
use crate::kit::world_row::time_left;
use serde_json::{json, Value};
use std::collections::BTreeSet;

pub const SOON_DAYS: i64 = 2;
pub const SOON_SECONDS: f64 = 86_400.0;
pub const TICK_MS: u64 = 60_000;
/// The two backend events that reload the lists.
pub const EVENTS: [&str; 2] = ["trash", "world_trash"];

/// Reload on `trash` / `world_trash` (the pages call this once; keep the subscriptions while the app lives).
pub fn subscribe(
    bridge: &crate::bridge::Bridge,
    changed: std::sync::Arc<dyn Fn() + Send + Sync>,
) -> Vec<vx_core::events::Subscription> {
    EVENTS
        .iter()
        .map(|e| {
            let f = changed.clone();
            bridge.on(e, move |_| f())
        })
        .collect()
}

/// The tab a link asks for (`#/trash?tab=worlds`); anything else is the first.
pub fn tab_from(query_tab: Option<&str>) -> &'static str {
    if query_tab == Some("worlds") {
        "worlds"
    } else {
        "items"
    }
}
/// The hash the tab change writes (`history.replaceState`).
pub fn tab_hash(id: &str) -> String {
    if id == "items" {
        "#/trash".into()
    } else {
        format!("#/trash?tab={id}")
    }
}

pub fn kind_label(kind: &str) -> String {
    match kind {
        "mod" => t("trash.mod"),
        "pack" => t("trash.pack"),
        "screenshot" => t("trash.screenshot"),
        "world" => t("common.world"),
        "instance" => t("common.instance"),
        _ => t("trash.file"),
    }
}

pub fn days_left(expires_at: i64, now: i64) -> i64 {
    ((expires_at - now) as f64 / 86_400.0).ceil().max(0.0) as i64
}

// ---- All items ----

#[derive(Debug, Clone, PartialEq)]
pub struct ItemRow {
    pub id: String,
    pub label: String,
    pub kind: String,
    pub original: String,
    pub line: String,
    pub soon: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ItemsView {
    Empty {
        title: String,
        body: String,
    },
    List {
        summary: String,
        /// 0..1
        used: f64,
        /// (id, label, pressed)
        chips: Vec<(String, String, bool)>,
        rows: Vec<ItemRow>,
        none: Option<String>,
    },
}

#[derive(Default)]
pub struct ItemsPanel {
    pub data: Option<Value>,
    pub kind: String,
    pub query: String,
}

impl ItemsPanel {
    pub fn load(&mut self, api: &dyn Api) -> Result<(), ApiError> {
        self.data = Some(api.call("list_trash", vec![])?);
        Ok(())
    }
    pub fn set_query(&mut self, q: &str) {
        self.query = q.trim().to_lowercase();
    }
    pub fn empty_enabled(&self) -> bool {
        self.data
            .as_ref()
            .is_some_and(|d| !arr(d, "items").is_empty())
    }

    pub fn view(&mut self, now: i64, offset: i64) -> Option<ItemsView> {
        let data = self.data.as_ref()?;
        let items = arr(data, "items");
        let stats = &data["stats"];
        if items.is_empty() {
            return Some(ItemsView::Empty {
                title: t("trash.the_trash_is_empty"),
                body: t("trash.mods_screenshots_worlds_and_instances_you"),
            });
        }
        let mut kinds: Vec<&str> = vec![];
        for i in items {
            if !kinds.contains(&s(i, "kind")) {
                kinds.push(s(i, "kind"));
            }
        }
        if !self.kind.is_empty() && !kinds.contains(&self.kind.as_str()) {
            self.kind.clear();
        }
        let mut chips = vec![(String::new(), t("trash.everything"), self.kind.is_empty())];
        chips.extend(
            kinds
                .iter()
                .map(|k| (k.to_string(), kind_label(k), self.kind == *k)),
        );
        let rows: Vec<ItemRow> = items
            .iter()
            .filter(|i| {
                (self.kind.is_empty() || s(i, "kind") == self.kind)
                    && (self.query.is_empty()
                        || format!("{} {}", s(i, "label"), s(i, "original"))
                            .to_lowercase()
                            .contains(&self.query))
            })
            .map(|i| {
                let days = days_left(i["expires_at"].as_i64().unwrap_or(0), now);
                ItemRow {
                    id: s(i, "id").into(),
                    label: s(i, "label").into(),
                    kind: kind_label(s(i, "kind")),
                    original: s(i, "original").into(),
                    line: t_count(
                        "trash.row",
                        days,
                        &[
                            (
                                "size",
                                &format_bytes(i["size"].as_f64().unwrap_or(0.0), true),
                            ),
                            (
                                "ago",
                                &time_ago(i["trashed_at"].as_i64().unwrap_or(0), now, offset),
                            ),
                        ],
                    ),
                    soon: days <= SOON_DAYS,
                }
            })
            .collect();
        let max = stats["max_bytes"].as_f64().unwrap_or(0.0);
        Some(ItemsView::List {
            summary: t_count(
                "trash.summary",
                items.len() as i64,
                &[
                    (
                        "size",
                        &format_bytes(stats["size"].as_f64().unwrap_or(0.0), true),
                    ),
                    ("max", &format_bytes(max, true)),
                    (
                        "days",
                        &stats["keep_days"].as_i64().unwrap_or(0).to_string(),
                    ),
                ],
            ),
            used: if max > 0.0 {
                stats["size"].as_f64().unwrap_or(0.0) / max
            } else {
                0.0
            },
            chips,
            none: rows.is_empty().then(|| t("trash.nothing_matches")),
            rows,
        })
    }

    /// Restore never overwrites: a taken name asks for a copy instead. Reloads unless the failure was something else.
    pub fn restore(&mut self, api: &dyn Api, ui: &dyn Ui, item: &Value) {
        let id = json!(s(item, "id"));
        match api.call("restore_trash", vec![id.clone(), json!("ask")]) {
            Ok(r) => ui.toast(
                ToastKind::Success,
                &t_with("trash.restored_name", &[("name", s(&r, "name"))]),
            ),
            Err(e) if e.code != "trash_conflict" => {
                ui.toast(ToastKind::Error, &e.message);
                return;
            }
            Err(e) => {
                if !confirm(
                    ui,
                    &t("trash.already_exists"),
                    &t_with(
                        "trash.message_it_will_be_restored_as",
                        &[("message", &e.message), ("label", s(item, "label"))],
                    ),
                    &t("trash.restore_as_copy"),
                    false,
                ) {
                    return;
                }
                match api.call("restore_trash", vec![id, json!("copy")]) {
                    Ok(r) => ui.toast(
                        ToastKind::Success,
                        &t_with("trash.restored_as_name", &[("name", s(&r, "name"))]),
                    ),
                    Err(e) => ui.toast(ToastKind::Error, &e.message),
                }
            }
        }
        self.reload(api, ui);
    }

    pub fn purge(&mut self, api: &dyn Api, ui: &dyn Ui, item: &Value) {
        if !confirm(
            ui,
            &t_with(
                "trash.delete_label_for_good",
                &[("label", s(item, "label"))],
            ),
            &t_with(
                "trash.bytes_will_be_removed_from_this",
                &[(
                    "bytes",
                    &format_bytes(item["size"].as_f64().unwrap_or(0.0), true),
                )],
            ),
            &t("trash.delete_for_good"),
            true,
        ) {
            return;
        }
        if let Err(e) = api.call("purge_trash", vec![json!(s(item, "id"))]) {
            ui.toast(ToastKind::Error, &e.message);
        }
        self.reload(api, ui);
    }

    pub fn empty_all(&mut self, api: &dyn Api, ui: &dyn Ui) {
        let Some(d) = &self.data else { return };
        let (n, size) = (
            arr(d, "items").len() as i64,
            format_bytes(d["stats"]["size"].as_f64().unwrap_or(0.0), true),
        );
        if !confirm(
            ui,
            &t("trash.empty_the_trash"),
            &t_count("trash.confirm_empty", n, &[("size", &size)]),
            &t("trash.empty_trash"),
            true,
        ) {
            return;
        }
        match api.call("empty_trash", vec![]) {
            Ok(n) => ui.toast(
                ToastKind::Info,
                &t_count("trash.removed", n.as_i64().unwrap_or(0), &[]),
            ),
            Err(e) => ui.toast(ToastKind::Error, &e.message),
        }
        self.reload(api, ui);
    }

    fn reload(&mut self, api: &dyn Api, ui: &dyn Ui) {
        if let Err(e) = self.load(api) {
            ui.toast(ToastKind::Error, &e.message);
        }
    }
}

// ---- Worlds ----

/// `confirmTyped`: the button wakes only when the text equals the word. Checked here as well as in the view.
pub fn confirm_typed(
    ui: &dyn Ui,
    title: String,
    body: String,
    word: &str,
    confirm_label: String,
) -> bool {
    let r = ui.ask(Ask {
        title,
        blocks: vec![
            Block::Text {
                text: body,
                dim: true,
                warn: false,
            },
            Block::TypeToConfirm {
                label: t_with("world_trash.type_to_confirm", &[("word", word)]),
                word: word.into(),
            },
        ],
        buttons: vec![Button::new("confirm", confirm_label, ButtonKind::Danger)],
        has_confirm: true,
    });
    r.pressed("confirm") && r.text.trim() == word
}

/// Restoring a world: asks only when it must (the instance is gone: pick another; the name is taken: rename or replace;
/// the replaced world goes to the world trash, so nothing is lost either way). Returns true when the world is back.
pub fn restore_flow(api: &dyn Api, ui: &dyn Ui, item: &Value) -> bool {
    let (mut target, mut mode) = (String::new(), "ask".to_string());
    for _ in 0..3 {
        match api.call(
            "restore_world_trash",
            vec![json!(s(item, "id")), json!(target), json!(mode)],
        ) {
            Ok(r) => {
                ui.toast(
                    ToastKind::Success,
                    &if r["renamed"] == json!(true) {
                        t_with("world_trash.restored_as", &[("name", s(&r, "name"))])
                    } else {
                        t_with("world_trash.restored", &[("title", s(item, "world_name"))])
                    },
                );
                return true;
            }
            Err(e) if e.code == "world_trash_no_instance" => match pick_instance(api, ui, item) {
                Some(id) => target = id,
                None => return false,
            },
            Err(e) if e.code == "world_conflict" => {
                let name = e
                    .details
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or(s(item, "folder"))
                    .to_string();
                let r = ui.ask(Ask {
                    title: t("world_trash.name_taken_title"),
                    blocks: vec![Block::Text {
                        text: t_with("world_trash.name_taken_body", &[("name", &name)]),
                        dim: true,
                        warn: false,
                    }],
                    buttons: vec![
                        Button::new("replace", t("transfer.replace"), ButtonKind::Danger),
                        Button::new("rename", t("world_trash.keep_both"), ButtonKind::Primary),
                    ],
                    has_confirm: true,
                });
                match r.button.as_deref() {
                    Some(m @ ("replace" | "rename")) => mode = m.into(),
                    _ => return false,
                }
            }
            Err(e) => {
                ui.toast(ToastKind::Error, &e.message);
                return false;
            }
        }
    }
    false
}

fn pick_instance(api: &dyn Api, ui: &dyn Ui, item: &Value) -> Option<String> {
    let list = match api.call("list_instances", vec![]) {
        Ok(l) => l,
        Err(e) => {
            ui.toast(ToastKind::Error, &e.message);
            return None;
        }
    };
    let insts = arr(&list, "instances");
    if insts.is_empty() {
        ui.toast(
            ToastKind::Error,
            &t("world_trash.no_instance_to_restore_into"),
        );
        return None;
    }
    let r = ui.ask(Ask {
        title: t_with(
            "world_trash.instance_gone_title",
            &[("title", s(item, "world_name"))],
        ),
        blocks: vec![
            Block::Text {
                text: t("world_trash.instance_gone_body"),
                dim: true,
                warn: false,
            },
            Block::Select {
                label: t("world_trash.restore_into"),
                options: insts.iter().map(|i| s(i, "name").to_string()).collect(),
            },
        ],
        buttons: vec![Button::new(
            "confirm",
            t("common.restore"),
            ButtonKind::Primary,
        )],
        has_confirm: true,
    });
    r.pressed("confirm")
        .then(|| s(&insts[r.selected.min(insts.len() - 1)], "id").to_string())
}

#[derive(Debug, Clone, PartialEq)]
pub struct WorldRow {
    pub id: String,
    pub title: String,
    pub meta: String,
    pub left: String,
    pub soon: bool,
    /// "replace" | "move" | ""
    pub reason: String,
    pub selected: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum WorldsView {
    Empty {
        title: String,
        body: String,
    },
    List {
        summary: String,
        used: f64,
        over: Option<(String, String, String)>,
        rows: Vec<WorldRow>,
        /// "N selected" when something is picked.
        selected: Option<String>,
    },
}

#[derive(Default)]
pub struct WorldsPanel {
    pub data: Option<Value>,
    pub picked: BTreeSet<String>,
}

impl WorldsPanel {
    pub fn load(&mut self, api: &dyn Api) -> Result<(), ApiError> {
        let d = api.call("list_world_trash", vec![])?;
        let ids: Vec<String> = arr(&d, "items")
            .iter()
            .map(|i| s(i, "id").to_string())
            .collect();
        self.picked.retain(|p| ids.contains(p));
        self.data = Some(d);
        Ok(())
    }
    fn reload(&mut self, api: &dyn Api, ui: &dyn Ui) {
        if let Err(e) = self.load(api) {
            ui.toast(ToastKind::Error, &e.message);
        }
    }
    pub fn pick(&mut self, id: &str, on: bool) {
        if on {
            self.picked.insert(id.into());
        } else {
            self.picked.remove(id);
        }
    }
    pub fn clear_selection(&mut self) {
        self.picked.clear();
    }
    pub fn empty_enabled(&self) -> bool {
        self.data
            .as_ref()
            .is_some_and(|d| !arr(d, "items").is_empty())
    }
    /// A minute passed: every countdown moves (the text swaps once a minute; nothing else moves).
    pub fn tick(&mut self) {
        if let Some(Value::Array(items)) = self.data.as_mut().and_then(|d| d.get_mut("items")) {
            for i in items {
                let left =
                    (i["seconds_left"].as_f64().unwrap_or(0.0) - TICK_MS as f64 / 1000.0).max(0.0);
                i["seconds_left"] = json!(left);
            }
        }
    }
    fn chosen(&self) -> Vec<Value> {
        self.data.as_ref().map_or(vec![], |d| {
            arr(d, "items")
                .iter()
                .filter(|i| self.picked.contains(s(i, "id")))
                .cloned()
                .collect()
        })
    }

    pub fn view(&self, now: i64, offset: i64) -> Option<WorldsView> {
        let d = self.data.as_ref()?;
        let (items, stats) = (arr(d, "items"), &d["stats"]);
        if items.is_empty() {
            return Some(WorldsView::Empty {
                title: t("world_trash.empty_title"),
                body: t_count(
                    "world_trash.empty_body",
                    stats["keep_days"].as_i64().unwrap_or(0),
                    &[],
                ),
            });
        }
        let max = stats["max_bytes"].as_f64().unwrap_or(0.0);
        let size = stats["size"].as_f64().unwrap_or(0.0);
        let over_by = stats["over_by"].as_f64().unwrap_or(0.0);
        Some(WorldsView::List {
            summary: t_count(
                "world_trash.summary",
                items.len() as i64,
                &[
                    ("size", &format_bytes(size, true)),
                    ("max", &format_bytes(max, true)),
                    (
                        "days",
                        &stats["keep_days"].as_i64().unwrap_or(0).to_string(),
                    ),
                ],
            ),
            used: if max > 0.0 {
                (size / max).min(1.0)
            } else {
                0.0
            },
            over: (over_by > 0.0).then(|| {
                (
                    t("world_trash.over_title"),
                    t_with(
                        "world_trash.over_body",
                        &[("size", &format_bytes(over_by, true))],
                    ),
                    t_count("world_trash.free_up", arr(stats, "early").len() as i64, &[]),
                )
            }),
            rows: items
                .iter()
                .map(|i| {
                    let origin = if i["instance_exists"] == json!(true) {
                        t_with("world_trash.from_name", &[("name", s(i, "instance_name"))])
                    } else {
                        let n = if s(i, "instance_name").is_empty() {
                            t("world_trash.unknown_instance")
                        } else {
                            s(i, "instance_name").into()
                        };
                        t_with("world_trash.from_gone", &[("name", &n)])
                    };
                    let left = i["seconds_left"].as_f64().unwrap_or(0.0);
                    WorldRow {
                        id: s(i, "id").into(),
                        title: s(i, "world_name").into(),
                        meta: [
                            origin,
                            format_bytes(i["size"].as_f64().unwrap_or(0.0), true),
                            t_with(
                                "world_trash.deleted_ago",
                                &[(
                                    "ago",
                                    &time_ago(i["deleted_at"].as_i64().unwrap_or(0), now, offset),
                                )],
                            ),
                        ]
                        .join(" · "),
                        left: time_left(left),
                        soon: left <= SOON_SECONDS,
                        reason: s(i, "reason").into(),
                        selected: self.picked.contains(s(i, "id")),
                    }
                })
                .collect(),
            selected: (!self.picked.is_empty())
                .then(|| t_count("worlds_move.n_selected", self.picked.len() as i64, &[])),
        })
    }

    pub fn restore(&mut self, api: &dyn Api, ui: &dyn Ui, item: &Value) {
        if restore_flow(api, ui, item) {
            self.picked.remove(s(item, "id"));
            self.reload(api, ui);
        }
    }
    pub fn restore_selected(&mut self, api: &dyn Api, ui: &dyn Ui) {
        for i in self.chosen() {
            self.restore(api, ui, &i);
        }
    }

    /// Delete for good: the name (or the count, for several) must be typed.
    pub fn purge(&mut self, api: &dyn Api, ui: &dyn Ui, chosen: &[Value]) {
        if chosen.is_empty() {
            return;
        }
        let single = chosen.len() == 1;
        let size: f64 = chosen
            .iter()
            .map(|i| i["size"].as_f64().unwrap_or(0.0))
            .sum();
        let word = if single {
            s(&chosen[0], "world_name").to_string()
        } else {
            chosen.len().to_string()
        };
        let title = if single {
            t_with("world_trash.delete_title_for_good", &[("title", &word)])
        } else {
            t_count("world_trash.delete_n_for_good", chosen.len() as i64, &[])
        };
        if !confirm_typed(
            ui,
            title,
            t_with(
                "world_trash.bytes_will_be_removed",
                &[("size", &format_bytes(size, true))],
            ),
            &word,
            t("trash.delete_for_good"),
        ) {
            return;
        }
        let ids: Vec<&str> = chosen.iter().map(|i| s(i, "id")).collect();
        match api.call("purge_world_trash", vec![json!(ids)]) {
            Ok(_) => {
                for i in &ids {
                    self.picked.remove(*i);
                }
                ui.toast(
                    ToastKind::Info,
                    &t_count("world_trash.deleted_n", chosen.len() as i64, &[]),
                );
            }
            Err(e) => ui.toast(ToastKind::Error, &e.message),
        }
        self.reload(api, ui);
    }
    pub fn purge_selected(&mut self, api: &dyn Api, ui: &dyn Ui) {
        let c = self.chosen();
        self.purge(api, ui, &c);
    }

    pub fn empty_all(&mut self, api: &dyn Api, ui: &dyn Ui) {
        let Some(d) = &self.data else { return };
        let items = arr(d, "items");
        if items.is_empty() {
            return;
        }
        if !confirm(
            ui,
            &t("world_trash.empty_q"),
            &t_count(
                "world_trash.confirm_empty",
                items.len() as i64,
                &[(
                    "size",
                    &format_bytes(d["stats"]["size"].as_f64().unwrap_or(0.0), true),
                )],
            ),
            &t("world_trash.empty"),
            true,
        ) {
            return;
        }
        match api.call("empty_world_trash", vec![]) {
            Ok(n) => ui.toast(
                ToastKind::Info,
                &t_count("world_trash.deleted_n", n.as_i64().unwrap_or(0), &[]),
            ),
            Err(e) => ui.toast(ToastKind::Error, &e.message),
        }
        self.picked.clear();
        self.reload(api, ui);
    }

    /// The over-limit banner's "Free up": delete the worlds the backend says would leave first.
    pub fn free_up(&mut self, api: &dyn Api, ui: &dyn Ui) {
        let Some(d) = &self.data else { return };
        let early: Vec<&str> = arr(&d["stats"], "early")
            .iter()
            .filter_map(Value::as_str)
            .collect();
        let chosen: Vec<Value> = arr(d, "items")
            .iter()
            .filter(|i| early.contains(&s(i, "id")))
            .cloned()
            .collect();
        if !chosen.is_empty() {
            self.purge(api, ui, &chosen);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pages::port::testkit::*;
    use std::sync::Arc;

    fn setup() -> (FakeApi, FakeUi) {
        crate::i18n::set_locale("en");
        (FakeApi::new(), FakeUi::default())
    }
    fn item(id: &str, kind: &str, expires: i64) -> Value {
        json!({"id":id,"label":format!("L{id}"),"kind":kind,"original":format!("/x/{id}"),"size":2048,"trashed_at":1000,"expires_at":expires})
    }
    fn trash_data() -> Value {
        json!({"items":[item("a","mod",1000+86400*10),item("b","pack",1000+86400),item("c","instance",1000+86400*3)],"stats":{"size":6144,"max_bytes":12288,"keep_days":7}})
    }

    #[test]
    fn tabs_and_hash() {
        assert_eq!(
            (
                tab_from(Some("worlds")),
                tab_from(Some("x")),
                tab_from(None)
            ),
            ("worlds", "items", "items")
        );
        assert_eq!(
            (tab_hash("items").as_str(), tab_hash("worlds").as_str()),
            ("#/trash", "#/trash?tab=worlds")
        );
        assert_eq!(days_left(1000 + 86400 + 1, 1000), 2);
        assert_eq!(days_left(0, 1000), 0);
    }

    #[test]
    fn items_view_filters_and_flags_leaving_soon() {
        let (api, _) = setup();
        api.ok("list_trash", trash_data());
        let mut p = ItemsPanel::default();
        p.load(&api).unwrap();
        let ItemsView::List {
            rows,
            chips,
            used,
            none,
            ..
        } = p.view(1000, 0).unwrap()
        else {
            panic!()
        };
        assert_eq!(rows.len(), 3);
        assert_eq!(
            rows.iter().map(|r| r.soon).collect::<Vec<_>>(),
            [false, true, false]
        );
        assert_eq!(chips.len(), 4);
        assert!((used - 0.5).abs() < 1e-9 && none.is_none());
        p.kind = "pack".into();
        p.set_query("  LB ");
        let ItemsView::List { rows, .. } = p.view(1000, 0).unwrap() else {
            panic!()
        };
        assert_eq!(rows.len(), 1);
        p.set_query("zzz");
        let ItemsView::List { none, .. } = p.view(1000, 0).unwrap() else {
            panic!()
        };
        assert!(none.is_some());
        p.kind = "gone".into();
        p.set_query("");
        p.view(1000, 0);
        assert_eq!(
            p.kind, "",
            "a filter for a kind that left the trash is dropped"
        );
        let api = FakeApi::new();
        api.ok("list_trash", json!({"items":[],"stats":{}}));
        p.load(&api).unwrap();
        assert!(matches!(p.view(0, 0), Some(ItemsView::Empty { .. })) && !p.empty_enabled());
    }

    #[test]
    fn restore_never_overwrites_and_asks_for_a_copy() {
        let (api, ui) = setup();
        api.ok("list_trash", trash_data());
        api.on(
            "restore_trash",
            Err(err("trash_conflict", "A mod with that name exists.")),
        );
        api.on(
            "restore_trash",
            Err(err("trash_conflict", "A mod with that name exists.")),
        );
        api.ok("restore_trash", json!({"name":"x (copy)"}));
        let mut p = ItemsPanel::default();
        p.restore(&api, &ui, &item("a", "mod", 0));
        assert!(
            ui.asked.lock().unwrap().len() == 1 && api.calls("restore_trash").len() == 1,
            "dismissed: stays asked, nothing more sent"
        );
        ui.press("confirm");
        p.restore(&api, &ui, &item("a", "mod", 0));
        let c = api.calls("restore_trash");
        assert_eq!(
            (c[1].clone(), c[2].clone()),
            (
                vec![json!("a"), json!("ask")],
                vec![json!("a"), json!("copy")]
            )
        );
        assert!(ui.toast_texts()[0].contains("x (copy)"));
        assert_eq!(api.calls("list_trash").len(), 1, "reloaded after the copy");
        let (api, ui) = setup();
        api.on("restore_trash", Err(err("busy", "No.")));
        p.restore(&api, &ui, &item("a", "mod", 0));
        assert_eq!(ui.toast_texts(), ["No."]);
        assert!(api.calls("list_trash").is_empty());
    }

    #[test]
    fn purging_and_emptying_ask_first() {
        let (api, ui) = setup();
        api.ok("list_trash", trash_data());
        api.ok("purge_trash", json!(true));
        api.ok("empty_trash", json!(3));
        let mut p = ItemsPanel::default();
        p.load(&api).unwrap();
        p.purge(&api, &ui, &item("a", "mod", 0));
        assert!(api.calls("purge_trash").is_empty());
        ui.press("confirm");
        p.purge(&api, &ui, &item("a", "mod", 0));
        assert_eq!(api.calls("purge_trash")[0], vec![json!("a")]);
        p.empty_all(&api, &ui);
        assert!(api.calls("empty_trash").is_empty());
        ui.press("confirm");
        p.empty_all(&api, &ui);
        assert_eq!(api.calls("empty_trash").len(), 1);
        assert!(ui.toast_texts().last().unwrap().contains('3'));
        let asked = ui.asked.lock().unwrap();
        assert!(asked
            .iter()
            .all(|a| a.buttons.last().unwrap().kind == ButtonKind::Danger));
    }

    fn world(id: &str, name: &str, secs: f64) -> Value {
        json!({"id":id,"world_name":name,"folder":name,"instance_exists":true,"instance_name":"Alpha","size":4096,"deleted_at":0,"seconds_left":secs,"reason":"delete"})
    }

    #[test]
    fn deleting_a_world_for_good_needs_its_name() {
        let (api, ui) = setup();
        api.ok("list_world_trash", json!({"items":[world("w1","Alpha",90000.0),world("w2","Beta",100.0)],"stats":{"size":1,"max_bytes":10,"keep_days":14,"over_by":0,"early":[]}}));
        api.ok("purge_world_trash", json!(1));
        let mut p = WorldsPanel::default();
        p.load(&api).unwrap();
        p.pick("w1", true);
        ui.typed("confirm", "alpha");
        p.purge_selected(&api, &ui);
        assert!(
            api.calls("purge_world_trash").is_empty(),
            "a wrong word is not a confirmation, whatever button the view sent"
        );
        ui.typed("confirm", " Alpha ");
        p.purge_selected(&api, &ui);
        assert_eq!(api.calls("purge_world_trash")[0], vec![json!(["w1"])]);
        assert!(p.picked.is_empty());
        p.pick("w1", true);
        p.pick("w2", true);
        ui.typed("confirm", "2");
        p.purge_selected(&api, &ui);
        assert_eq!(api.calls("purge_world_trash")[1], vec![json!(["w1", "w2"])]);
        let Block::TypeToConfirm { word, .. } = &ui.asked.lock().unwrap()[2].blocks[1] else {
            panic!()
        };
        assert_eq!(word, "2");
    }

    #[test]
    fn world_view_countdowns_tick_and_soon_marks() {
        let (api, _) = setup();
        api.ok("list_world_trash", json!({"items":[world("w1","Alpha",90000.0),world("w2","Beta",100.0)],"stats":{"size":50,"max_bytes":100,"keep_days":14,"over_by":20,"early":["w2"]}}));
        let mut p = WorldsPanel::default();
        p.load(&api).unwrap();
        let WorldsView::List {
            rows, over, used, ..
        } = p.view(0, 0).unwrap()
        else {
            panic!()
        };
        assert_eq!(
            rows.iter().map(|r| r.soon).collect::<Vec<_>>(),
            [false, true]
        );
        assert!(over.is_some() && (used - 0.5).abs() < 1e-9);
        p.tick();
        let WorldsView::List { rows, .. } = p.view(0, 0).unwrap() else {
            panic!()
        };
        assert_eq!(rows[1].left, time_left(40.0));
        p.tick();
        p.tick();
        let WorldsView::List { rows, .. } = p.view(0, 0).unwrap() else {
            panic!()
        };
        assert_eq!(rows[1].left, time_left(0.0), "never negative");
    }

    #[test]
    fn free_up_purges_exactly_the_early_ones() {
        let (api, ui) = setup();
        api.ok("list_world_trash", json!({"items":[world("w1","Alpha",9e5),world("w2","Beta",100.0)],"stats":{"size":50,"max_bytes":100,"keep_days":14,"over_by":20,"early":["w2"]}}));
        api.ok("purge_world_trash", json!(1));
        let mut p = WorldsPanel::default();
        p.load(&api).unwrap();
        ui.typed("confirm", "Beta");
        p.free_up(&api, &ui);
        assert_eq!(api.calls("purge_world_trash")[0], vec![json!(["w2"])]);
    }

    #[test]
    fn restoring_a_world_asks_only_when_it_must() {
        let (api, ui) = setup();
        let it = world("w1", "Alpha", 1.0);
        api.ok("restore_world_trash", json!({"renamed":false}));
        assert!(restore_flow(&api, &ui, &it));
        assert_eq!(
            api.calls("restore_world_trash")[0],
            vec![json!("w1"), json!(""), json!("ask")]
        );
        assert!(ui.asked.lock().unwrap().is_empty());
        // instance gone, then the name is taken
        let (api, ui) = setup();
        api.on(
            "restore_world_trash",
            Err(err("world_trash_no_instance", "gone")),
        );
        let mut conflict = err("world_conflict", "taken");
        conflict.details = json!({"name":"Alpha (1)"});
        api.on("restore_world_trash", Err(conflict));
        api.ok(
            "restore_world_trash",
            json!({"renamed":true,"name":"Alpha 2"}),
        );
        api.ok(
            "list_instances",
            json!({"instances":[{"id":"i1","name":"One"},{"id":"i2","name":"Two"}]}),
        );
        ui.pick("confirm", 1);
        ui.press("rename");
        assert!(restore_flow(&api, &ui, &it));
        let c = api.calls("restore_world_trash");
        assert_eq!(c[1], vec![json!("w1"), json!("i2"), json!("ask")]);
        assert_eq!(c[2], vec![json!("w1"), json!("i2"), json!("rename")]);
        assert!(ui.toast_texts()[0].contains("Alpha 2"));
        assert!(
            matches!(&ui.asked.lock().unwrap()[1].blocks[0], Block::Text { text, .. } if text.contains("Alpha (1)"))
        );
    }

    #[test]
    fn restoring_a_world_can_be_backed_out_of_or_fail() {
        let (api, ui) = setup();
        let it = world("w1", "Alpha", 1.0);
        api.on("restore_world_trash", Err(err("world_conflict", "taken")));
        assert!(
            !restore_flow(&api, &ui, &it),
            "dismissing the name question stops"
        );
        let (api, ui) = setup();
        api.on(
            "restore_world_trash",
            Err(err("world_trash_no_instance", "gone")),
        );
        api.ok("list_instances", json!({"instances":[]}));
        assert!(!restore_flow(&api, &ui, &it));
        assert_eq!(
            ui.toast_texts(),
            [t("world_trash.no_instance_to_restore_into")]
        );
        let (api, ui) = setup();
        api.on("restore_world_trash", Err(err("io", "disk")));
        assert!(!restore_flow(&api, &ui, &it));
        assert_eq!(ui.toast_texts(), ["disk"]);
    }

    #[test]
    fn trash_events_reload_the_lists() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let bus = Arc::new(vx_core::events::EventBus::default());
        let b = crate::bridge::Bridge::new(
            Arc::new(|_, _| json!({"ok":true,"data":null})),
            bus.clone(),
            vec![],
        );
        let n = Arc::new(AtomicUsize::new(0));
        let n2 = n.clone();
        let _subs = subscribe(
            &b,
            Arc::new(move || {
                n2.fetch_add(1, Ordering::SeqCst);
            }),
        );
        bus.emit("trash", json!({}));
        bus.emit("world_trash", json!({}));
        bus.emit("downloads", json!({}));
        assert_eq!(n.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn emptying_the_world_trash_asks_and_clears_the_selection() {
        let (api, ui) = setup();
        api.ok(
            "list_world_trash",
            json!({"items":[world("w1","A",1.0)],"stats":{"size":1,"max_bytes":10,"keep_days":14}}),
        );
        api.ok("empty_world_trash", json!(1));
        let mut p = WorldsPanel::default();
        p.load(&api).unwrap();
        p.pick("w1", true);
        p.empty_all(&api, &ui);
        assert!(
            api.calls("empty_world_trash").is_empty() && p.picked.len() == 1,
            "dismissed"
        );
        ui.press("confirm");
        p.empty_all(&api, &ui);
        assert_eq!(api.calls("empty_world_trash").len(), 1);
        assert!(p.picked.is_empty());
    }

    #[test]
    fn selection_survives_reloads_only_for_worlds_that_remain() {
        let (api, _) = setup();
        api.ok(
            "list_world_trash",
            json!({"items":[world("w1","A",1.0)],"stats":{"size":1,"max_bytes":10,"keep_days":14}}),
        );
        let mut p = WorldsPanel::default();
        p.pick("w1", true);
        p.pick("gone", true);
        p.load(&api).unwrap();
        assert_eq!(p.picked.len(), 1);
        let WorldsView::List { selected, .. } = p.view(0, 0).unwrap() else {
            panic!()
        };
        assert!(selected.is_some());
        p.clear_selection();
        assert!(p.picked.is_empty());
    }
}
