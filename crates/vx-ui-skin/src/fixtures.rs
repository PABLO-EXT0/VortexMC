//! Screenshot-tour fixtures for the Skin page. The shell reads these only when the tour names a state;
//! a normal run never calls them.
use crate::page::{Card, Model, View};
use base64::Engine;
use serde_json::{json, Value};

const PABLO: &[u8] = include_bytes!("../fixtures/skin-endman.png");
/// Full 64x64 skins for the saved and catalog cards, in mockup order.
const SKINS: &[(&str, &[u8])] = &[
    ("Raven", include_bytes!("../fixtures/skin-raven.png")),
    ("Scout", include_bytes!("../fixtures/skin-scout.png")),
    ("Frost", include_bytes!("../fixtures/skin-frost.png")),
    ("Copper", include_bytes!("../fixtures/skin-copper.png")),
    (
        "Nightfall",
        include_bytes!("../fixtures/skin-nightfall.png"),
    ),
    ("Birch", include_bytes!("../fixtures/skin-birch.png")),
];
const CAPES: &[&str] = &["Ember", "Ocean", "Amethyst", "Ash", "Sage", "Rust"];

fn png_b64(bytes: &[u8]) -> String {
    base64::engine::general_purpose::STANDARD.encode(bytes)
}

fn skin_texture(name: &str) -> Option<String> {
    SKINS
        .iter()
        .find(|(n, _)| *n == name)
        .map(|(_, bytes)| png_b64(bytes))
}

/// The skin of a tour account by name: Pablo's own, the catalogue skin with the same name, or one picked from the
/// catalogue by the name's bytes (stable for each name).
pub(crate) fn account_texture(name: &str) -> Option<crate::Texture> {
    if name.is_empty() {
        return None;
    }
    let bytes = if name == "Pablo" {
        PABLO
    } else if let Some((_, bytes)) = SKINS.iter().find(|(n, _)| *n == name) {
        bytes
    } else {
        let index = name.bytes().fold(0usize, |acc, b| {
            acc.wrapping_mul(31).wrapping_add(b as usize)
        });
        SKINS[index % SKINS.len()].1
    };
    crate::Texture::decode_png(bytes).ok()
}

/// The page model for a tour state. Account is "Pablo"; catalog and saved cards carry their skin art.
pub fn screenshot_fixture(state: &str) -> Model {
    let mut m = Model::new();
    m.player_name = "Pablo".into();
    m.account_id = Some("screenshot-account".into());
    m.capes = capes_fixture();
    let names: &[&str] = &["Raven", "Scout", "Frost", "Copper", "Nightfall", "Birch"];
    if state == "21-skin-my-skins" {
        m.view = Some(View::Mine);
    }
    if state == "empty" {
        m.loading = false;
        m.empty_message = Some("No saved skins yet".into());
        return m;
    }
    if state == "loading" {
        m.loading = true;
        return m;
    }
    if state == "error" {
        m.loading = false;
        m.error = Some("Could not reach the skin catalog".into());
        return m;
    }
    let saved = m.view == Some(View::Mine);
    m.cards = names
        .iter()
        .enumerate()
        .map(|(i, n)| Card {
            id: format!("fixture-{i}"),
            name: (*n).into(),
            variant: "classic".into(),
            texture: skin_texture(n),
            texture_url: None,
            saved,
            active: false,
        })
        .collect();
    m.loading = false;
    m
}

/// The capes of the tour account: the first three are favourites, as in the mockup.
fn capes_fixture() -> Vec<Card> {
    CAPES
        .iter()
        .enumerate()
        .map(|(i, n)| Card {
            id: format!("cape-{i}"),
            name: (*n).into(),
            variant: String::new(),
            texture: None,
            texture_url: None,
            saved: i < 3,
            active: false,
        })
        .collect()
}

/// The profile reply for a tour state that shows a skin on the account. None leaves the no-skin placeholder.
pub fn screenshot_profile(state: &str) -> Option<Value> {
    matches!(
        state,
        "20-skin-catalog" | "21-skin-my-skins" | "22-skin-capes"
    )
    .then(|| {
        json!({
            "name": "Pablo",
            "variant": "classic",
            "skin": png_b64(PABLO),
            "stale": false,
            "capes": [],
        })
    })
}
