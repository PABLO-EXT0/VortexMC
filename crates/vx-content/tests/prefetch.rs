//! test_prefetch.py and test_perf_feel.py through the real content services: a hover warms what the click then reads.

mod contentfx;

use contentfx::*;
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::{Duration, Instant};
use vx_content::mods::manager::Mods;
use vx_content::mods::updates::ModUpdates;
use vx_net::prefetch::Prefetcher;

const VERSIONS: &str = "/v2/project/AAA/version";

macro_rules! world {
    () => {{
        let Some(s) = fake::FakeServer::start() else {
            return;
        };
        build(s, true)
    }};
}

fn make(w: &World, host_ok: fn(&str) -> bool) -> (Arc<Prefetcher>, ModUpdates) {
    let trash = Arc::new(vx_content::trash::Trash::new(
        Arc::new(w.ctx.paths.clone()),
        Arc::new(vx_core::audit::AuditLog::new(w.ctx.paths.audit_file())),
        || json!({"keep_days": 7, "max_mb": 64}),
        None,
        |_| false,
    ));
    let mods = Mods::new(
        w.instances.clone(),
        w.content.store.clone(),
        w.content.snapshots.clone(),
        Arc::new(|_| false),
        trash,
    );
    let updates = || ModUpdates {
        content: w.content.clone(),
        mods: mods.clone(),
    };
    let p = Prefetcher::new(Arc::new(|| json!({"prefetch": true, "lite": false})));
    vx_content::services::wire_prefetch(&p, updates(), host_ok);
    (p, updates())
}

fn settle(p: &Prefetcher) {
    let end = Instant::now() + Duration::from_secs(10);
    loop {
        let s = p.stats();
        if s["started"] == s["done"] && s["started"].as_u64() >= Some(1) {
            return;
        }
        assert!(Instant::now() < end, "prefetch never finished: {s}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn hits(w: &World) -> i64 {
    w.server.hits(VERSIONS)
}

fn discover(mc: &str) -> Value {
    json!({"source": "modrinth", "project_id": "AAA", "kind": "mod", "mc_version": mc, "loader": "fabric"})
}

#[test]
fn a_hover_warms_the_cache_the_real_page_then_uses() {
    let w = world!();
    publish_alpha(&w, vec![]);
    let (p, _) = make(&w, |_| true);
    p.request("discover", &discover("1.21.1")).unwrap();
    settle(&p);
    assert_eq!(hits(&w), 1);
    let found = w
        .content
        .versions("modrinth", "AAA", "mod", "1.21.1", "fabric", false)
        .unwrap();
    assert!(!found.is_empty());
    assert_eq!(hits(&w), 1, "the page was served from the prefetched cache");
}

#[test]
fn unlisted_hosts_are_never_called() {
    let w = world!();
    publish_alpha(&w, vec![]);
    let (p, _) = make(&w, |_| false);
    p.request("discover", &discover("1.21.1")).unwrap();
    settle(&p);
    assert_eq!(hits(&w), 0);
}

#[test]
fn an_instance_hover_warms_the_update_lookup() {
    let w = world!();
    publish_alpha(&w, vec![]);
    // what installing version a1 asks for (mods.rs `publish`)
    w.server.file("/cdn/AAA-1.0.jar", &jar());
    let host = w.server.base.clone();
    w.server
        .file("/v2/version/a1", &j(mver("a1", "AAA", "1.0", &host).json()));
    run_install(&w, "modrinth", "AAA", "mod", "a1", "", false, None).unwrap();
    let (p, updates) = make(&w, |_| true);
    let id = w.instance["id"].as_str().unwrap();
    p.request("instance", &json!({"id": id})).unwrap();
    settle(&p);
    let after_hover = hits(&w);
    updates.check(id, &["mod"]).unwrap();
    assert_eq!(
        hits(&w),
        after_hover,
        "opening the page reuses what the hover fetched"
    );
}

/// test_perf_feel.py: with a slow site, the open after a hover is much faster than a cold one.
#[test]
fn a_prefetched_result_opens_much_faster_than_a_cold_one() {
    let w = world!();
    publish_alpha(&w, vec![]);
    w.server.latency(0.15);
    let (p, _) = make(&w, |_| true);
    let open = |mc: &str| {
        let t = Instant::now();
        w.content
            .versions("modrinth", "AAA", "mod", mc, "fabric", false)
            .unwrap();
        t.elapsed()
    };
    let cold = open("1.21.1");
    p.request("discover", &discover("1.20.1")).unwrap();
    settle(&p);
    let warm = open("1.20.1");
    println!("cold {cold:?} -> prefetched {warm:?}");
    assert!(warm * 3 < cold, "cold {cold:?}, warm {warm:?}");
}
