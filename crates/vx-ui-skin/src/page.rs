//! Skin-page view model, bridge intents, screenshot fixtures, and Slint image adapter.
use crate::{Figure, Texture};
use serde_json::{json, Value};
use vx_ui_bridge::{ApiError, Bridge};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    Catalog,
    Mine,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Category {
    Skins,
    Capes,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Card {
    pub id: String,
    pub name: String,
    pub variant: String,
    pub texture: Option<String>,
    pub saved: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Model {
    pub account_id: Option<String>,
    pub player_name: String,
    pub view: Option<View>,
    pub category: Option<Category>,
    pub source: String,
    pub arm_model: String,
    pub cards: Vec<Card>,
    pub offset: u64,
    pub has_more: bool,
    pub loading: bool,
    pub error: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Intent {
    pub method: &'static str,
    pub args: Vec<Value>,
}

impl Model {
    pub fn new() -> Self {
        Self {
            view: Some(View::Catalog),
            category: Some(Category::Skins),
            source: "laby".into(),
            arm_model: "classic".into(),
            ..Self::default()
        }
    }
    pub fn filter_cards(&self, query: &str) -> Vec<&Card> {
        let q = query.trim().to_lowercase();
        self.cards
            .iter()
            .filter(|c| q.is_empty() || c.name.to_lowercase().contains(&q))
            .collect()
    }
    pub fn set_view(&mut self, view: View) {
        self.view = Some(view);
        self.cards.clear();
        self.offset = 0;
        self.has_more = false;
        self.error = None;
    }
    pub fn set_source(&mut self, source: &str) {
        self.source = if source == "critical" {
            "critical"
        } else {
            "laby"
        }
        .into();
        self.cards.clear();
        self.offset = 0;
    }
    pub fn set_arm_model(&mut self, variant: &str) {
        self.arm_model = if variant == "slim" { "slim" } else { "classic" }.into();
    }
    pub fn catalog_call(&self) -> Intent {
        Intent {
            method: "skin_catalog",
            args: vec![
                json!(self.source),
                json!(self.offset),
                json!(""),
                json!("most_used"),
                json!("all"),
            ],
        }
    }
    pub fn saved_call() -> Intent {
        Intent {
            method: "list_saved_skins",
            args: vec![],
        }
    }
    pub fn profile_call(&self) -> Option<Intent> {
        self.account_id.as_ref().map(|id| Intent {
            method: "get_skin_profile",
            args: vec![json!(id)],
        })
    }
    pub fn apply_skin(&self, card: &Card) -> Option<Intent> {
        Some(Intent {
            method: "skin_texture",
            args: vec![json!(card.texture.as_ref()?), json!("skin")],
        })
    }
    pub fn upload_call(&self, data: &str) -> Option<Intent> {
        Some(Intent {
            method: "upload_skin",
            args: vec![
                json!(self.account_id.as_ref()?),
                json!(data),
                json!(self.arm_model),
            ],
        })
    }
    pub fn variant_call(&self) -> Option<Intent> {
        Some(Intent {
            method: "set_skin_variant",
            args: vec![json!(self.account_id.as_ref()?), json!(self.arm_model)],
        })
    }
    pub fn reset_call(&self) -> Option<Intent> {
        Some(Intent {
            method: "reset_skin",
            args: vec![json!(self.account_id.as_ref()?)],
        })
    }
    pub fn save_call(card: &Card) -> Option<Intent> {
        Some(Intent {
            method: "save_skin",
            args: vec![
                json!(card.name),
                json!(card.texture.as_ref()?),
                json!(card.variant),
            ],
        })
    }
    pub fn delete_call(card: &Card) -> Intent {
        Intent {
            method: "delete_saved_skin",
            args: vec![json!(card.id)],
        }
    }
    pub fn cape_list_call() -> Intent {
        Intent {
            method: "skin_capes",
            args: vec![],
        }
    }
    pub fn cape_texture_call(url: &str) -> Intent {
        Intent {
            method: "skin_texture",
            args: vec![json!(url), json!("cape")],
        }
    }
    pub fn equip_cape_call(&self, cape: Option<&str>, offline: bool) -> Option<Intent> {
        let method = if offline {
            "set_offline_cape"
        } else {
            "set_cape"
        };
        let id = self.account_id.as_ref()?;
        let mut args = vec![json!(id)];
        if let Some(cape) = cape {
            args.push(json!(cape));
        }
        Some(Intent { method, args })
    }
    pub fn accept_catalog(&mut self, value: &Value) {
        if let Some(rows) = value["skins"].as_array() {
            self.cards.extend(rows.iter().map(|v| {
                Card {
                    id: v["id"].as_str().unwrap_or_default().into(),
                    name: v["name"].as_str().unwrap_or_default().into(),
                    variant: if v["slim"].as_bool() == Some(true) {
                        "slim"
                    } else {
                        "classic"
                    }
                    .into(),
                    texture: v["url"].as_str().map(str::to_owned),
                    saved: false,
                }
            }));
        }
        self.offset = value["next_offset"].as_u64().unwrap_or(self.offset);
        self.has_more = value["has_more"].as_bool().unwrap_or(false);
    }
    pub fn accept_saved(&mut self, value: &Value) {
        self.cards = value
            .as_array()
            .into_iter()
            .flatten()
            .map(|v| Card {
                id: v["id"].as_str().unwrap_or_default().into(),
                name: v["name"].as_str().unwrap_or_default().into(),
                variant: v["variant"].as_str().unwrap_or("classic").into(),
                texture: v["data"].as_str().map(str::to_owned),
                saved: true,
            })
            .collect();
    }
    pub fn accept_capes(&mut self, value: &Value) {
        self.cards.clear();
        self.cards.push(Card {
            id: "__no_cape__".into(),
            name: "No cape".into(),
            variant: String::new(),
            texture: None,
            saved: false,
        });
        if let Some(rows) = value.as_array() {
            self.cards.extend(rows.iter().map(|v| Card {
                id: v["id"].as_str().unwrap_or_default().into(),
                name: v["name"].as_str().unwrap_or_default().into(),
                variant: String::new(),
                texture: v["url"].as_str().map(str::to_owned),
                saved: false,
            }));
        }
    }
    pub fn cape_card_call(&self, card: &Card, offline: bool) -> Option<Intent> {
        self.equip_cape_call(
            (card.id != "__no_cape__").then_some(card.id.as_str()),
            offline,
        )
    }
}

/// Dispatch an intent on a bridge worker and return its result on Slint's event loop.
pub fn spawn_intent<T: slint::ComponentHandle + 'static>(
    bridge: &Bridge,
    weak: slint::Weak<T>,
    intent: Intent,
    done: impl FnOnce(T, Result<Value, ApiError>) + Send + 'static,
) {
    bridge.spawn(intent.method, intent.args, move |result| {
        vx_ui_core::upgrade_in_event_loop(weak, move |ui| done(ui, result));
    });
}

/// Bytes formatted for status labels and cape metadata.
pub fn format_bytes(bytes: u64) -> String {
    if bytes >= 1_000_000_000 {
        format!("{:.1} GB", bytes as f64 / 1_000_000_000.0)
    } else if bytes >= 1_000_000 {
        format!("{} MB", bytes / 1_000_000)
    } else if bytes >= 1_000 {
        format!("{} KB", bytes / 1_000)
    } else {
        format!("{bytes} B")
    }
}

const SCREENSHOT_STATES: &[&str] = &[
    "default",
    "empty",
    "loading",
    "error",
    "20-skin-catalog",
    "21-skin-my-skins",
    "22-skin-capes",
];
pub fn screenshot_states() -> &'static [&'static str] {
    SCREENSHOT_STATES
}

/// Deterministic fixtures are exposed only to screenshot harnesses; production starts with no catalog rows.
pub fn screenshot_fixture(state: &str) -> Model {
    let mut m = Model::new();
    m.player_name = "Pablo".into();
    m.account_id = Some("screenshot-account".into());
    let (names, view, category) = match state {
        "21-skin-my-skins" => (
            &["Raven", "Scout", "Frost", "Copper", "Nightfall", "Birch"][..],
            View::Mine,
            Category::Skins,
        ),
        "22-skin-capes" => (
            &[
                "Migrator",
                "Vanilla",
                "Cherry Blossom",
                "MCC 15th Year",
                "TikTok",
                "Twitch",
            ][..],
            View::Catalog,
            Category::Capes,
        ),
        _ => (
            &["Raven", "Scout", "Frost", "Copper", "Nightfall", "Birch"][..],
            View::Catalog,
            Category::Skins,
        ),
    };
    m.view = Some(view);
    m.category = Some(category);
    if state == "empty" {
        m.status_error("No saved skins yet");
        return m;
    }
    if state == "loading" {
        m.loading = true;
        return m;
    }
    if state == "error" {
        m.error = Some("Could not reach the skin catalog".into());
        return m;
    }
    m.cards = names
        .iter()
        .enumerate()
        .map(|(i, n)| Card {
            id: format!("fixture-{i}"),
            name: (*n).into(),
            variant: "classic".into(),
            texture: None,
            saved: view == View::Mine,
        })
        .collect();
    m
}
impl Model {
    fn status_error(&mut self, message: &str) {
        self.error = Some(message.into());
    }
}

/// A persistent CPU figure; callers tick at the renderer's idle cadence and copy rendered RGBA into a Slint image.
pub struct IdlePreview {
    figure: Figure,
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
        let mut figure = Figure::new(
            width, height, dpr, skin, slim, accent, cape, -0.6, 0.78, 0.0,
        );
        figure.set_still(false);
        Self { figure }
    }
    pub fn tick(&mut self, now_ms: f64) -> bool {
        self.figure.tick(now_ms)
    }
    pub fn turn_quarter(&mut self, now_ms: f64, direction: f64) {
        self.figure
            .turn(now_ms, direction * std::f64::consts::FRAC_PI_2);
    }
    pub fn set_active(&mut self, now_ms: f64, active: bool) {
        self.figure.set_active(now_ms, active);
    }
    pub fn render(&mut self, now_ms: f64) -> slint::Image {
        let (rgba, w, h) = self.figure.render(now_ms);
        slint::Image::from_rgba8(slint::SharedPixelBuffer::clone_from_slice(
            rgba, w as u32, h as u32,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn filtering_is_trimmed_case_insensitive_and_keeps_source_order() {
        let mut m = screenshot_fixture("20-skin-catalog");
        assert_eq!(
            m.filter_cards("  frOst ")
                .iter()
                .map(|c| c.name.as_str())
                .collect::<Vec<_>>(),
            vec!["Frost"]
        );
        assert_eq!(m.filter_cards("").len(), 6);
    }
    #[test]
    fn saved_fixture_only_marks_my_skins_and_calls_save_delete() {
        let m = screenshot_fixture("21-skin-my-skins");
        assert!(m.cards.iter().all(|c| c.saved));
        assert_eq!(Model::delete_call(&m.cards[0]).method, "delete_saved_skin");
        assert_eq!(Model::save_call(&m.cards[0]), None);
    }
    #[test]
    fn catalog_pages_and_sources_use_the_expected_defaults() {
        let mut m = Model::new();
        m.set_source("critical");
        assert_eq!(
            m.catalog_call().args,
            vec![
                json!("critical"),
                json!(0),
                json!(""),
                json!("most_used"),
                json!("all")
            ]
        );
        m.accept_catalog(&json!({"skins":[{"id":"a","name":"A","url":"https://x","slim":true}],"has_more":true,"next_offset":20}));
        assert!(m.has_more);
        assert_eq!(m.offset, 20);
        assert_eq!(m.cards[0].variant, "slim");
    }
    #[test]
    fn cape_catalog_starts_with_a_remove_action_and_uses_live_names() {
        let mut m = Model::new();
        m.account_id = Some("account".into());
        m.accept_capes(&json!([{"id":"cape-id","name":"Migrator","url":"https://x"}]));
        assert_eq!(m.cards[0].name, "No cape");
        assert_eq!(
            m.cape_card_call(&m.cards[0], false).unwrap().args,
            vec![json!("account")]
        );
        assert_eq!(m.cards[1].name, "Migrator");
    }
    #[test]
    fn model_choices_and_byte_labels_are_stable() {
        let mut m = Model::new();
        m.set_arm_model("slim");
        assert_eq!(m.arm_model, "slim");
        assert_eq!(format_bytes(1_500_000), "1 MB");
        assert_eq!(format_bytes(2_000_000_000), "2.0 GB");
    }
}
