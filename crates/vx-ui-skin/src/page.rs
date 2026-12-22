//! Skin-page view model, bridge intents, screenshot fixtures, and Slint image adapter.
pub use crate::preview::IdlePreview;
use serde_json::{json, Value};
use vx_ui_bridge::{ApiError, Bridge};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    Catalog,
    Mine,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Card {
    pub id: String,
    pub name: String,
    pub variant: String,
    /// PNG bytes after a texture has been fetched (or bytes returned by list_saved_skins).
    pub texture: Option<String>,
    /// Bridge URL for catalog thumbnails, retained independently of decoded PNG bytes.
    pub texture_url: Option<String>,
    pub saved: bool,
    pub active: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Cape {
    pub id: String,
    pub name: String,
    pub active: bool,
    pub texture: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct Model {
    pub account_id: Option<String>,
    pub account_type: String,
    pub player_name: String,
    pub view: Option<View>,
    /// Capes for the Capes section and tab; they load once and stay apart from the skin cards.
    pub capes: Vec<Card>,
    pub capes_loading: bool,
    /// The Favorites tab shows only the capes marked as favourites.
    pub favourites_only: bool,
    /// The search text and the arms filter ("any", "classic" or "slim") for the skin cards.
    pub query: String,
    pub arms: String,
    pub source: String,
    pub arm_model: String,
    pub preview_png: Option<String>,
    pub profile_capes: Vec<Cape>,
    pub profile_stale: bool,
    pub active_cape: Option<String>,
    pub cards: Vec<Card>,
    pub offset: u64,
    pub has_more: bool,
    /// A further catalog page is on its way (the Load more chip reads Loading…).
    pub more_loading: bool,
    /// Catalog pages in a row that added no new card; the page fetches on by itself a few times.
    pub blank_pages: u8,
    pub loading: bool,
    pub error: Option<String>,
    pub empty_message: Option<String>,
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
            source: "laby".into(),
            arm_model: "classic".into(),
            arms: "any".into(),
            loading: true,
            ..Self::default()
        }
    }
    pub fn state(&self) -> &'static str {
        if self.loading {
            "loading"
        } else if self.error.is_some() {
            "error"
        } else if self.cards.is_empty() {
            "empty"
        } else {
            "ready"
        }
    }
    pub fn status_message(&self) -> Option<&str> {
        self.error
            .as_deref()
            .or(self.empty_message.as_deref())
            .or_else(|| self.loading.then_some("Loading skins…"))
    }
    pub fn accept_error(&mut self, message: impl Into<String>) {
        self.loading = false;
        self.error = Some(tidy_error(&message.into()));
    }
    /// Indexes into `cards` that show on the page, in list order. The Catalog searches on the server, so every
    /// loaded card shows; My skins filters its saved skins by name and arms here.
    pub fn matching(&self) -> Vec<usize> {
        if self.view != Some(View::Mine) {
            return (0..self.cards.len()).collect();
        }
        let q = self.query.trim().to_lowercase();
        self.cards
            .iter()
            .enumerate()
            .filter(|(_, c)| {
                (q.is_empty() || c.name.to_lowercase().contains(&q))
                    && (self.arms == "any" || c.variant == self.arms)
            })
            .map(|(i, _)| i)
            .collect()
    }
    /// The search text sent to the catalog: trimmed, at most 80 characters.
    pub fn catalog_search(&self) -> String {
        self.query.trim().chars().take(80).collect()
    }
    pub fn set_view(&mut self, view: View) {
        self.view = Some(view);
        self.cards.clear();
        self.offset = 0;
        self.has_more = false;
        self.more_loading = false;
        self.blank_pages = 0;
        self.error = None;
        self.empty_message = None;
        self.loading = true;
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
        self.has_more = false;
        self.more_loading = false;
        self.blank_pages = 0;
        self.loading = true;
        self.error = None;
        self.empty_message = None;
    }
    /// Returns true when the active account changed; the previous account's skin and cape are dropped then.
    pub fn accept_accounts(&mut self, value: &Value) -> bool {
        let previous = self.account_id.clone();
        let active = value["active"].as_str().unwrap_or_default();
        self.account_id = Some(active.to_owned()).filter(|id| !id.is_empty());
        if let Some(account) = value["accounts"].as_array().and_then(|accounts| {
            accounts
                .iter()
                .find(|account| account["id"].as_str() == Some(active))
        }) {
            self.player_name = account["name"].as_str().unwrap_or_default().into();
            self.account_type = account["type"].as_str().unwrap_or_default().into();
        } else {
            self.account_id = None;
            self.account_type.clear();
            self.player_name.clear();
        }
        let switched = previous != self.account_id;
        if switched {
            self.preview_png = None;
            self.profile_capes.clear();
            self.active_cape = None;
            self.mark_active_cape();
            self.mark_worn();
        }
        switched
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
                json!(self.catalog_search()),
                json!("most_used"),
                json!("all"),
            ],
        }
    }
    /// The skin cards on the page, in list order: every loaded card that matches.
    pub fn visible_cards(&self) -> Vec<Card> {
        self.matching()
            .iter()
            .map(|&i| self.cards[i].clone())
            .collect()
    }
    /// The card at `index` on the page.
    pub fn card_on_screen(&self, index: usize) -> Option<Card> {
        self.matching().get(index).map(|&i| self.cards[i].clone())
    }
    /// The row of the card with `id` on the page, if it shows.
    pub fn visible_position(&self, id: &str) -> Option<usize> {
        self.matching().iter().position(|&i| self.cards[i].id == id)
    }
    /// The capes the Capes tab or the Favorites tab shows, in list order, under the same search as the skins.
    pub fn visible_capes(&self) -> Vec<Card> {
        let q = self.query.trim().to_lowercase();
        self.capes
            .iter()
            .filter(|c| !self.favourites_only || c.saved)
            .filter(|c| q.is_empty() || c.name.to_lowercase().contains(&q))
            .cloned()
            .collect()
    }
    /// The Load more chip shows for the Catalog while the backend has more pages.
    pub fn can_load_more(&self) -> bool {
        self.view != Some(View::Mine) && self.has_more
    }
    /// The next backend page to fetch, or None when there is none or one is already on its way.
    pub fn load_more(&mut self) -> Option<Intent> {
        if !self.can_load_more() || self.more_loading {
            return None;
        }
        self.more_loading = true;
        self.blank_pages = 0;
        Some(self.catalog_call())
    }
    /// A further page failed: the loaded cards stay, and the page shows the error on the preview.
    pub fn accept_more_error(&mut self) {
        self.more_loading = false;
        self.loading = false;
    }
    /// Sets the PNG of the card with `id` (a catalog skin's picture data, once downloaded). Returns true when a
    /// card's worn flag changed.
    pub fn set_card_texture(&mut self, id: &str, png: String) -> bool {
        if let Some(card) = self.cards.iter_mut().find(|c| c.id == id) {
            card.texture = Some(png);
        }
        self.mark_worn()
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
    /// Apply a profile response without inventing account or texture data.
    pub fn accept_profile(&mut self, value: &Value) {
        self.player_name = value["name"].as_str().unwrap_or_default().into();
        self.arm_model = if value["variant"].as_str() == Some("slim") {
            "slim"
        } else {
            "classic"
        }
        .into();
        self.preview_png = value["skin"].as_str().map(str::to_owned);
        self.profile_stale = value["stale"].as_bool().unwrap_or(false);
        self.profile_capes = value["capes"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|cape| Cape {
                id: cape["id"].as_str().unwrap_or_default().into(),
                name: cape["alias"].as_str().unwrap_or("Cape").into(),
                active: cape["active"].as_bool().unwrap_or(false),
                texture: cape["image"].as_str().map(str::to_owned),
            })
            .collect();
        self.active_cape = self
            .profile_capes
            .iter()
            .find(|cape| cape.active)
            .map(|cape| cape.id.clone())
            .or_else(|| value["cape_id"].as_str().map(str::to_owned));
        self.mark_active_cape();
        self.mark_worn();
    }
    /// "Classic arms, no cape": the arms and cape the account wears now.
    pub fn look_line(&self) -> String {
        let arms = if self.arm_model == "slim" {
            "Slim"
        } else {
            "Classic"
        };
        let Some(id) = self.active_cape.as_deref() else {
            return format!("{arms} arms, no cape");
        };
        let name = self
            .profile_capes
            .iter()
            .find(|cape| cape.id == id)
            .map(|cape| cape.name.as_str())
            .or_else(|| {
                self.capes
                    .iter()
                    .find(|cape| cape.id == id)
                    .map(|cape| cape.name.as_str())
            });
        format!("{arms} arms, {}", name.unwrap_or("Cape"))
    }
    pub fn mark_active_cape(&mut self) {
        let active = self.active_cape.clone();
        for card in &mut self.capes {
            card.active = active.as_deref() == Some(card.id.as_str());
        }
    }
    /// A skin card is worn when its picture is the account's current skin. Returns true when a card's flag changed.
    pub fn mark_worn(&mut self) -> bool {
        let worn = self.preview_png.clone();
        let mut changed = false;
        for card in &mut self.cards {
            let active = worn.is_some() && card.texture == worn;
            changed |= card.active != active;
            card.active = active;
        }
        changed
    }
    pub fn apply_skin(&self, card: &Card) -> Option<Intent> {
        Some(Intent {
            method: "skin_texture",
            args: vec![json!(card.texture_url.as_ref()?), json!("skin")],
        })
    }
    pub fn card_texture_call(card: &Card, kind: &str) -> Option<Intent> {
        Some(Intent {
            method: "skin_texture",
            args: vec![json!(card.texture_url.as_ref()?), json!(kind)],
        })
    }
    /// Stores the picture of the cape at `index` in `capes`.
    pub fn accept_cape_texture(&mut self, index: usize, data: String) -> bool {
        let Some(cape) = self.capes.get_mut(index) else {
            return false;
        };
        cape.texture = Some(data);
        true
    }
    /// Applying a saved skin already has PNG data; catalog items first need skin_texture.
    pub fn apply_card_call(&self, card: &Card) -> Option<Intent> {
        if self.view == Some(View::Mine) || card.texture.is_some() {
            Some(Intent {
                method: "upload_skin",
                args: vec![
                    json!(self.account_id.as_ref()?),
                    json!(card.texture.as_ref()?),
                    json!(card.variant),
                ],
            })
        } else {
            self.apply_skin(card)
        }
    }
    /// Complete the second half of catalog Apply after `skin_texture` returns base64 PNG data.
    pub fn upload_downloaded_skin_call(&self, data: &str, card: &Card) -> Option<Intent> {
        Some(Intent {
            method: "upload_skin",
            args: vec![
                json!(self.account_id.as_ref()?),
                json!(data),
                json!(card.variant),
            ],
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
    pub fn save_call(card: &Card, png_data: &str) -> Option<Intent> {
        Some(Intent {
            method: "save_skin",
            args: vec![json!(card.name), json!(png_data), json!(card.variant)],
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
    /// Appends a catalog page. A card whose id is already listed is skipped.
    pub fn accept_catalog(&mut self, value: &Value) {
        if let Some(rows) = value["skins"].as_array() {
            let mut known: std::collections::HashSet<String> =
                self.cards.iter().map(|c| c.id.clone()).collect();
            let fresh: Vec<Card> = rows
                .iter()
                .map(|v| Card {
                    id: v["id"].as_str().unwrap_or_default().into(),
                    name: v["name"].as_str().unwrap_or_default().into(),
                    variant: if v["slim"].as_bool() == Some(true) {
                        "slim"
                    } else {
                        "classic"
                    }
                    .into(),
                    texture: None,
                    texture_url: v["url"].as_str().map(str::to_owned),
                    saved: false,
                    active: false,
                })
                .filter(|c| known.insert(c.id.clone()))
                .collect();
            self.cards.extend(fresh);
        }
        self.offset = value["next_offset"].as_u64().unwrap_or(self.offset);
        self.has_more = value["has_more"].as_bool().unwrap_or(false);
        self.loading = false;
        self.error = None;
        self.empty_message = self.cards.is_empty().then(|| {
            if self.query.trim().is_empty() {
                "No skins found".into()
            } else {
                "No skins found for that search".into()
            }
        });
        self.mark_worn();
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
                texture_url: None,
                saved: true,
                active: false,
            })
            .collect();
        self.has_more = false;
        self.more_loading = false;
        self.loading = false;
        self.error = None;
        self.empty_message = self.cards.is_empty().then_some("No saved skins yet".into());
        self.mark_worn();
    }
    /// The cape list replaces `capes`; the skin cards and their loading state are not touched.
    pub fn accept_capes(&mut self, value: &Value) {
        self.capes = value
            .as_array()
            .into_iter()
            .flatten()
            .map(|v| Card {
                id: v["id"].as_str().unwrap_or_default().into(),
                name: v["name"].as_str().unwrap_or_default().into(),
                variant: String::new(),
                texture: None,
                texture_url: v["url"].as_str().map(str::to_owned),
                saved: false,
                active: false,
            })
            .collect();
        self.capes_loading = false;
        self.mark_active_cape();
    }
    /// The favourite ids the backend keeps for capes (the hearts on the cape cards).
    pub fn cape_favourites_call() -> Intent {
        Intent {
            method: "list_cape_favourites",
            args: vec![],
        }
    }
    pub fn cape_favourite_call(cape_id: &str, favourite: bool) -> Intent {
        Intent {
            method: "set_cape_favourite",
            args: vec![json!(cape_id), json!(favourite)],
        }
    }
    /// Marks the capes whose ids are favourites. Skin cards are never touched.
    pub fn mark_favourite_capes(&mut self, ids: &[String]) {
        for card in &mut self.capes {
            card.saved = ids.contains(&card.id);
        }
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

/// A backend failure as one short line: "Could not reach laby.net: could not connect (…)" becomes
/// "Couldn't reach laby.net"; the page adds the hint "Check your connection and try again." under it.
pub fn tidy_error(message: &str) -> String {
    let m = message.trim();
    if let Some(rest) = m.strip_prefix("Could not reach ") {
        let host = rest.split(':').next().unwrap_or(rest).trim();
        if !host.is_empty() {
            return format!("Couldn't reach {host}");
        }
    }
    m.split(" (").next().unwrap_or(m).trim().to_string()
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

pub use crate::fixtures::{screenshot_fixture, screenshot_profile};

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn my_skins_filter_by_trimmed_case_insensitive_name_and_keep_source_order() {
        let mut m = screenshot_fixture("21-skin-my-skins");
        m.query = "  frOst ".into();
        let names: Vec<&str> = m
            .matching()
            .iter()
            .map(|&i| m.cards[i].name.as_str())
            .collect();
        assert_eq!(names, vec!["Frost"]);
        m.query.clear();
        assert_eq!(m.matching().len(), m.cards.len());
    }
    #[test]
    fn catalog_apply_fetches_texture_then_uploads_live_bytes() {
        let mut m = Model::new();
        m.account_id = Some("account".into());
        let card = Card {
            id: "catalog".into(),
            name: "Scout".into(),
            variant: "slim".into(),
            texture: None,
            texture_url: Some("https://example.test/skin.png".into()),
            saved: false,
            active: false,
        };
        assert_eq!(m.apply_skin(&card).unwrap().method, "skin_texture");
        let upload = m.upload_downloaded_skin_call("base64-png", &card).unwrap();
        assert_eq!(upload.method, "upload_skin");
        assert_eq!(upload.args[1], json!("base64-png"));
        assert_eq!(upload.args[2], json!("slim"));
    }
    #[test]
    fn network_errors_read_as_one_line() {
        assert_eq!(
            tidy_error(
                "Could not reach laby.net: could not connect (check your internet connection)"
            ),
            "Couldn't reach laby.net"
        );
        assert_eq!(
            tidy_error("That file could not be read"),
            "That file could not be read"
        );
    }
    #[test]
    fn named_screenshot_states_have_distinct_view_model_statuses() {
        assert_eq!(screenshot_fixture("loading").state(), "loading");
        assert_eq!(screenshot_fixture("empty").state(), "empty");
        assert_eq!(screenshot_fixture("error").state(), "error");
        assert_eq!(screenshot_fixture("20-skin-catalog").state(), "ready");
        assert_eq!(screenshot_fixture("21-skin-my-skins").state(), "ready");
        assert_eq!(screenshot_fixture("22-skin-capes").state(), "ready");
    }
    #[test]
    fn cape_hearts_send_the_id_and_mark_only_favourite_capes() {
        let intent = Model::cape_favourite_call("minecon2011", true);
        assert_eq!(intent.method, "set_cape_favourite");
        assert_eq!(intent.args, vec![json!("minecon2011"), json!(true)]);
        assert_eq!(Model::cape_favourites_call().method, "list_cape_favourites");
        let mut m = Model::new();
        m.accept_capes(&json!([{"id":"a","name":"A","url":"https://x"},{"id":"b","name":"B","url":"https://x"}]));
        m.mark_favourite_capes(&["b".to_string()]);
        assert_eq!(
            m.capes.iter().map(|c| c.saved).collect::<Vec<_>>(),
            vec![false, true]
        );
        // On the skin list nothing is marked.
        let mut skins = Model::new();
        skins.accept_saved(&json!([{"id":"a","name":"A","variant":"slim","data":"x"}]));
        skins.cards[0].saved = false;
        skins.mark_favourite_capes(&["a".to_string()]);
        assert!(!skins.cards[0].saved);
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
