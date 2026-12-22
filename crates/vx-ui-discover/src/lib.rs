//! Discover page view model and bridge controller.
pub const ROUTE_ID: &str = "discover";
pub const ROUTE_TITLE: &str = "Discover";

pub mod bridge;
pub mod cascade;
pub mod controller;
pub mod filters;
pub mod fixtures;
pub mod install_confirm;
pub use vx_ui_discover_model as model;
mod project_page;
pub mod review;
mod tint;
pub mod view_model;

pub use bridge::*;
pub use controller::attach;
pub use filters::*;
pub use fixtures::*;
pub use model::*;
pub use view_model::*;

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn filter_labels_map_to_bridge_values() {
        assert_eq!(kind_from_label("Resource packs"), "resourcepack");
        assert_eq!(loader_from_label("NeoForge"), "neoforge");
        assert_eq!(source_from_label("Modrinth"), "modrinth");
        assert_eq!(sort_from_label("Recently updated"), "updated");
        assert_eq!(
            category_slug(&json!([{"slug":"magic","name":"Magic"}]), "Magic"),
            "magic"
        );
        assert_eq!(category_slug(&json!([]), "All categories"), "");
    }
    #[test]
    fn search_params_include_every_filter_and_source_ids() {
        let f = Filters {
            query: "iris".into(),
            kind: "mod".into(),
            source: "modrinth".into(),
            loader: "fabric".into(),
            mc_version: "1.21.1".into(),
            version_id: String::new(),
            category: "performance".into(),
            sort: "downloads".into(),
            instance_id: "i1".into(),
            show_incompatible: true,
            page: 2,
        };
        let (method, args) = f.search_call();
        assert_eq!(method, "search_content");
        assert_eq!(args[0]["sources"], json!(["modrinth"]));
        assert_eq!(args[0]["page"], json!(2));
        assert_eq!(args[0]["show_incompatible"], json!(true));
    }
    #[test]
    fn discover_opens_on_modrinth_and_searches_only_it() {
        let f = Filters::default();
        assert_eq!(f.source, "modrinth");
        let (method, args) = f.search_call();
        assert_eq!(method, "search_content");
        assert_eq!(args[0]["sources"], json!(["modrinth"]));
        // Leaving a Horizon instance also returns to Modrinth, not CurseForge.
        let mut f = Filters {
            source: "horizon".into(),
            loader: "horizon".into(),
            kind: "horizon_mod".into(),
            ..Filters::default()
        };
        f.set_instance(&Instance {
            id: "fabric".into(),
            name: "Lake".into(),
            loader: "Fabric".into(),
            mc_version: "1.21.1".into(),
            horizon: false,
        });
        assert_eq!(f.source, "modrinth");
    }
    #[test]
    fn horizon_instance_forces_horizon_search() {
        let mut f = Filters::default();
        f.set_instance(&Instance {
            id: "northstar".into(),
            name: "Northstar".into(),
            loader: "horizon".into(),
            mc_version: "1.21.4".into(),
            horizon: true,
        });
        let (method, args) = f.search_call();
        assert_eq!(method, "horizon_registry_search");
        assert_eq!(args[0], json!("northstar"));
        assert_eq!(args[2], json!("native-mod"));
        assert_eq!(args[4], json!("downloads"));
        assert_eq!(f.mc_version, "1.21.4");
    }
    #[test]
    fn parsing_handles_long_text_and_horizon_install_state() {
        let value = json!({"hits":[{"id":"a","title":"A very long project name","categories":[{"name":"Performance"}],"cannot":"blocked","installed":true}]});
        let parsed = parse_search(&value, true);
        // Horizon results carry no category: model.rs blanks it on purpose, like author.
        assert_eq!(parsed.items[0].category, "");
        assert_eq!(parsed.items[0].compatible, Some(false));
        assert!(parsed.items[0].installed);
        assert!(!parsed.items[0].can_install);
    }
    #[test]
    fn backend_lists_filter_snapshots_and_map_names() {
        assert_eq!(
            parse_release_versions(
                &json!({"versions":[{"id":"1.21","type":"release"},{"id":"24w01a","type":"snapshot"}]})
            ),
            vec!["1.21"]
        );
        assert_eq!(
            parse_categories(&json!([{"slug":"magic","name":"Magic"}])),
            vec!["All categories", "Magic"]
        );
        assert!(parse_instances(&json!({"instances":[{"id":"n","name":"Northstar","type":"horizon","mc_version":"1.21.4"}]}))[0].horizon);
    }
    #[test]
    fn pages_append_and_horizon_disables_paging() {
        let mut current = SearchResults {
            items: vec![ResultItem {
                id: "a".into(),
                ..Default::default()
            }],
            categories: parse_categories(&json!([])),
            has_more: true,
            total: 3,
            failed_sources: vec![],
        };
        append_page(
            &mut current,
            SearchResults {
                items: vec![ResultItem {
                    id: "b".into(),
                    ..Default::default()
                }],
                categories: parse_categories(&json!([{"slug":"magic","name":"Magic"}])),
                has_more: false,
                total: 3,
                failed_sources: vec![],
            },
        );
        assert_eq!(current.items.len(), 2);
        assert_eq!(current.categories, vec!["All categories", "Magic"]);
        assert!(!current.has_more);
        let mut filters = Filters::default();
        assert!(advance_page(&mut filters).is_some());
        filters.loader = "horizon".into();
        assert!(advance_page(&mut filters).is_none());
    }
    #[test]
    fn installed_marks_match_source_and_project_id() {
        let mut results = SearchResults {
            items: vec![ResultItem {
                id: "p1".into(),
                source: "modrinth".into(),
                ..Default::default()
            }],
            ..Default::default()
        };
        mark_installed(
            &mut results,
            &json!([{"present":true,"source":"modrinth","project_id":"p1"}]),
        );
        assert!(results.items[0].installed);
    }
    #[test]
    fn search_errors_are_not_empty_results() {
        let offline = json!({"hits":[],"errors":[{"source":"curseforge","code":"network","message":"offline"}]});
        let mut vm = DiscoverViewModel::default();
        vm.apply_search(Ok::<_, String>(parse_search(&offline, false)));
        assert_eq!(vm.result_state, ResultState::Error);
        assert_eq!(vm.error_source, "CurseForge");

        let empty = json!({"hits":[],"errors":[]});
        vm.apply_search(Ok::<_, String>(parse_search(&empty, false)));
        assert_eq!(vm.result_state, ResultState::Empty);

        vm.filters.source = "modrinth".into();
        vm.apply_search(Err::<SearchResults, _>("backend down"));
        assert_eq!(vm.result_state, ResultState::Error);
        assert_eq!(vm.error_source, "Modrinth");
    }
    #[test]
    fn compatibility_and_number_formatting_are_stable() {
        let values = vec![
            ResultItem {
                compatible: Some(false),
                ..Default::default()
            },
            ResultItem {
                compatible: Some(true),
                ..Default::default()
            },
        ];
        assert_eq!(filter_compatible(&values, false).len(), 1);
        assert_eq!(filter_compatible(&values, true).len(), 2);
        assert_eq!(format_downloads(1_240_000), "1.2M");
        assert_eq!(relative_time_from_seconds(7200), "2h ago");
    }
}
