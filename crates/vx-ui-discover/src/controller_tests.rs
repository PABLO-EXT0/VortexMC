//! Tests for the Discover controller.
use super::*;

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
    let pictures: HashMap<String, Option<Picture>> = HashMap::new();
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
