//! Favourite capes: the list is stored next to the other account files and survives a restart.
use vx_game::accounts::cape_favourites::CapeFavourites;
use vx_game::accounts::skin_catalog::CAPES;

#[test]
fn a_favourite_cape_is_kept_across_a_restart_and_can_be_removed() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("cape_favourites.json");
    let first = CapeFavourites::new(&path);
    assert_eq!(first.list(), serde_json::json!([]));
    let (cape, _, _) = CAPES[0];
    assert_eq!(first.set(cape, true).unwrap(), serde_json::json!([cape]));
    // A second instance reads the same file, as after a restart.
    let second = CapeFavourites::new(&path);
    assert_eq!(second.list(), serde_json::json!([cape]));
    assert_eq!(second.set(cape, false).unwrap(), serde_json::json!([]));
    assert_eq!(CapeFavourites::new(&path).list(), serde_json::json!([]));
}

#[test]
fn adding_the_same_cape_twice_keeps_one_entry_and_keeps_order() {
    let d = tempfile::tempdir().unwrap();
    let favs = CapeFavourites::new(d.path().join("cape_favourites.json"));
    let (a, _, _) = CAPES[0];
    let (b, _, _) = CAPES[1];
    favs.set(a, true).unwrap();
    favs.set(b, true).unwrap();
    assert_eq!(favs.set(a, true).unwrap(), serde_json::json!([a, b]));
    // Removing an id that is not stored is not an error.
    assert_eq!(
        favs.set(CAPES[2].0, false).unwrap(),
        serde_json::json!([a, b])
    );
}

#[test]
fn ids_outside_the_cape_catalog_are_refused_and_never_stored() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("cape_favourites.json");
    let favs = CapeFavourites::new(&path);
    let err = favs.set("../../etc/passwd", true).unwrap_err();
    assert_eq!(err.message, "That cape is not in the catalog");
    assert!(!path.exists());
    // A hand-edited file with an unknown id is read without it.
    let (cape, _, _) = CAPES[0];
    std::fs::write(&path, serde_json::json!(["nope", cape, 7]).to_string()).unwrap();
    assert_eq!(favs.list(), serde_json::json!([cape]));
}

#[test]
fn a_damaged_file_reads_as_no_favourites_and_is_replaced_on_the_next_save() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("cape_favourites.json");
    std::fs::write(&path, "{not json").unwrap();
    let favs = CapeFavourites::new(&path);
    assert_eq!(favs.list(), serde_json::json!([]));
    let (cape, _, _) = CAPES[0];
    assert_eq!(favs.set(cape, true).unwrap(), serde_json::json!([cape]));
}
