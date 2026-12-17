//! The VortexMC layout's Horizon page: the Overview tab (setup, every Horizon instance with its health, version and
//! alerts, disk use) and the message for a Horizon download that cannot be reached. It reads only: nothing here
//! builds or downloads. The other layouts keep `runtime::snap` as it is.

use super::{al, fmt_bytes, prepare, runtime, st, tc, tr, tw};
use crate::bridge::ApiError;
use crate::pages::port::Api;
use crate::pages::snap::{card, ActSpec, NoticeSpec, RowSpec, Snap};
use serde_json::{json, Value};

/// One Horizon instance and what was read about it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Entry {
    pub instance: Value,
    /// `horizon_native_view`; Native instances only.
    pub view: Option<Value>,
    pub findings: Vec<Value>,
    /// Why the instance could not be read.
    pub error: String,
}

impl Entry {
    fn native(&self) -> bool {
        st(&self.instance, "horizon_channel") == "native"
    }
}

/// Read the instance list first so the overview can draw immediately.
pub fn gather(api: &dyn Api) -> Result<Vec<Entry>, ApiError> {
    let list = api.call("list_instances", vec![])?;
    Ok(al(&list, "instances")
        .iter()
        .filter(|i| i["type"] == "horizon")
        .map(|i| Entry {
            instance: i.clone(),
            ..Entry::default()
        })
        .collect())
}

/// Read the details of one listed instance. Errors remain attached to its row.
pub fn enrich(api: &dyn Api, e: &mut Entry) {
    let id = json!(st(&e.instance, "id"));
    if e.native() {
        match api.call("horizon_native_view", vec![id.clone()]) {
            Ok(v) => e.view = Some(v),
            Err(x) => e.error = x.message,
        }
    }
    match api.call("check_health", vec![id]) {
        Ok(r) => e.findings = al(&r, "findings").to_vec(),
        Err(x) => e.error = x.message,
    }
}

/// The message for a download source that did not answer (offline, or the release is gone).
pub fn unreachable(error: &str) -> NoticeSpec {
    NoticeSpec {
        kind: "warning".into(),
        title: tr("horizon.download_unavailable"),
        body: tw("horizon.download_unavailable_body", &[("error", error)]),
        ..NoticeSpec::default()
    }
}

/// One instance's row: name, build state and the problem count (two badges at most, so the name stays whole in a
/// narrow window); channel, version and mods; the worst problems; one button.
pub fn instance_row(e: &Entry, status: &Value) -> RowSpec {
    let i = &e.instance;
    let mut r = RowSpec::row(st(i, "id"), st(i, "name"));
    r.tile = true;
    r.letter = st(i, "name")
        .chars()
        .next()
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_default();
    let mut parts = vec![
        tr(if e.native() {
            "channel.native"
        } else {
            "channel.nightly"
        }),
        format!("Minecraft {}", st(i, "mc_version")),
    ];
    let mut content = false;
    if let Some(v) = &e.view {
        let s = &v["status"];
        let state = st(s, "state");
        let (label, kind) = prepare::state_badge(state);
        r.badges.push((kind.into(), label));
        content = !matches!(state, "up_to_date" | "plain");
        let commit: String = st(s, "commit").chars().take(7).collect();
        if !commit.is_empty() {
            parts.push(tw("horizon.commit", &[("commit", &commit)]));
        } else if !st(v, "base_title").is_empty() {
            parts.push(st(v, "base_title").to_string());
        }
        let mods: Vec<&Value> = al(v, "mods")
            .iter()
            .filter(|m| matches!(st(m, "kind"), "native" | "content"))
            .collect();
        let on = mods.iter().filter(|m| m["enabled"] == true).count();
        parts.push(tc("horizon.mods_on", on as i64, &[]));
        let updates = mods.iter().filter(|m| m["update"].is_object()).count();
        if updates > 0 {
            parts.push(tc("horizon.updates", updates as i64, &[]));
        }
    } else if !e.native() {
        // a Nightly plays its chosen build, else the newest installed one, with mods off
        let builds = al(status, "builds");
        let build = builds
            .iter()
            .find(|b| b["id"] == i["horizon_build"])
            .or_else(|| builds.first());
        match build {
            Some(b) => {
                parts.push(st(b, "title").to_string());
                r.badges.push(if b["prepared"] == true {
                    ("ok".into(), tr("horizon.prepared"))
                } else {
                    ("warn".into(), tr("horizon.not_prepared"))
                });
            }
            None => r.badges.push(("warn".into(), tr("horizon.no_build"))),
        }
        parts.push(tr("horizon.mods_off_nightly"));
    }
    let count = |sev: &str| e.findings.iter().filter(|f| f["severity"] == sev).count();
    // the worse of the two counts
    let (red, amber) = (count("red"), count("amber"));
    if red > 0 {
        r.badges
            .push(("bad".into(), tc("horizon.problems", red as i64, &[])));
    } else if amber > 0 {
        r.badges
            .push(("warn".into(), tc("horizon.warnings", amber as i64, &[])));
    }
    r.desc = parts.join(" · ");
    // the worst two by name (the backend lists the worst first); the instance's Health tab has the rest
    let alerts: Vec<&str> = e
        .findings
        .iter()
        .filter(|f| matches!(st(f, "severity"), "red" | "amber"))
        .map(|f| st(f, "title"))
        .take(2)
        .collect();
    r.sub = if e.error.is_empty() {
        alerts.join(" · ")
    } else {
        e.error.clone()
    };
    r.acts = vec![if content {
        ActSpec::new("content", &tr("horizon.open_content"), "secondary")
    } else {
        ActSpec::new("open", &tr("common.open"), "secondary")
    }];
    r
}

