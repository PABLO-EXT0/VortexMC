//! Skin-page view model, bridge intents, screenshot fixtures, and Slint image adapter.
use crate::{swap, Figure, Texture};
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
    pub display_offset: usize,
    pub offset: u64,
    pub has_more: bool,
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
    /// Indexes into `cards` that pass the search and the arms filter, in list order.
    pub fn matching(&self) -> Vec<usize> {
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
    pub fn set_view(&mut self, view: View) {
        self.view = Some(view);
        self.cards.clear();
        self.display_offset = 0;
        self.offset = 0;
        self.has_more = false;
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
        self.display_offset = 0;
        self.offset = 0;
        self.has_more = false;
        self.loading = true;
        self.error = None;
        self.empty_message = None;
    }
    pub fn accept_accounts(&mut self, value: &Value) {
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
    /// The six skin cards on screen: the matching cards from `display_offset` on.
    pub fn visible_cards(&self) -> Vec<Card> {
        let matching = self.matching();
        let start = self.display_offset.min(matching.len());
        let end = (start + 6).min(matching.len());
        matching[start..end]
            .iter()
            .map(|&i| self.cards[i].clone())
            .collect()
    }
    /// The card at `index` on screen.
    pub fn card_on_screen(&self, index: usize) -> Option<Card> {
        let matching = self.matching();
        matching
            .get(self.display_offset + index)
            .map(|&i| self.cards[i].clone())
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
    pub fn can_load_more(&self) -> bool {
        self.display_offset + 6 < self.matching().len()
            || (self.view != Some(View::Mine) && self.has_more)
    }
    /// Show a cached slice immediately; otherwise return the next backend page intent.
    pub fn load_more(&mut self) -> Option<Intent> {
        if self.display_offset + 6 < self.matching().len() {
            self.display_offset += 6;
            None
        } else if self.view != Some(View::Mine) && self.has_more {
            Some(self.catalog_call())
        } else {
            None
        }
    }
    /// True when earlier cards were paged past, so "Previous" can show the previous six.
    pub fn can_go_back(&self) -> bool {
        self.display_offset > 0
    }
    /// Steps back one page of six within the cards already loaded (never fetches).
    pub fn go_back(&mut self) {
        self.display_offset = self.display_offset.saturating_sub(6);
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
            .map(|cape| cape.id.clone());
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
        let cape = self
            .profile_capes
            .iter()
            .find(|cape| cape.active)
            .map_or("no cape", |cape| cape.name.as_str());
        format!("{arms} arms, {cape}")
    }
    pub fn mark_active_cape(&mut self) {
        let active = self.active_cape.clone();
        for card in &mut self.capes {
            card.active = active.as_deref() == Some(card.id.as_str());
        }
    }
    /// A skin card is worn when its picture is the account's current skin.
    pub fn mark_worn(&mut self) {
        let worn = self.preview_png.clone();
        for card in &mut self.cards {
            card.active = worn.is_some() && card.texture == worn;
        }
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
    pub fn accept_card_texture(&mut self, index: usize, data: String) -> bool {
        let Some(card) = self.cards.get_mut(index) else {
            return false;
        };
        card.texture = Some(data);
        self.mark_worn();
        true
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
                    texture: None,
                    texture_url: v["url"].as_str().map(str::to_owned),
                    saved: false,
                    active: false,
                }
            }));
        }
        self.offset = value["next_offset"].as_u64().unwrap_or(self.offset);
        self.has_more = value["has_more"].as_bool().unwrap_or(false);
        self.loading = false;
        self.error = None;
        self.empty_message = self.cards.is_empty().then_some("No skins found".into());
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
        self.display_offset = 0;
        self.has_more = self.cards.len() > 6;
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

