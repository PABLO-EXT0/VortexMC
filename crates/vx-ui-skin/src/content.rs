//! Which backend call fills the skin browser, and how its reply lands in the view model.
use crate::page::{Category, Intent, Model, View};
use serde_json::Value;

/// The shape of the reply expected for the current tab.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Catalog,
    Saved,
    Capes,
}

impl Model {
    /// Clears the browser for a fresh load and shows the loading state.
    pub fn restart(&mut self) {
        self.cards.clear();
        self.display_offset = 0;
        self.offset = 0;
        self.has_more = false;
        self.error = None;
        self.empty_message = None;
        self.loading = true;
    }

    /// The call that fills the current tab: capes, saved skins, or the catalog page.
    pub fn content_call(&self) -> (Kind, Intent) {
        match (self.category, self.view) {
            (Some(Category::Capes), _) => (Kind::Capes, Self::cape_list_call()),
            (_, Some(View::Mine)) => (Kind::Saved, Self::saved_call()),
            _ => (Kind::Catalog, self.catalog_call()),
        }
    }

    /// Stores a content reply. Catalog pages append; the other tabs replace the list.
    pub fn accept_content(&mut self, kind: Kind, value: &Value) {
        match kind {
            Kind::Catalog => {
                let before = self.cards.len();
                self.accept_catalog(value);
                // A fetched page starts at the first new card, so the visible slice moves with it.
                if before > 0 {
                    self.display_offset = before;
                }
            }
            Kind::Saved => self.accept_saved(value),
            Kind::Capes => self.accept_capes(value),
        }
    }

    /// Cards that still need thumbnail art, as (index in `cards`, texture request).
    pub fn missing_textures(&self) -> Vec<(usize, Intent)> {
        let kind = if self.category == Some(Category::Capes) {
            "cape"
        } else {
            "skin"
        };
        self.cards
            .iter()
            .enumerate()
            .filter(|(_, c)| c.texture.is_none())
            .filter_map(|(i, c)| Some((i, Self::card_texture_call(c, kind)?)))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::page::Card;
    use serde_json::json;

    fn catalog_page() -> Value {
        json!({
            "skins": [
                {"id": "a", "name": "Raven", "url": "u1", "slim": false},
                {"id": "b", "name": "Scout", "url": "u2", "slim": true}
            ],
            "next_offset": 2,
            "has_more": true
        })
    }

    #[test]
    fn capes_win_over_view_and_saved_uses_mine() {
        let mut m = Model::new();
        assert_eq!(m.content_call().0, Kind::Catalog);
        m.set_view(View::Mine);
        assert_eq!(m.content_call().0, Kind::Saved);
        m.set_category(Category::Capes);
        let (kind, intent) = m.content_call();
        assert_eq!((kind, intent.method), (Kind::Capes, "skin_capes"));
    }

    #[test]
    fn second_catalog_page_moves_the_visible_slice_to_new_cards() {
        let mut m = Model::new();
        m.restart();
        m.accept_content(Kind::Catalog, &catalog_page());
        assert_eq!(m.display_offset, 0);
        m.accept_content(Kind::Catalog, &catalog_page());
        assert_eq!(m.cards.len(), 4);
        assert_eq!(m.display_offset, 2);
        assert_eq!(m.visible_cards().len(), 2);
    }

    #[test]
    fn missing_textures_lists_only_cards_without_art() {
        let mut m = Model::new();
        m.accept_content(Kind::Catalog, &catalog_page());
        m.cards[0].texture = Some("png".into());
        let todo = m.missing_textures();
        assert_eq!(todo.len(), 1);
        assert_eq!(todo[0].0, 1);
        assert_eq!(todo[0].1.method, "skin_texture");
        assert_eq!(todo[0].1.args[1], json!("skin"));
    }

    #[test]
    fn restart_clears_the_previous_list() {
        let mut m = Model::new();
        m.cards.push(Card {
            id: "x".into(),
            name: "Old".into(),
            variant: "classic".into(),
            texture: None,
            texture_url: None,
            saved: false,
            active: false,
        });
        m.restart();
        assert!(m.cards.is_empty());
        assert!(m.loading);
    }
}
