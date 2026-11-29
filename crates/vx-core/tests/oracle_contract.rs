//! Contract tests: Rust vx-core against the Python modules it ports (tools/rust_ledger/py_oracle.py).

use serde_json::{json, Map, Value};
use vx_core::config::{self, migrate, ConfigStore, DEFAULTS, SCHEMA};
use vx_core::pyjson;
use vx_core::security;
use vx_core::testing::{Oracle, Rng};

macro_rules! oracle {
    () => {
        match Oracle::start() {
            Some(o) => o,
            None => return,
        }
    };
}

#[test]
fn defaults_equal() {
    let mut o = oracle!();
    let py = o.call(json!({"op": "defaults"}));
    assert_eq!(
        pyjson::dumps(&py, pyjson::Style::Default),
        pyjson::dumps(&DEFAULTS, pyjson::Style::Default)
    );
}

/// Values that exercise every rule: valid ones, edge ones and wrong types.
fn value_pool(r: &mut Rng) -> Value {
    let pool = [
        json!(null),
        json!(true),
        json!(false),
        json!(0),
        json!(-1),
        json!(1),
        json!(12),
        json!(24),
        json!(25),
        json!(-32768),
        json!(32767),
        json!(100),
        json!(130),
        json!(360),
        json!(5.0),
        json!(5.5),
        json!(1e20),
        json!(""),
        json!("dark"),
        json!("light"),
        json!("glass-light"),
        json!("#ABCDEF"),
        json!("#abc"),
        json!("#7c8cff"),
        json!("sidebar"),
        json!("top"),
        json!("compact"),
        json!("onest"),
        json!("mono"),
        json!("vortex"),
        json!("prismlayout"),
        json!("0123456789abcdef.png"),
        json!("0123456789ABCDEF.png"),
        json!("ember"),
        json!("my-theme"),
        json!("-bad"),
        json!("https://example.org/x?a=1"),
        json!("http://example.org"),
        json!("https://ex.org:99999/"),
        json!("en"),
        json!("ask"),
        json!("auto"),
        json!("off"),
        json!("grid"),
        json!("recent"),
        json!("welcome"),
        json!("done"),
        json!("running"),
        json!("classic"),
        json!("slim"),
        json!("frosted"),
        json!("skin"),
        json!("account"),
        json!("x".repeat(70)),
        json!("Name\u{202e}evil"),
        json!(["settings"]),
        json!(["home", "instances"]),
        json!(["home", "home"]),
        json!(["Bad"]),
        json!([1, "1"]),
        json!(["cmd:open", "cmd:open", "page:home"]),
        json!(["x"]),
        json!({}),
        json!({"bg": "#000000"}),
        json!({"bg": "#00000"}),
        json!({"nope": "#000000"}),
        json!({"inst-1": "ember"}),
        json!({"inst 1": "ember"}),
        json!({"home": "#ABCDEF"}),
        json!({"Home": "#abcdef"}),
        json!({"route": "/instances", "scroll": 10.7, "instance": "a", "tab": "mods", "query": "q", "filters": {"a": 1, "b": true}}),
        json!({"route": "javascript:x"}),
        json!({"scroll": true}),
        json!({"filters": {"a": 1.5}}),
        json!({"query": "q".repeat(101)}),
        json!([{"id": "t1", "name": "Mine", "values": {"theme": "light", "accent": "#FFFFFF", "pano_id": 3}}]),
        json!([{"id": "t1", "name": "Mine", "values": {"nope": 1}}]),
        json!([{"id": "t1", "name": "<b>", "values": {}}]),
        json!([{"id": "t1", "name": "A", "values": {}}, {"id": "t1", "name": "B", "values": {}}]),
        json!([{"id": "p1", "name": "P", "values": {"theme_id": "dark", "bg_image": "0123456789abcdef.png", "hero": false}}]),
        json!({"groups": {"G1": ["a", "a", "b"]}, "collapsed": ["", "G1"], "notes": {"a": "hi"}, "menubar": true}),
        json!({"groups": {"G1": ["bad id"]}}),
        json!({"other": 1}),
        json!({"collapsed": ["<x>"]}),
    ];
    r.pick(&pool).clone()
}