/// A persistent CPU figure; callers tick at the renderer's idle cadence and copy rendered RGBA into a Slint image.
/// A figure that replaces one with another skin celebrates (a wave) and fades in from the old picture.
pub struct IdlePreview {
    figure: Figure,
    key: u64,
    /// The old skin's picture, faded out over `motion::FADE_MS` from `fade_start`.
    fade_from: Option<slint::SharedPixelBuffer<slint::Rgba8Pixel>>,
    fade_start: Option<f64>,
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
        let key = swap::skin_key(&skin.data, skin.w, skin.h, skin.k, slim);
        let fade_from = swap::take_previous(key);
        let mut figure = Figure::new(
            width, height, dpr, skin, slim, accent, cape, -1.0, 0.88, 0.0,
        );
        figure.set_rest_turn(0.8);
        Self {
            figure,
            key,
            fade_from,
            fade_start: None,
        }
    }
    /// Reduced motion: no wave, no walk and no fade; the new skin shows at once.
    pub fn set_still(&mut self, on: bool) {
        self.figure.set_still(on);
        if on {
            self.fade_from = None;
        }
    }
    /// The pointer is over the figure (true) or has left it (false): the walk cycle eases in or out.
    pub fn set_walking(&mut self, now_ms: f64, on: bool) {
        self.figure.set_walking(now_ms, on);
    }
    /// One wave of the arm (the Wave pose). Reduced motion shows nothing.
    pub fn wave(&mut self, now_ms: f64) {
        self.figure.do_wave(now_ms);
    }
    pub fn tick(&mut self, now_ms: f64) -> bool {
        self.set_still(crate::is_motion_still());
        self.figure.tick(now_ms)
    }
    pub fn turn_quarter(&mut self, now_ms: f64, direction: f64) {
        self.figure
            .turn(now_ms, direction * std::f64::consts::FRAC_PI_2);
    }
    pub fn drag_start(&mut self, now_ms: f64, x: f64, y: f64) {
        self.figure.drag_start(now_ms, x, y);
    }
    pub fn drag_move(&mut self, now_ms: f64, x: f64, y: f64) {
        self.figure.drag_move(now_ms, x, y);
    }
    pub fn drag_end(&mut self, now_ms: f64) {
        self.figure.drag_end(now_ms);
    }
    pub fn set_active(&mut self, now_ms: f64, active: bool) {
        self.figure.set_active(now_ms, active);
    }
    /// Follows the window's scale, so the picture is shown pixel for pixel.
    pub fn set_dpr(&mut self, dpr: f64) {
        self.figure.set_dpr(dpr);
    }
    /// A frame of this figure is being drawn on the worker.
    pub fn drawing(&self) -> bool {
        self.figure.drawing()
    }
    /// The pose at `now_ms` as a frame for a worker, with the key `finish` asks for.
    pub fn job(&mut self, now_ms: f64) -> (u64, crate::Job) {
        self.begin_fade(now_ms);
        (self.key, self.figure.job(now_ms))
    }
    /// The picture of a drawn `job`. None when another figure took over since.
    pub fn finish(&mut self, key: u64, now_ms: f64, frame: crate::Buffer) -> Option<slint::Image> {
        if key != self.key {
            return None;
        }
        let picture =
            slint::SharedPixelBuffer::clone_from_slice(&frame.px, frame.w as u32, frame.h as u32);
        self.figure
            .give_back(frame)
            .then(|| self.show(now_ms, picture))
    }
    pub fn render(&mut self, now_ms: f64) -> slint::Image {
        self.begin_fade(now_ms);
        let (rgba, w, h) = self.figure.render(now_ms);
        let picture = slint::SharedPixelBuffer::clone_from_slice(rgba, w as u32, h as u32);
        self.show(now_ms, picture)
    }
    /// A changed skin fades in and waves once.
    fn begin_fade(&mut self, now_ms: f64) {
        if self.fade_from.is_some() && self.fade_start.is_none() {
            self.fade_start = Some(now_ms);
            self.figure.do_wave(now_ms);
        }
    }
    fn show(
        &mut self,
        now_ms: f64,
        mut picture: slint::SharedPixelBuffer<slint::Rgba8Pixel>,
    ) -> slint::Image {
        let finished = match (self.fade_start, self.fade_from.as_ref()) {
            (Some(start), Some(old)) => {
                let t = (now_ms - start) / crate::motion::FADE_MS;
                if t >= 1.0 || old.width() != picture.width() || old.height() != picture.height() {
                    true
                } else {
                    swap::blend(old.as_slice(), picture.make_mut_slice(), t);
                    false
                }
            }
            _ => false,
        };
        if finished {
            self.fade_from = None;
        }
        swap::remember(self.key, &picture);
        slint::Image::from_rgba8(picture)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn filtering_is_trimmed_case_insensitive_and_keeps_source_order() {
        let mut m = screenshot_fixture("20-skin-catalog");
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
    fn saved_fixture_only_marks_my_skins_and_calls_save_delete() {
        let m = screenshot_fixture("21-skin-my-skins");
        assert!(m.cards.iter().all(|c| c.saved));
        assert_eq!(Model::delete_call(&m.cards[0]).method, "delete_saved_skin");
        assert_eq!(
            Model::save_call(&m.cards[0], "png-data").unwrap().method,
            "save_skin"
        );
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
    fn capes_keep_their_live_names_and_filter_by_favourites_and_search() {
        let mut m = Model::new();
        m.accept_capes(&json!([
            {"id":"cape-id","name":"Migrator","url":"https://x"},
            {"id":"other","name":"Vanguard","url":"https://x"}
        ]));
        assert_eq!(m.capes.len(), 2);
        assert_eq!(m.visible_capes()[0].name, "Migrator");
        m.mark_favourite_capes(&["other".to_string()]);
        m.favourites_only = true;
        assert_eq!(
            m.visible_capes()
                .iter()
                .map(|c| c.name.as_str())
                .collect::<Vec<_>>(),
            vec!["Vanguard"]
        );
        m.favourites_only = false;
        m.query = "migr".into();
        assert_eq!(m.visible_capes().len(), 1);
    }
    #[test]
    fn profile_uses_live_values_and_tracks_active_cape() {
        let mut m = Model::new();
        m.accept_profile(&json!({"name":"Pablo","skin":"png-data","variant":"slim","stale":true,"capes":[{"id":"one","alias":"Migrator","active":true,"image":"cape-png"}]}));
        assert_eq!(m.player_name, "Pablo");
        assert_eq!(m.arm_model, "slim");
        assert_eq!(m.preview_png.as_deref(), Some("png-data"));
        assert!(m.profile_stale);
        assert_eq!(m.active_cape.as_deref(), Some("one"));
    }
    #[test]
    fn catalog_shows_six_cards_then_fetches_without_overlapping_pages() {
        let mut m = Model::new();
        m.accept_catalog(&json!({"skins":[
            {"id":"1","name":"1"},{"id":"2","name":"2"},{"id":"3","name":"3"},
            {"id":"4","name":"4"},{"id":"5","name":"5"},{"id":"6","name":"6"},
            {"id":"7","name":"7"},{"id":"8","name":"8"},{"id":"9","name":"9"},{"id":"10","name":"10"}
        ],"has_more":true,"next_offset":10}));
        assert_eq!(m.visible_cards().len(), 6);
        assert_eq!(m.load_more(), None);
        assert_eq!(m.visible_cards()[0].name, "7");
        assert_eq!(m.load_more().unwrap().args[1], json!(10));
    }
    #[test]
    fn back_pages_to_the_previous_six_cards() {
        let mut m = Model::new();
        m.accept_catalog(&json!({"skins":[
            {"id":"1","name":"1"},{"id":"2","name":"2"},{"id":"3","name":"3"},
            {"id":"4","name":"4"},{"id":"5","name":"5"},{"id":"6","name":"6"},
            {"id":"7","name":"7"},{"id":"8","name":"8"}
        ],"has_more":false}));
        assert!(!m.can_go_back());
        assert_eq!(m.load_more(), None);
        assert!(m.can_go_back());
        assert_eq!(m.visible_cards()[0].name, "7");
        m.go_back();
        assert!(!m.can_go_back());
        assert_eq!(m.visible_cards()[0].name, "1");
        m.go_back();
        assert_eq!(m.display_offset, 0);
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
