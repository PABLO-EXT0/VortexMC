//! Which backend call fills the skin cards, and how its reply lands in the view model. Capes are a list of their own.
use crate::page::{Intent, Model, View};
use serde_json::Value;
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
        self.display_offset = 0;
        self.offset = 0;
        self.has_more = false;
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
    /// Stores a content reply. Catalog pages append; saved skins replace the list.
    pub fn accept_content(&mut self, kind: Kind, value: &Value) {
        match kind {
            Kind::Catalog => {
                let before = self.matching().len();
                self.accept_catalog(value);
                // A fetched page starts at the first new card, so the visible slice moves with it.
                if before > 0 {
                    self.display_offset = before;
                }
            }
            Kind::Saved => self.accept_saved(value),
        }
    }
    /// Skin cards that still need thumbnail art, as (index in `cards`, texture request).
    pub fn missing_textures(&self) -> Vec<(usize, Intent)> {
        self.cards
            .iter()
            .enumerate()
            .filter(|(_, c)| c.texture.is_none())
            .filter_map(|(i, c)| Some((i, Self::card_texture_call(c, "skin")?)))
            .collect()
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
    fn saved_uses_mine_and_catalog_is_the_default() {
        let mut m = Model::new();
        assert_eq!(m.content_call().0, Kind::Catalog);
        m.set_view(View::Mine);
        assert_eq!(m.content_call().0, Kind::Saved);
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