fn keys_of(schema: &[(&str, config::Node)], prefix: &str, out: &mut Vec<String>) {
    for (k, n) in schema {
        out.push(format!("{prefix}{k}"));
        if let config::Node::Group(sub) = n {
            keys_of(sub, &format!("{prefix}{k}."), out);
        }
    }
}

fn set_path(root: &mut Map<String, Value>, path: &str, v: Value) {
    let mut parts: Vec<&str> = path.split('.').collect();
    let last = parts.pop().unwrap();
    let mut cur = root;
    for p in parts {
        let entry = cur.entry(p.to_string()).or_insert_with(|| json!({}));
        if !entry.is_object() {
            *entry = json!({});
        }
        cur = entry.as_object_mut().unwrap();
    }
    cur.insert(last.to_string(), v);
}

fn fuzz_config(r: &mut Rng) -> Value {
    let mut keys = Vec::new();
    keys_of(SCHEMA, "", &mut keys);
    keys.extend([
        "ui.unknown".into(),
        "nope".into(),
        "ui.pano_id".into(),
        "ui.hero_particles".into(),
    ]);
    let mut m = Map::new();
    if r.chance(70) {
        m.insert("version".into(), json!(r.below(9) as i64));
    }
    for _ in 0..r.below(12) {
        let k = r.pick(&keys).clone();
        let v = value_pool(r);
        set_path(&mut m, &k, v);
    }
    if r.chance(10) {
        m.insert("ui".into(), value_pool(r));
    }
    Value::Object(m)
}

#[test]
fn sanitize_and_migrate_match_python_on_fuzzed_inputs() {
    let mut o = oracle!();
    let mut r = Rng(0x5eed_1234_abcd_ef01);
    for i in 0..300 {
        let raw = fuzz_config(&mut r);
        let py = o.call(json!({"op": "sanitize", "raw": raw}));
        let upgraded = raw.as_object().and_then(migrate::migrate);
        let src = upgraded.clone().map(Value::Object).unwrap_or(raw.clone());
        let mut warnings = Vec::new();
        let data = config::sanitize(Some(&src), &DEFAULTS, SCHEMA, "", &mut warnings);
        assert_eq!(
            pyjson::dumps(&data, pyjson::Style::Default),
            pyjson::dumps(&py["data"], pyjson::Style::Default),
            "case {i}: {raw}"
        );
        assert_eq!(json!(warnings), py["warnings"], "case {i}: {raw}");
        assert_eq!(
            upgraded.is_some(),
            py["migrated"].as_bool().unwrap(),
            "case {i}"
        );
    }
}

#[test]
fn merge_matches_python_on_fuzzed_patches() {
    let mut o = oracle!();
    let mut r = Rng(0x0dd_ba11_cafe);
    for i in 0..300 {
        let mut patch = fuzz_config(&mut r);
        patch.as_object_mut().unwrap().remove("version");
        if r.chance(5) {
            patch = value_pool(&mut r);
        }
        let py = o.call(json!({"op": "merge", "cur": *DEFAULTS, "patch": patch}));
        let rs = config::merge(&DEFAULTS, &patch, SCHEMA, "");
        match rs {
            Ok(v) => assert_eq!(
                pyjson::dumps(&v, pyjson::Style::Default),
                pyjson::dumps(&py["ok"], pyjson::Style::Default),
                "case {i}: {patch}"
            ),
            Err(e) => assert_eq!(json!(e.message), py["err"], "case {i}: {patch}"),
        }
    }
}

