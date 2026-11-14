//! test_hardening.py, "hosts and redirects": the exact URL lists of the Python tests, checked against the Rust host rules
//! and against Python's own answers. A separate test binary, so the loopback switch (a global) stays off here.

use vx_net::hosts::{allow_loopback_for_tests, trusted_url, url_allowed};

const TRUSTED: [&str; 6] = [
    "https://cdn.modrinth.com/a.jar",
    "https://piston-data.mojang.com/x",
    "https://github.com/a/b",
    "https://edge.forgecdn.net/f.jar",
    "https://maven.fabricmc.net/x.jar",
    "https://repo1.maven.org/x.jar",
];
// Python also passes None and 5: Rust takes a &str, so those two cannot be written (N/A in the case map).
const REFUSED: [&str; 6] = [
    "https://cdn.modrinth.com.evil.io/a.jar",
    "https://evilmodrinth.com/a",
    "ftp://github.com/x",
    "https://user@evil.io/github.com",
    "https://127.0.0.1/x",
    "",
];

#[test]
fn trusted_sites_pass() {
    for u in TRUSTED {
        assert!(url_allowed(u), "{u}");
    }
}

#[test]
fn everything_else_is_refused() {
    allow_loopback_for_tests(false);
    for u in REFUSED {
        assert!(trusted_url(u).is_err(), "{u}");
    }
}

#[test]
fn plain_http_to_a_trusted_site_moves_to_https() {
    allow_loopback_for_tests(false);
    assert_eq!(
        trusted_url("http://files.minecraftforge.net/maven/x.jar").unwrap(),
        "https://files.minecraftforge.net/maven/x.jar"
    );
    assert!(trusted_url("http://evil.io/x.jar").is_err());
}

#[test]
fn loopback_exception_cannot_be_turned_on_from_outside() {
    // Python: the env var ALLOW_LOOPBACK_FOR_TESTS=1 changes nothing. Rust reads no environment variable at all.
    std::env::set_var("ALLOW_LOOPBACK_FOR_TESTS", "1");
    allow_loopback_for_tests(false);
    assert!(!url_allowed("http://127.0.0.1:1/x"));
}

#[test]
fn the_lists_agree_with_python() {
    let Some(mut o) = vx_core::testing::Oracle::start() else {
        return;
    };
    let mut urls: Vec<&str> = TRUSTED.to_vec();
    urls.extend(REFUSED);
    urls.extend([
        "http://files.minecraftforge.net/maven/x.jar",
        "http://evil.io/x.jar",
        "http://127.0.0.1:1/x",
    ]);
    let py = o.call(serde_json::json!({"op": "url_checks", "urls": urls}));
    for (u, want) in urls.iter().zip(py.as_array().unwrap()) {
        let res = match trusted_url(u) {
            Ok(v) => serde_json::json!({"ok": v}),
            Err(e) => serde_json::json!({"err": e.message}),
        };
        assert_eq!(res, want["trusted_url"], "{u}");
        assert_eq!(url_allowed(u), want["allowed"], "{u}");
    }
}

/// test_hardening_runtime.py::test_the_user_agent_names_the_project_when_a_repo_is_set
#[test]
fn the_user_agent_names_the_project_when_a_repo_is_set() {
    assert!(vx_net::net::USER_AGENT.starts_with("VortexMC/"));
    let home = vx_core::release_info::project_url();
    assert_eq!(
        home,
        if vx_core::release_info::UPDATE_REPO.is_empty() {
            String::new()
        } else {
            format!("https://github.com/{}", vx_core::release_info::UPDATE_REPO)
        }
    );
    assert_eq!(vx_net::net::USER_AGENT.contains(&home), !home.is_empty());
}
