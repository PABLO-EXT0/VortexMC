//! Model tests for the skin page: the worn cape of an offline profile, its picture, and an account switch.
use super::capes::worn_png;
use serde_json::json;
use vx_ui_skin::page::{Model, View};

#[test]
fn offline_profile_wears_the_cape_named_by_cape_id() {
    let mut m = Model::new();
    // Offline profiles list no capes; the worn one comes as cape_id.
    m.accept_capes(&json!([{"id":"minecon","name":"MINECON 2011","url":"https://x"}]));
    m.accept_profile(
        &json!({"name":"Steve","skin":"png","variant":"classic","capes":[],"cape_id":"minecon"}),
    );
    assert_eq!(m.active_cape.as_deref(), Some("minecon"));
    assert_eq!(m.look_line(), "Classic arms, MINECON 2011");
    assert!(m.capes[0].active);
    // A profile with no cape (null id) wears none.
    m.accept_profile(&json!({"name":"Steve","skin":"png","capes":[],"cape_id":null}));
    assert_eq!(m.active_cape, None);
    assert_eq!(m.look_line(), "Classic arms, no cape");
}

#[test]
fn worn_cape_picture_comes_from_the_profile_else_the_loaded_catalog() {
    let mut m = Model::new();
    m.accept_capes(&json!([{"id":"minecon","name":"MINECON 2011","url":"https://x"}]));
    m.accept_profile(&json!({"name":"Steve","skin":"png","capes":[],"cape_id":"minecon"}));
    assert_eq!(worn_png(&m), None, "catalog picture not loaded yet");
    m.accept_cape_texture(0, "cape-png".into());
    assert_eq!(worn_png(&m), Some("cape-png"));
}

#[test]
fn switching_account_drops_the_previous_skin_cape_and_worn_state() {
    let mut m = Model::new();
    let accounts = |active: &str| {
        json!({"active": active, "accounts": [
            {"id":"one","name":"Pablo","type":"microsoft"},
            {"id":"two","name":"Mika","type":"offline"}
        ]})
    };
    // The first load counts as a change (the page keeps its pending file then, as it had no account before).
    assert!(m.accept_accounts(&accounts("one")));
    m.accept_profile(&json!({"name":"Pablo","skin":"png-one","capes":[{"id":"c","alias":"Cape","active":true,"image":"cape"}]}));
    assert!(
        !m.accept_accounts(&accounts("one")),
        "same account is no switch"
    );
    assert_eq!(m.preview_png.as_deref(), Some("png-one"));
    assert!(m.accept_accounts(&accounts("two")));
    assert_eq!(m.player_name, "Mika");
    assert_eq!(m.preview_png, None);
    assert!(m.profile_capes.is_empty());
    assert_eq!(m.active_cape, None);
}

// The view model's tests: the Catalog search and paging, the skin cards, capes and profile. They sit here, not in
// vx-ui-skin, which is held at its line cap.
mod page_model {
    use super::*;
    use serde_json::json;
    use vx_ui_skin::page::screenshot_fixture;