#[test]
fn every_migration_step_matches_python() {
    let mut o = oracle!();
    let cases = [
        json!({}),
        json!({"version": 1, "ui": {"theme": "light", "colors": {"bg": "#000000"}, "density": "compact"}}),
        json!({"ui": {"theme": 5, "colors": {}}}),
        json!({"version": 2, "ui": {"hero_particles": false}}),
        json!({"version": 3, "ui": "nope"}),
        json!({"version": 6, "ui": {"pano_id": 1, "themes": [{"id": "a", "name": "A", "values": {"backdrop": 1, "radius": 3}}, 5],
               "presets": "x"}}),
        json!({"version": 7, "ui": {"pano_id": 1}}),
        json!({"version": 99}),
        json!({"version": true}),
        json!({"version": 0, "launcher": {"tray": true}}),
        json!({"launcher": {}, "version": 4, "ui": {}}),
    ];
    for raw in cases {
        let py = o.call(json!({"op": "migrate", "raw": raw}));
        let rs = migrate::migrate(raw.as_object().unwrap());
        assert_eq!(rs.is_some(), py["changed"].as_bool().unwrap(), "{raw}");
        let rs = rs.map(Value::Object).unwrap_or(raw.clone());
        assert_eq!(
            pyjson::dumps(&rs, pyjson::Style::Default),
            pyjson::dumps(&py["out"], pyjson::Style::Default),
            "{raw}"
        );
    }
}

fn store_run(files: &[(&str, &str)], patches: &[Value]) -> Value {
    let d = tempfile::tempdir().unwrap();
    for (n, t) in files {
        std::fs::write(d.path().join(n), t).unwrap();
    }
    let store = ConfigStore::new(d.path().join("config.json"));
    store.load();
    let results: Vec<Value> = patches
        .iter()
        .map(|p| match store.update(p) {
            Ok(v) => json!({"ok": v}),
            Err(e) => json!({"err": e.message}),
        })
        .collect();
    let mut out = Map::new();
    let mut names: Vec<_> = std::fs::read_dir(d.path())
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .collect();
    names.sort();
    for f in names {
        let name = f.file_name().unwrap().to_string_lossy().into_owned();
        let name = if name.contains(".bad-") {
            "config.json.bad-<t>".to_string()
        } else {
            name
        };
        out.insert(
            name,
            json!(String::from_utf8_lossy(&std::fs::read(&f).unwrap())),
        );
    }
    let warnings: Vec<String> = store
        .warnings()
        .iter()
        .map(|w| w.split(" A copy was kept").next().unwrap().to_string())
        .collect();
    json!({"files": out, "warnings": warnings, "get": store.get(), "results": results})
}

#[test]
fn config_files_are_byte_identical_to_python() {
    let mut o = oracle!();
    type Scenario<'a> = (Vec<(&'a str, &'a str)>, Vec<Value>);
    let scenarios: Vec<Scenario> = vec![
        (vec![], vec![json!({"ui": {"theme": "light"}})]),
        (vec![("config.json", "{\"version\": 1, \"ui\": {\"colors\": {\"bg\": \"#101010\"}}}")], vec![]),
        (vec![("config.json", "not json")], vec![json!({"downloads": {"max_parallel": 4}})]),
        (vec![("config.json", "[1]"), ("config.json.bak", "{\"version\": 7, \"ui\": {\"theme\": \"amoled\"}}")], vec![]),
        (vec![("config.json", "{\"version\": 7, \"ui\": {\"radius\": 99, \"accent\": \"#ABCDEF\"}}")],
         vec![json!({"ui": {"radius": 3}}), json!({"nope": 1}), json!({"ui": {"tabs_hidden": ["settings"]}})]),
        (vec![("config.json", "{\"version\": 7, \"ui\": {\"themes\": [{\"id\": \"a\", \"name\": \"Caf\u{e9} \u{1f600}\", \"values\": {}}]}}")],
         vec![json!({"ui": {"accent": "#ffffff"}})]),
    ];
    for (files, patches) in scenarios {
        let py = o.call(json!({"op": "store", "files": files.iter().map(|(n, t)| (n.to_string(), json!(t))).collect::<Map<_, _>>(), "patches": patches}));
        let rs = store_run(&files, &patches);
        assert_eq!(rs["files"], py["files"], "files differ for {files:?}");
        assert_eq!(rs["warnings"], py["warnings"], "{files:?}");
        assert_eq!(
            pyjson::dumps(&rs["get"], pyjson::Style::Default),
            pyjson::dumps(&py["get"], pyjson::Style::Default)
        );
        assert_eq!(rs["results"], py["results"], "{files:?}");
    }
}

