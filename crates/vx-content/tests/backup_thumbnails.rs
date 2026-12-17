//! Coverage for the base64 world thumbnail added to backup listings.
mod common;

use base64::Engine;
use common::*;
use serde_json::{json, Value};

fn backup(env: &Env, folder: &str) -> Value {
    let task = env.task();
    let made = env
        .backups
        .create_world(&Env::id(&env.a), &json!(folder), &*task)
        .unwrap();
    env.backups
        .list(&Env::id(&env.a))
        .unwrap()
        .into_iter()
        .find(|row| row["id"] == made["id"])
        .unwrap()
}

#[test]
fn backup_listing_encodes_small_png_icons_and_ignores_invalid_or_oversized_icons() {
    let env = Env::new();
    let png = [b"\x89PNG\r\n\x1a\n".as_slice(), b"thumbnail bytes"].concat();

    let valid = env.w(&env.a, "Valid");
    std::fs::write(valid.join("icon.png"), &png).unwrap();
    let row = backup(&env, "Valid");
    assert_eq!(
        row["thumbnail"],
        base64::engine::general_purpose::STANDARD.encode(&png)
    );

    let invalid = env.w(&env.a, "Invalid");
    std::fs::write(invalid.join("icon.png"), b"not a PNG").unwrap();
    assert_eq!(backup(&env, "Invalid")["thumbnail"], Value::Null);

    let oversized = env.w(&env.a, "Oversized");
    std::fs::write(oversized.join("icon.png"), vec![0x55; 2 * 1024 * 1024 + 1]).unwrap();
    assert_eq!(backup(&env, "Oversized")["thumbnail"], Value::Null);
}

#[test]
fn instance_backups_have_no_world_thumbnail() {
    let env = Env::new();
    let made = env
        .backups
        .create_instance(&Env::id(&env.a), &*env.task())
        .unwrap();
    let row = env
        .backups
        .list(&Env::id(&env.a))
        .unwrap()
        .into_iter()
        .find(|row| row["id"] == made["id"])
        .unwrap();
    assert_eq!(row["kind"], "instance");
    assert_eq!(row["thumbnail"], Value::Null);
}
