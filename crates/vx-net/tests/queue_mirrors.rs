//! The download queue keeps backup links: an old database gets the `mirrors` column, and rows read back their links.

use std::path::PathBuf;
use std::sync::Arc;
use vx_net::queue::{DownloadQueue, HostOk, Tracked};

fn host_ok() -> HostOk {
    Arc::new(|u: &str| {
        u.starts_with("https://cdn.example/") || u.starts_with("https://mirror.example/")
    })
}

#[test]
fn an_old_database_gets_the_mirrors_column_and_keeps_its_rows() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("data");
    std::fs::create_dir_all(root.join("shared")).unwrap();
    let db: PathBuf = dir.path().join("downloads.db");
    // the schema written before backup links existed
    {
        let con = rusqlite::Connection::open(&db).unwrap();
        con.execute_batch(
            "CREATE TABLE downloads (
                dest TEXT PRIMARY KEY, url TEXT NOT NULL, size INTEGER, algo TEXT, digest TEXT, state TEXT NOT NULL,
                bytes_done INTEGER NOT NULL DEFAULT 0, etag TEXT, owner TEXT, grp TEXT, error TEXT,
                created REAL NOT NULL, updated REAL NOT NULL);
             INSERT INTO downloads VALUES ('shared/old.jar', 'https://cdn.example/old.jar', NULL, NULL, NULL,
                'queued', 0, NULL, 'Mods', 'g1', NULL, 1.0, strftime('%s','now'));",
        )
        .unwrap();
    }
    let q = DownloadQueue::new(&db, &root, None, Some(host_ok()));
    let rows = q.rows();
    assert_eq!(rows.len(), 1);
    assert!(rows[0].mirrors.is_empty());

    let tracked = Tracked {
        url: "https://cdn.example/new.jar".into(),
        dest: root.join("shared").join("new.jar"),
        size: Some(3),
        algo: None,
        digest: None,
        mirrors: vec![
            "https://mirror.example/new.jar".into(),
            "https://evil.example/new.jar".into(),
        ],
    };
    q.track(&[tracked], "Mods", None);
    // a second open must not fail on the column that now exists
    let q = DownloadQueue::new(&db, &root, None, Some(host_ok()));
    let mut rows = q.rows();
    rows.sort_by(|a, b| a.dest.cmp(&b.dest));
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].dest, "shared/new.jar");
    // the link that fails the host check is dropped when the row is read
    assert_eq!(
        rows[0].mirrors,
        vec!["https://mirror.example/new.jar".to_string()]
    );
    assert_eq!(rows[1].dest, "shared/old.jar");
    assert!(rows[1].mirrors.is_empty());
}