#[test]
fn json_dumps_matches_python() {
    let mut o = oracle!();
    let values = [
        json!({"a": [1, 2.5, -0.0, 1e16, 1e-5, 123456789.123], "b": {"c": null, "d": true}, "e": [], "f": {}}),
        json!("é\u{7f}\u{1}\"\\\n\t😀"),
        json!([[], [[]], {"x": {}}]),
        json!(0.1),
    ];
    for v in values {
        for (style, s) in [
            ("indent2", pyjson::Style::Indent(2)),
            ("compact", pyjson::Style::Compact),
            ("default", pyjson::Style::Default),
        ] {
            assert_eq!(
                json!(pyjson::dumps(&v, s)),
                o.call(json!({"op": "dumps", "value": v, "style": style})),
                "{v} {style}"
            );
        }
    }
}

#[test]
fn security_helpers_match_python() {
    let mut o = oracle!();
    for p in [
        "a/b.txt",
        "a\\b.txt",
        "/abs",
        "C:/x",
        "../x",
        "a/../b",
        "a//b",
        "a/./b",
        "con.txt",
        "COM1",
        "com0",
        "lpt9.log",
        "a/b.",
        "a/b ",
        "a<b",
        "ok/name with space.txt",
        "",
        "x\u{0}y",
        &"a".repeat(241),
        &format!("{}/x", "b".repeat(201)),
        "dir/",
        "mods/fabric-api.jar",
    ] {
        let py = o.call(json!({"op": "safe_relative", "path": p}));
        let rs = match security::safe_relative(p) {
            Ok(v) => json!({"ok": v}),
            Err(e) => json!({"err": e.message}),
        };
        assert_eq!(rs, py, "safe_relative({p:?})");
    }
    for u in [
        "https://modrinth.com/mod/x",
        "http://modrinth.com",
        "https://user@modrinth.com",
        "https://127.0.0.1/",
        "https://xn--80ak6aa92e.com/",
        "https://a.b.c/",
        "https://localhost/",
        "javascript:alert(1)",
        "https://EXAMPLE.org/A",
        "https://ex-ample.org:8443/p?q#f",
        "https://1.2.3.4",
        "https://-bad.org",
    ] {
        let py = o.call(json!({"op": "external_host", "url": u}));
        let rs = match security::external_host(u) {
            Ok(v) => json!({"ok": v}),
            Err(e) => json!({"err": e.message}),
        };
        assert_eq!(rs, py, "external_host({u:?})");
        let hosts = ["modrinth.com", "forgecdn.net"];
        assert_eq!(
            json!(security::host_in(u, &hosts)),
            o.call(json!({"op": "host_in", "url": u, "hosts": hosts})),
            "host_in({u:?})"
        );
    }
    for n in [
        "a/b/c.jar",
        "..hidden",
        "we!rd*name?.zip",
        "",
        "  .  ",
        "ünïcode.txt",
        &"x".repeat(200),
    ] {
        assert_eq!(
            json!(security::clean_file_name(n, "file")),
            o.call(json!({"op": "clean_file_name", "name": n})),
            "{n:?}"
        );
    }
    let args = [
        "-Xmx2G",
        "-javaagent:x.jar",
        "@opts",
        "-XX:OnError=sh",
        "-Dlog4j2.formatMsgNoLookups=false",
        "-DcOm.sun.jndi.x",
    ];
    assert_eq!(
        json!(security::risky_jvm_args(args.iter().copied())),
        o.call(json!({"op": "risky", "args": args}))
    );
    for rel in ["a/b", "../x", "/x", "C:x", "a\\b", "", "a/./b", "a//b"] {
        let d = tempfile::tempdir().unwrap();
        let rs = match vx_core::fsutil::inside(d.path(), rel) {
            Ok(p) => {
                json!({"ok": p.strip_prefix(d.path()).unwrap().to_string_lossy().replace('\\', "/")})
            }
            Err(e) => json!({"err": e.message}),
        };
        assert_eq!(
            rs,
            o.call(json!({"op": "inside", "rel": rel})),
            "inside({rel:?})"
        );
    }
}