fn instances_card(entries: Option<&[Entry]>, status: &Value) -> Vec<RowSpec> {
    let mut head = RowSpec::header(&tr("horizon.instances"));
    head.acts = vec![ActSpec::new("instances", &tr("common.instances"), "ghost")];
    let mut rows = vec![head];
    match entries {
        None => rows.push(RowSpec::note(&tr("storage_usage.measuring"))),
        Some([]) => rows.push(RowSpec::note(&tr("horizon.no_instances"))),
        Some(list) => rows.extend(list.iter().map(|e| instance_row(e, status))),
    }
    card(rows)
}

/// `get_storage_usage`: the Horizon folder, the Horizon instances, and what is free. None while it is measured.
fn disk_card(disk: Option<&Value>, entries: Option<&[Entry]>) -> Vec<RowSpec> {
    let mut rows = vec![RowSpec::header(&tr("horizon.disk_use"))];
    match (disk, entries) {
        (Some(d), Some(list)) => {
            let size = |v: &Value| v["size"].as_u64().unwrap_or(0);
            let files = al(d, "categories")
                .iter()
                .find(|c| c["key"] == "horizon")
                .map_or(0, size);
            let own: u64 = al(d, "instances")
                .iter()
                .filter(|r| list.iter().any(|e| e.instance["id"] == r["id"]))
                .map(size)
                .sum();
            let mut line = |id: &str, title: String, bytes: u64| {
                let mut r = RowSpec::row(id, &title);
                r.sub = fmt_bytes(bytes as f64);
                rows.push(r);
            };
            line("disk-files", tr("horizon.disk_files"), files);
            line("disk-instances", tr("horizon.instances"), own);
            if let Some(free) = d["free"].as_u64() {
                line("disk-free", tr("horizon.disk_free"), free);
            }
        }
        _ => rows.push(RowSpec::note(&tr("storage_usage.measuring"))),
    }
    card(rows)
}

