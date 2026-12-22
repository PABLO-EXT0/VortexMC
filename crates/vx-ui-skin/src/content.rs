//! Which backend call fills the skin cards, and how its reply lands in the view model. Capes are a list of their own.
use crate::page::{Intent, Model, View};
use serde_json::Value;

/// Catalog pages in a row that add no new card. Past this the Load more chip takes over.
const MAX_BLANK_PAGES: u8 = 5;

/// The shape of the reply expected for the current tab.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Catalog,
    Saved,
}
impl Model {
    /// Clears the skin cards for a fresh load and shows the loading state.
    pub fn restart(&mut self) {
        self.cards.clear();
        self.offset = 0;
        self.has_more = false;
        self.more_loading = false;
        self.blank_pages = 0;
        self.error = None;
        self.empty_message = None;
        self.loading = true;
    }
    /// The call that fills the skin cards: saved skins for My skins, the catalog page otherwise.
    pub fn content_call(&self) -> (Kind, Intent) {
        match self.view {
            Some(View::Mine) => (Kind::Saved, Self::saved_call()),
            _ => (Kind::Catalog, self.catalog_call()),
        }
    }
    /// Stores a content reply. Catalog pages append; saved skins replace the list. A catalog page that adds no
    /// card while the backend has more is followed by the next page, at most `MAX_BLANK_PAGES` in a row; that
    /// next page's intent is returned.
    pub fn accept_content(&mut self, kind: Kind, value: &Value) -> Option<Intent> {
        match kind {
            Kind::Catalog => {
                let before = self.cards.len();
                self.accept_catalog(value);
                if self.cards.len() > before {
                    self.blank_pages = 0;
                    return None;
                }
                self.blank_pages = self.blank_pages.saturating_add(1);
                if self.can_load_more() && self.blank_pages <= MAX_BLANK_PAGES {
                    // Still searching: the list keeps its loading look until a card arrives.
                    self.more_loading = true;
                    self.loading = self.cards.is_empty();
                    self.empty_message = None;
                    return Some(self.catalog_call());
                }
                self.more_loading = false;
                None
            }
            Kind::Saved => {
                self.accept_saved(value);
                None
            }
        }
    }
    /// Capes that still need their picture, as (index in `capes`, texture request).
    pub fn missing_cape_textures(&self) -> Vec<(usize, Intent)> {
        self.capes
            .iter()
            .enumerate()
            .filter(|(_, c)| c.texture.is_none())
            .filter_map(|(i, c)| Some((i, Self::card_texture_call(c, "cape")?)))
            .collect()
    }
}