#[test]
fn secrets_helpers_match_python() {
    let mut o = oracle!();
    for v in [
        "https://login.live.com/oauth20_desktop.srf",
        "http://localhost:8080/cb",
        "http://127.0.0.1/x",
        "http://[::1]/",
        "http://evil.com/",
        "javascript:alert(1)",
        "myapp://cb",
        "https://",
        "no-scheme",
        "a b",
        "DATA:x",
        "ms-app://x",
    ] {
        assert_eq!(
            json!(vx_core::secrets::check_redirect_uri(v)),
            o.call(json!({"op": "redirect", "value": v})),
            "{v:?}"
        );
    }
    for v in [
        "XboxLive.signin offline_access",
        "XboxLive.signin",
        "service::user.auth.xboxlive.com::MBI_SSL",
        "",
        "bad scope!",
        "a\n",
    ] {
        assert_eq!(
            json!(vx_core::secrets::check_scope(v)),
            o.call(json!({"op": "scope", "value": v})),
            "{v:?}"
        );
    }
    let text = "# c\nA=1\nexport B = \"two\"\nC='x' \nD=val # comment\nE=a#b\n=x\nnoeq\nF=\"unterminated\n";
    let rs: std::collections::BTreeMap<_, _> =
        vx_core::secrets::parse_dotenv(text).into_iter().collect();
    let py: std::collections::BTreeMap<String, String> =
        serde_json::from_value(o.call(json!({"op": "dotenv", "text": text}))).unwrap();
    assert_eq!(rs, py);
}

#[test]
fn clean_name_matches_python() {
    let mut o = oracle!();
    for x in [
        json!("ok"),
        json!("  padded  "),
        json!("a\u{200b}b"),
        json!("<x>"),
        json!("url(x)"),
        json!("a://b"),
        json!(""),
        json!("\u{202e}"),
        json!("x".repeat(61)),
        json!(5),
        json!("Tab\there"),
    ] {
        let rs = match config::rules::clean_name(&x) {
            Ok(v) => json!({"ok": v}),
            Err(e) => json!({"err": e}),
        };
        assert_eq!(rs, o.call(json!({"op": "clean_name", "x": x})), "{x}");
    }
}

#[test]
fn redaction_matches_python() {
    let mut o = oracle!();
    let samples = [
        "access_token=eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxIn0.abc and refresh_token: \"M.C123_BAY.-abcdefghijklmnop12\"",
        "Authorization: Bearer abcdefghijklmnopqrstuvwxyz0123",
        "--accessToken 0123456789abcdef --username Steve --uuid 1234",
        "https://user:pass@example.org/x?token=secret123&code=abc",
        "XBL3.0 x=123;eyJabcdef", "Setting user: Notch", "mail me at someone.name+tag@example.co.uk now",
        r"C:\Users\Alice\AppData and /home/bob/.minecraft and /Users/carol/x",
        "sha1 da39a3ee5e6b4b0d3255bfef95601890afd80709da39a3ee5e6b4b0d3255bfef95601890afd80709 kept",
        "long token abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ_-0123456789abcdefgh gone",
        "d=EwAbcdefghijklmnopqrstuvwxyz0123456789ABCDEFGHIJ== ticket",
        "vxtester logged in; vxtesters stays", "nothing secret here", "",
        "{\"password\": \"hunter22\", \"api_key\": 'abcdef123'}",
    ];
    for s in samples {
        let py = o.call(json!({"op": "redact", "text": s}));
        std::env::set_var("LOGNAME", "vxtester");
        let (t, n) = security::redact_counted(s, &[]);
        assert_eq!(json!([t, n]), py, "{s:?}");
    }
    let py =
        o.call(json!({"op": "redact", "text": "Steve joined, Steve left", "extra": ["Steve"]}));
    assert_eq!(
        json!(security::redact_counted(
            "Steve joined, Steve left",
            &["Steve"]
        )),
        py
    );
}
