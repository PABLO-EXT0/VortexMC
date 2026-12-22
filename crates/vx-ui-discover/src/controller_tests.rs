//! Tests for the Discover controller.
use super::*;
use crate::cascade::category_menu;
use crate::Filters;
use serde_json::json;

fn inst(id: &str, name: &str) -> Instance {
    Instance {
        id: id.into(),
        name: name.into(),
        loader: "fabric".into(),
        mc_version: "1.21.1".into(),
        horizon: false,
    }
}

#[test]
fn duplicate_names_get_distinct_labels_that_map_to_their_own_id() {
    let items = [
        inst("a", "1.21.1 Fabric"),
        inst("b", "1.21.1 Fabric"),
        inst("c", "Lake"),
    ];
    let labels = unique_labels(&items);
    assert_eq!(labels, ["1.21.1 Fabric", "1.21.1 Fabric (2)", "Lake"]);
    let c = Ctl {
        instances: items.to_vec(),
        labels: labels
            .into_iter()
            .zip(items.iter().map(|i| i.id.clone()))
            .collect(),
        ..Ctl::default()
    };
    assert_eq!(instance_for_label(&c, "1.21.1 Fabric (2)").unwrap().id, "b");
    assert_eq!(instance_for_label(&c, "1.21.1 Fabric").unwrap().id, "a");
    assert!(instance_for_label(&c, "Missing").is_none());
}

#[test]
fn generated_label_does_not_collide_with_a_real_name() {
    let items = [inst("a", "X"), inst("b", "X (2)"), inst("c", "X")];
    let labels = unique_labels(&items);
    assert_eq!(labels[0], "X");
    assert_eq!(labels[1], "X (2)");
    assert_eq!(labels[2], "X (3)");
}

#[test]
fn an_icon_that_is_not_an_http_url_is_never_opened_as_a_file() {
    // Even a path that exists on disk stays blank: only http(s) URLs go through the icon fetch.
    let pictures: HashMap<String, Option<icon_load::Icon>> = HashMap::new();
    for icon in [
        "/etc/hosts",
        "\\\\host\\share\\x.png",
        "file:///etc/hosts",
        "data:image/png;base64,AAAA",
    ] {
        let item = ResultItem {
            icon: icon.into(),
            ..Default::default()
        };
        assert_eq!(row(&item, &pictures, None).icon.size().width, 0, "{icon}");
    }
    assert!(is_url("https://cdn.modrinth.com/a.png"));
}

#[test]
fn picking_a_forge_instance_sets_the_loader_filter() {
    let mut filters = Filters::default();
    let forge = Instance {
        loader: "Forge".into(),
        ..inst("f", "Sky Factory")
    };
    filters.set_instance(&forge);
    assert_eq!(filters.loader, "forge");
    assert_eq!(filters.source, "modrinth");
    // Vanilla has no loader menu entry: the loader already chosen stays.
    let vanilla = Instance {
        loader: "Vanilla".into(),
        ..inst("v", "Plain")
    };
    filters.set_instance(&vanilla);
    assert_eq!(filters.loader, "forge");
}

#[test]
fn leaving_horizon_moves_loader_and_source_back_to_modrinth() {
    let mut c = Ctl::default();
    c.vm.filters.loader = "horizon".into();
    c.vm.filters.source = "horizon".into();
    c.vm.filters.kind = "horizon_mod".into();
    // Content -> Mods while in Horizon mode: the view model has already taken the new kind.
    c.vm.filters.kind = "mod".into();
    cascade_horizon(&mut c, "content", "Mods");
    assert_eq!(c.vm.filters.loader, "fabric");
    assert_eq!(c.vm.filters.source, "modrinth");
    assert!(!c.vm.filters.horizon());
    // Loader -> Horizon sets the Horizon content and source.
    cascade_horizon(&mut c, "loader", "Horizon");
    assert!(c.vm.filters.horizon());
    assert_eq!(c.vm.filters.source, "horizon");
}

#[test]
fn category_menu_lists_only_the_names_the_source_has() {
    let rows = json!([
        {"slug": "magic", "name": "Magic", "sources": ["modrinth", "curseforge"]},
        {"slug": "library-api", "name": "API and Library", "sources": ["curseforge"]}
    ]);
    assert_eq!(
        category_menu(&rows, "curseforge"),
        ["All categories", "Magic", "API and Library"]
    );
    assert_eq!(
        category_menu(&rows, "modrinth"),
        ["All categories", "Magic"]
    );
    // The pick is sent as the slug the source uses, not a lowercased label.
    assert_eq!(category_slug(&rows, "API and Library"), "library-api");
}