    #[test]
    fn catalog_sends_the_search_and_never_filters_locally() {
        let mut m = screenshot_fixture("20-skin-catalog");
        m.query = "  Frost  ".into();
        m.arms = "slim".into();
        assert_eq!(m.matching().len(), m.cards.len());
        assert_eq!(m.catalog_call().args[2], json!("Frost"));
        m.query = "x".repeat(120);
        assert_eq!(m.catalog_call().args[2], json!("x".repeat(80)));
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
    fn load_more_asks_for_the_next_page_and_keeps_every_loaded_card() {
        let mut m = Model::new();
        m.accept_catalog(&json!({"skins":[
                {"id":"1","name":"1"},{"id":"2","name":"2"},{"id":"3","name":"3"}
            ],"has_more":true,"next_offset":3}));
        assert!(m.can_load_more());
        let next = m.load_more().unwrap();
        assert_eq!(next.args[1], json!(3));
        assert!(m.more_loading);
        // While the page is on its way the chip cannot ask again.
        assert_eq!(m.load_more(), None);
        m.accept_catalog(
            &json!({"skins":[{"id":"4","name":"4"}],"has_more":false,"next_offset":4}),
        );
        m.more_loading = false;
        assert_eq!(m.visible_cards().len(), 4, "the new page is added below");
        assert_eq!(m.visible_cards()[3].name, "4");
        assert!(!m.can_load_more());
    }
    #[test]
    fn appended_pages_skip_cards_already_listed() {
        let mut m = Model::new();
        m.accept_catalog(
            &json!({"skins":[{"id":"1","name":"1"},{"id":"2","name":"2"}],"has_more":true}),
        );
        m.accept_catalog(
            &json!({"skins":[{"id":"2","name":"2"},{"id":"3","name":"3"}],"has_more":true}),
        );
        let ids: Vec<&str> = m.cards.iter().map(|c| c.id.as_str()).collect();
        assert_eq!(ids, vec!["1", "2", "3"]);
    }
    #[test]
    fn a_failed_further_page_keeps_the_cards_and_is_not_an_error_state() {
        let mut m = Model::new();
        m.accept_catalog(&json!({"skins":[{"id":"1","name":"1"}],"has_more":true}));
        assert!(m.load_more().is_some());
        m.accept_more_error();
        assert_eq!(m.state(), "ready");
        assert_eq!(m.visible_cards().len(), 1);
        assert!(
            m.can_load_more(),
            "the chip stays so the page can be asked again"
        );
    }
    #[test]
    fn my_skins_show_every_saved_skin_without_load_more() {
        let mut m = Model::new();
        m.set_view(View::Mine);
        m.accept_saved(&json!((1..=9)
            .map(|i| json!({"id": i.to_string(), "name": "S", "variant": "classic", "data": "x"}))
            .collect::<Vec<_>>()));
        assert_eq!(m.visible_cards().len(), 9);
        assert!(!m.can_load_more());
        assert_eq!(m.load_more(), None);
    }
    #[test]
    fn an_empty_search_result_says_so() {
        let mut m = Model::new();
        m.query = "nothing".into();
        m.accept_catalog(&json!({"skins":[],"has_more":false}));
        assert_eq!(m.status_message(), Some("No skins found for that search"));
        m.query.clear();
        m.accept_catalog(&json!({"skins":[],"has_more":false}));
        assert_eq!(m.status_message(), Some("No skins found"));
    }
}

mod content {
    use super::*;
    use serde_json::Value;
    use vx_ui_skin::content::Kind;
    use vx_ui_skin::page::Card;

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
    fn catalog_pages_append_under_the_cards_already_shown() {
        let mut m = Model::new();
        m.restart();
        assert_eq!(m.accept_content(Kind::Catalog, &catalog_page()), None);
        // A repeated page adds nothing, so the next one is asked for on its own.
        assert!(m.accept_content(Kind::Catalog, &catalog_page()).is_some());
        assert_eq!(m.cards.len(), 2, "the same ids are not listed twice");
        assert_eq!(m.visible_cards().len(), 2);
    }

    #[test]
    fn blank_pages_fetch_on_by_themselves_at_most_five_times_in_a_row() {
        let mut m = Model::new();
        m.restart();
        let blank = json!({"skins": [], "has_more": true, "next_offset": 24});
        for _ in 0..5 {
            assert!(m.accept_content(Kind::Catalog, &blank).is_some());
            assert!(m.more_loading);
        }
        assert_eq!(m.accept_content(Kind::Catalog, &blank), None);
        assert!(!m.more_loading);
        assert!(m.can_load_more(), "the chip stays for a manual try");
    }

    #[test]
    fn a_page_with_a_new_card_ends_the_blank_run() {
        let mut m = Model::new();
        m.restart();
        let blank = json!({"skins": [], "has_more": true});
        assert!(m.accept_content(Kind::Catalog, &blank).is_some());
        assert!(m.accept_content(Kind::Catalog, &catalog_page()).is_none());
        assert_eq!(m.blank_pages, 0);
    }

    #[test]
    fn missing_cape_textures_lists_only_capes_without_art() {
        let mut m = Model::new();
        m.accept_capes(&json!([{"id":"a","name":"A","url":"u1"},{"id":"b","name":"B","url":"u2"}]));
        m.capes[0].texture = Some("png".into());
        let todo = m.missing_cape_textures();
        assert_eq!(todo.len(), 1);
        assert_eq!(todo[0].0, 1);
        assert_eq!(todo[0].1.method, "skin_texture");
        assert_eq!(todo[0].1.args[1], json!("cape"));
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
