//! Quick Play integration checks used by the launch bridge.
mod common;

use common::Env;
use serde_json::json;
use std::sync::Arc;
use vx_content::home_servers::HomeServers;
use vx_content::quickplay::QuickPlay;
use vx_content::servers::Servers;

fn quickplay(env: &Env) -> QuickPlay {
    let active = env.active.clone();
    QuickPlay {
        worlds: env.worlds.clone(),
        servers: Arc::new(Servers::new(
            env.instances.clone(),
            Arc::new(move |id| active.lock().unwrap().iter().any(|x| x == id)),
        )),
        home_servers: Arc::new(HomeServers::new(env.paths.root.join("home_servers.json"))),
    }
}

#[test]
fn explicit_server_address_is_normalized_and_does_not_need_a_saved_entry() {
    let env = Env::new();
    let quick = quickplay(&env);
    let id = Env::id(&env.a);
    let resolve = |address| {
        let req = json!({"kind":"server", "address":address, "index":999});
        quick.resolve(&id, req.as_object().unwrap()).unwrap()
    };

    assert_eq!(
        resolve(" play.example.org ")["multiplayer"],
        "play.example.org:25565"
    );
    assert_eq!(
        resolve("[2001:db8::1]:25570")["multiplayer"],
        "[2001:db8::1]:25570"
    );
    let bad = json!({"kind":"server", "address":"bad host"});
    assert_eq!(
        quick
            .resolve(&id, bad.as_object().unwrap())
            .unwrap_err()
            .code,
        "validation"
    );
}

#[test]
fn server_quick_play_without_an_address_uses_the_saved_server_index() {
    let env = Env::new();
    let quick = quickplay(&env);
    let id = Env::id(&env.a);
    let empty = json!({"kind":"server", "index":0});
    assert_eq!(
        quick
            .resolve(&id, empty.as_object().unwrap())
            .unwrap_err()
            .code,
        "validation",
        "an absent saved server must not silently become a direct target"
    );
}
