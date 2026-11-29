//! The cutover golden diff (CUTOVER.md section 2), run by hand: every recorded Python reply is asked of the Rust app in
//! the same order on a fresh data folder, and each difference is listed. Record fresh replies first, then run with no
//! network so nothing can leave the machine:
//!
//!   python tools/rust_ledger/record_golden.py --out <dir>
//!   VX_GOLDEN_DIR=<dir> unshare -rn cargo test -p vx-shell --no-default-features --test golden_diff -- --ignored --nocapture
//!
//! Without `VX_GOLDEN_DIR` the stored recordings in tests/golden_bridge are used.

use serde_json::{json, Value};

fn norm(v: &Value, home: &str, user: &str) -> Value {
    match v {
        Value::Object(m) => Value::Object(
            m.iter()
                .map(|(k, x)| {
                    let t = [
                        "started", "finished", "created", "updated", "time", "at", "ts", "mtime",
                    ]
                    .contains(&k.as_str())
                        && x.is_number();
                    (
                        k.clone(),
                        if t {
                            json!("<time>")
                        } else {
                            norm(x, home, user)
                        },
                    )
                })
                .collect(),
        ),
        Value::Array(a) => Value::Array(a.iter().map(|x| norm(x, home, user)).collect()),
        Value::String(s) => Value::String(s.replace(home, "<HOME>").replace(user, "<USER_HOME>")),
        other => other.clone(),
    }
}

/// The first place two replies differ, as `path: python != rust`.
fn first_difference(want: &Value, got: &Value, at: &str) -> String {
    match (want, got) {
        (Value::Object(a), Value::Object(b)) => {
            for k in a.keys().chain(b.keys()) {
                if a.get(k) != b.get(k) {
                    let none = json!("<absent>");
                    return first_difference(
                        a.get(k).unwrap_or(&none),
                        b.get(k).unwrap_or(&none),
                        &format!("{at}.{k}"),
                    );
                }
            }
        }
        (Value::Array(a), Value::Array(b)) if a.len() == b.len() => {
            for (i, (x, y)) in a.iter().zip(b).enumerate() {
                if x != y {
                    return first_difference(x, y, &format!("{at}[{i}]"));
                }
            }
        }
        _ => {}
    }
    let cut = |v: &Value| v.to_string().chars().take(160).collect::<String>();
    format!("{at}: python {} != rust {}", cut(want), cut(got))
}

#[test]
#[ignore = "cutover audit, run by hand with no network"]
fn every_recorded_reply() {
    let root = vx_core::testing::repo_root();
    let dir = std::env::var("VX_GOLDEN_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|_| root.join("tests/golden_bridge"));
    let tmp = tempfile::tempdir().unwrap();
    let (home, user) = (tmp.path().join("home"), tmp.path().join("user"));
    std::fs::create_dir_all(&user).unwrap();
    for var in [
        "XDG_DATA_HOME",
        "XDG_CONFIG_HOME",
        "XDG_CACHE_HOME",
        "VORTEXMC_HOME",
        "VORTEX_OWNER_GATE",
    ] {
        std::env::remove_var(var);
    }
    std::env::set_var("HOME", &user);
    std::env::set_var("USER", "vxtester");
    std::env::set_var("LOGNAME", "vxtester");
    std::env::set_var("PATH", tmp.path().join("no-programs")); // never a file manager or a browser
    std::env::set_var("VORTEX_MS_LOGIN", "0");
    std::env::set_var("VORTEXMC_TOKEN_STORE", "memory");
    vx_net::net::set_no_retry_for_tests(true);
    // the app makes every call from inside its runtime (native.rs); handlers that fetch need one
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let _in_runtime = runtime.enter();
    let app = vx_shell::app::App::build(
        vx_core::context::AppContext::create(Some(home.clone())).unwrap(),
    );
    let rows: Vec<Value> = serde_json::from_str(
        &std::fs::read_to_string(root.join("docs/rust-rewrite/ledger/api.json")).unwrap(),
    )
    .unwrap();
    let (home_s, user_s) = (home.to_string_lossy(), user.to_string_lossy());
    let (mut methods, mut cases, mut same) = (0, 0, 0);
    let mut differences = vec![];
    for row in rows {
        let name = row["id"].as_str().unwrap().split_once('/').unwrap().1;
        let name = name.split('#').next().unwrap();
        let Ok(text) = std::fs::read_to_string(dir.join(format!("{name}.json"))) else {
            continue;
        };
        methods += 1;
        for c in serde_json::from_str::<Vec<Value>>(&text).unwrap() {
            cases += 1;
            let got = vx_shell::dispatch::dispatch(
                &app.registry,
                name,
                c["args"].as_array().unwrap().clone(),
            );
            let got = norm(&got, &home_s, &user_s);
            if got == c["response"] {
                same += 1;
            } else {
                // a reply that failed on one side only is shown with its error
                let error = got.get("error").filter(|_| c["response"]["ok"] == true);
                differences.push(format!(
                    "{name} [{}] {}{}",
                    c["case"].as_str().unwrap_or(""),
                    first_difference(&c["response"], &got, ""),
                    error
                        .map(|e| format!(" (rust error {e})"))
                        .unwrap_or_default()
                ));
            }
        }
    }
    println!(
        "golden diff: {methods} methods, {cases} cases, {same} identical, {} different",
        differences.len()
    );
    for d in &differences {
        println!("DIFF {d}");
    }
}
