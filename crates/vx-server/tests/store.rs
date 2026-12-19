//! The servers folder on disk: save, list, settings (properties kept as they were), delete. No network.

use serde_json::{json, Map, Value};
use vx_server::kind::ServerKind;
use vx_server::manifest::ServerManifest;
use vx_server::store::{ServerStore, Settings, PROPERTIES};

fn manifest(id: &str, name: &str) -> ServerManifest {
    ServerManifest {
        id: id.into(),
        name: name.into(),
        kind: ServerKind::Vanilla,
        mc_version: "1.21.4".into(),
        build: String::new(),
        port: 25565,
        ram_mb: 2048,
        offline: false,
        created: 1.0,
        java_major: 21,
    }
}

fn map(v: Value) -> Map<String, Value> {
    v.as_object().unwrap().clone()
}

#[test]
fn save_list_and_get_round_trip() {
    let d = tempfile::tempdir().unwrap();
    let store = ServerStore::new(d.path().join("servers"));
    store.save(&manifest("beta", "Beta")).unwrap();
    store.save(&manifest("alpha", "alpha world")).unwrap();
    let names: Vec<String> = store.list().into_iter().map(|m| m.name).collect();
    assert_eq!(
        names,
        ["alpha world", "Beta"],
        "sorted by name, not case-sensitive"
    );
    assert_eq!(store.get("beta").unwrap(), manifest("beta", "Beta"));
    assert_eq!(store.get("nope").unwrap_err().code, "not_found");
    assert_eq!(store.get("../etc").unwrap_err().code, "not_found");
}

#[test]
fn a_damaged_or_foreign_folder_is_skipped() {
    let d = tempfile::tempdir().unwrap();
    let root = d.path().join("servers");
    let store = ServerStore::new(&root);
    store.save(&manifest("good", "Good")).unwrap();
    std::fs::create_dir_all(root.join("broken")).unwrap();
    std::fs::write(root.join("broken").join("server.json"), "{not json").unwrap();
    std::fs::create_dir_all(root.join("Not_A_Valid_Id")).unwrap();
    std::fs::write(root.join("loose.txt"), "x").unwrap();
    let ids: Vec<String> = store.list().into_iter().map(|m| m.id).collect();
    assert_eq!(ids, ["good"]);
}

#[test]
fn a_missing_root_lists_nothing() {
    let d = tempfile::tempdir().unwrap();
    assert!(ServerStore::new(d.path().join("never")).list().is_empty());
}

#[test]
fn name_collisions_are_refused_before_any_file_is_written() {
    let d = tempfile::tempdir().unwrap();
    let store = ServerStore::new(d.path());
    store.save(&manifest("my-world", "My World")).unwrap();
    assert_eq!(store.next_id("My World").unwrap_err().code, "validation");
    assert_eq!(store.next_id("My  World!").unwrap_err().code, "validation");
    assert_eq!(store.next_id("Fresh Start").unwrap(), "fresh-start");
    assert_eq!(store.next_id("!!!").unwrap_err().code, "validation");
}

#[test]
fn a_reserved_folder_is_owned_by_its_first_create() {
    let d = tempfile::tempdir().unwrap();
    let store = ServerStore::new(d.path().join("servers"));
    store.reserve_dir("my-world", "My World").unwrap();
    std::fs::write(store.dir("my-world").unwrap().join("first.txt"), b"x").unwrap();
    // a second create of the same name is refused, and the first create's folder is left alone
    let err = store.reserve_dir("my-world", "My World").unwrap_err();
    assert_eq!(err.code, "validation");
    assert!(store.dir("my-world").unwrap().join("first.txt").exists());
}

#[test]
fn settings_keep_the_properties_file_the_person_edited() {
    let d = tempfile::tempdir().unwrap();
    let store = ServerStore::new(d.path());
    store.save(&manifest("world", "World")).unwrap();
    let props = d.path().join("world").join(PROPERTIES);
    std::fs::write(
        &props,
        "#Minecraft server properties\nview-distance=12\nserver-port=25565\nonline-mode=true\n",
    )
    .unwrap();

    let s = Settings::from_map(&map(
        json!({"port": 25570, "offline": true, "motd": "Hi \\ there", "max_players": 12}),
    ))
    .unwrap();
    let m = store.update("world", &s).unwrap();
    assert_eq!((m.port, m.offline, m.ram_mb), (25570, true, 2048));

    let text = std::fs::read_to_string(&props).unwrap();
    assert_eq!(
        text,
        "#Minecraft server properties\nview-distance=12\nserver-port=25570\nonline-mode=false\nmotd=Hi \\\\ there\nmax-players=12\n"
    );
    let back = store.get("world").unwrap();
    assert_eq!(back.port, 25570);
    assert!(back.offline);
}

#[test]
fn ram_only_changes_the_manifest_not_the_properties() {
    let d = tempfile::tempdir().unwrap();
    let store = ServerStore::new(d.path());
    store.save(&manifest("world", "World")).unwrap();
    let s = Settings::from_map(&map(json!({"ram_mb": 4096}))).unwrap();
    let m = store.update("world", &s).unwrap();
    assert_eq!(m.ram_mb, 4096);
    assert!(!d.path().join("world").join(PROPERTIES).exists());
}

#[test]
fn settings_refuse_unknown_keys_and_bad_values() {
    assert_eq!(
        Settings::from_map(&map(json!({"prot": 1})))
            .unwrap_err()
            .code,
        "validation"
    );
    assert!(Settings::from_map(&map(json!({"port": 0}))).is_err());
    assert!(Settings::from_map(&map(json!({"ram_mb": 128}))).is_err());
    assert!(Settings::from_map(&map(json!({"offline": "yes"}))).is_err());
    assert!(Settings::from_map(&map(json!({"motd": "a\nb"}))).is_err());
    assert!(Settings::from_map(&map(json!({"max_players": 1.5}))).is_err());
    assert_eq!(
        Settings::from_map(&map(json!({}))).unwrap(),
        Settings::default()
    );
}

#[test]
fn delete_removes_the_folder_and_only_that() {
    let d = tempfile::tempdir().unwrap();
    let store = ServerStore::new(d.path());
    store.save(&manifest("gone", "Gone")).unwrap();
    store.save(&manifest("kept", "Kept")).unwrap();
    store.delete("gone").unwrap();
    assert!(!d.path().join("gone").exists());
    assert!(d.path().join("kept").exists());
    assert_eq!(store.delete("gone").unwrap_err().code, "not_found");
    assert_eq!(store.delete("../kept").unwrap_err().code, "not_found");
}