/// What the page adds to `runtime::snap` in this layout: tabs at the top, then on Overview the setup card, the
/// instances and the builds, with disk use and the limits beside them.
pub fn arrange(
    sn: &mut Snap,
    rt: &runtime::Runtime,
    entries: Option<&[Entry]>,
    disk: Option<&Value>,
) {
    sn.heading = tr("common.horizon");
    sn.subheading = tr("horizon.a_community_rewrite_of_minecraft_java");
    let Some(status) = &rt.status else { return };
    sn.tabs = vec![
        ("runtime".into(), tr("horizon.tab_overview"), 0),
        ("server".into(), tr("horizon_server.dedicated_server"), 0),
    ];
    sn.tab = rt.tab.clone();
    sn.rows.retain(|r| r.kind != "tabs");
    for r in sn.rows.iter_mut().filter(|r| r.id == "plate") {
        r.sub = String::new(); // the page's subheading says it
        r.acts.retain(|a| a.id != "instances"); // the instances card has that button
    }
    if rt.tab == "server" {
        // the server needs a prepared build: only then is the setup card out of the way
        if st(status, "step") == "ready" {
            sn.rows.retain(|r| r.id != "plate" && r.kind != "track");
        }
        return;
    }
    // first-time setup that every Native instance shares: the build tools
    let native = entries
        .unwrap_or_default()
        .iter()
        .find_map(|e| e.view.as_ref());
    if let Some(v) = native {
        let missing = st(&v["prerequisites"], "message");
        let text = if !missing.is_empty() {
            missing.to_string()
        } else if v["rust_ready"] == true {
            tr("horizon.rust_ready")
        } else {
            tr("horizon.rust_later")
        };
        let at = sn.rows.iter().position(|r| r.kind == "track");
        if let Some(at) = at {
            let mut note = RowSpec::note(&text);
            note.card = 2;
            sn.rows.insert(at + 1, note);
        }
    }
    let mut main = instances_card(entries, status);
    main.iter_mut().for_each(|r| r.col = 1);
    let at = sn
        .rows
        .iter()
        .position(|r| r.col == 1)
        .unwrap_or(sn.rows.len());
    sn.rows.splice(at..at, main);
    let mut side = disk_card(disk, entries);
    side.iter_mut().for_each(|r| r.col = 2);
    let at = sn
        .rows
        .iter()
        .position(|r| r.col == 2)
        .unwrap_or(sn.rows.len());
    sn.rows.splice(at..at, side);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pages::port::testkit::*;
    use std::collections::BTreeMap;

    #[test]
    fn overview_lists_instances_without_waiting_for_checks() {
        use std::sync::{mpsc, Mutex};
        use std::time::Duration;
        struct DelayedApi {
            release: Mutex<mpsc::Receiver<()>>,
        }
        impl Api for DelayedApi {
            fn call(&self, name: &str, _: Vec<Value>) -> Result<Value, ApiError> {
                match name {
                    "list_instances" => Ok(json!({"instances": [
                        {"id": "n", "type": "horizon", "horizon_channel": "native"}
                    ]})),
                    "horizon_native_view" | "check_health" => {
                        let _ = self.release.lock().unwrap().recv();
                        Ok(json!({}))
                    }
                    _ => panic!("unexpected call {name}"),
                }
            }
        }
        let (release, wait) = mpsc::channel();
        let (done, result) = mpsc::channel();
        let (started, ready) = mpsc::channel();
        std::thread::spawn(move || {
            let api = DelayedApi {
                release: Mutex::new(wait),
            };
            started.send(()).unwrap();
            done.send(gather(&api)).unwrap();
        });
        ready.recv().unwrap();
        let initial = result.recv_timeout(Duration::from_secs(2));
        // Disconnecting also releases any subsequent checks in the old implementation.
        drop(release);
        assert!(initial.is_ok(), "initial list waited for instance checks");
        assert_eq!(initial.unwrap().unwrap().len(), 1);
    }

    fn status() -> Value {
        json!({"step": "ready", "owner": true, "supported": true, "builds": [
            {"id": "n1", "title": "Nightly 2026-11-04", "horizon": "a1", "minecraft": "26.3", "launch_api": 3, "prepared": true}]})
    }

    fn api() -> FakeApi {
        let api = FakeApi::new();
        api.ok(
            "list_instances",
            json!({"instances": [
                {"id": "v", "type": "vanilla", "name": "Plain"},
                {"id": "n", "type": "horizon", "name": "Modded", "mc_version": "26.3", "horizon_channel": "native"},
                {"id": "y", "type": "horizon", "name": "Daily", "mc_version": "26.3", "horizon_channel": "nightly"}]}),
        );
        api.ok(
            "horizon_native_view",
            json!({"status": {"state": "needs_rebuild"}, "base_title": "Nightly 2026-11-03", "rust_ready": false, "prerequisites": null,
                "mods": [{"kind": "native", "enabled": true, "update": {"version": "2"}}, {"kind": "content", "enabled": false},
                    {"kind": "shader", "enabled": true}]}),
        );
        api.ok(
            "check_health",
            json!({"findings": [{"severity": "red", "title": "Two copies"}, {"severity": "amber", "title": "Old"},
                {"severity": "amber", "title": "Third"}, {"severity": "blue", "title": "Tip"}]}),
        );
        api
    }

    #[test]
    fn every_horizon_instance_is_read_and_nothing_is_built() {
        crate::i18n::set_locale("en");
        let api = api();
        let mut list = gather(&api).unwrap();
        list.iter_mut().for_each(|e| enrich(&api, e));
        assert_eq!(list.len(), 2);
        // the Nightly plays unmodified: only the Native one has a mods view
        assert_eq!(api.calls("horizon_native_view"), vec![vec![json!("n")]]);
        assert_eq!(api.calls("check_health").len(), 2);
        assert!(api.calls("horizon_native_build").is_empty());
        assert!(api.calls("horizon_check_update").is_empty());

        let r = instance_row(&list[0], &status());
        assert_eq!(
            r.desc,
            "Native · Minecraft 26.3 · Nightly 2026-11-03 · 1 mod on · 1 update"
        );
        let badges: Vec<&str> = r.badges.iter().map(|b| b.1.as_str()).collect();
        assert_eq!(badges, ["Needs rebuild", "1 problem"]);
        assert_eq!(r.sub, "Two copies · Old");
        assert_eq!(r.acts[0].id, "content");

        let r = instance_row(&list[1], &status());
        assert_eq!(
            r.desc,
            "Nightly · Minecraft 26.3 · Nightly 2026-11-04 · Mods off on Nightly"
        );
        assert_eq!(r.acts[0].id, "open");
    }

    #[test]
    fn an_instance_that_cannot_be_read_says_why() {
        crate::i18n::set_locale("en");
        let api = api();
        api.set("horizon_native_view", Err(err("fs", "damaged")));
        let mut list = gather(&api).unwrap();
        list.iter_mut().for_each(|e| enrich(&api, e));
        assert_eq!(instance_row(&list[0], &status()).sub, "damaged");
    }

    #[test]
    fn overview_holds_instances_and_disk_and_the_server_tab_holds_neither() {
        crate::i18n::set_locale("en");
        let api = api();
        let mut list = gather(&api).unwrap();
        list.iter_mut().for_each(|e| enrich(&api, e));
        let disk = json!({"free": 1024u64 * 1024, "categories": [{"key": "horizon", "size": 2048}],
            "instances": [{"id": "n", "size": 1024}, {"id": "v", "size": 999_999}]});
        let mut rt = runtime::Runtime {
            status: Some(status()),
            tab: "runtime".into(),
        };
        let draw = |rt: &runtime::Runtime| {
            let mut sn = runtime::snap(rt, &json!({}), &json!({}), &BTreeMap::new());
            arrange(&mut sn, rt, Some(&list), Some(&disk));
            sn
        };
        let sn = draw(&rt);
        assert_eq!(sn.tabs[0].1, "Overview");
        assert!(sn.rows.iter().all(|r| r.kind != "tabs"));
        assert!(sn.rows.iter().any(|r| r.id == "n" && r.col == 1));
        let own = sn.rows.iter().find(|r| r.id == "disk-instances").unwrap();
        assert_eq!((own.sub.as_str(), own.col), ("1 kB", 2));
        // the builds list stays under the instances
        let pos = |id: &str| sn.rows.iter().position(|r| r.id == id).unwrap();
        assert!(pos("n") < pos("n1"));
        rt.tab = "server".into();
        let sn = draw(&rt);
        assert!(sn.rows.iter().all(|r| r.id != "n" && r.id != "plate"));
    }

    #[test]
    fn the_unreachable_message_keeps_the_reason() {
        crate::i18n::set_locale("en");
        let n = unreachable("Could not reach api.github.com: server replied 404");
        assert_eq!(n.title, "Horizon's download is not available");
        assert!(n.body.contains("server replied 404"));
    }
}
