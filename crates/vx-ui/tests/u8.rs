//! The U8 Horizon pages drawn headless: the runtime page, a Native instance's page (channel card, build panel, mods, sets,
//! configs) and the trust dialog, through the real Slint views, and what they cost (numbers in docs/native-ui/U8-NOTES.md).
#![cfg(feature = "gui")]

use serde_json::{json, Value};
use slint::ComponentHandle;
use std::sync::mpsc::channel;
use vx_ui::pages::dialogs::AskForm;
use vx_ui::pages::hz::{channel as hzc, config, mods, prepare, runtime, sets, trust};
use vx_ui::pages::snap::{card, RowSpec, Snap};
use vx_ui::shell_layout::Headless;
use vx_ui::u6view::{self, Icons};

fn rss_kb() -> u64 {
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| {
            s.lines()
                .find(|l| l.starts_with("VmRSS:"))
                .and_then(|l| l.split_whitespace().nth(1)?.parse().ok())
        })
        .unwrap_or(0)
}

fn look() -> Value {
    let mut v = vx_ui::layouts::pick("vortex");
    v.insert("colors".into(), json!({}));
    v.insert("theme".into(), json!("dark"));
    v.insert("theme_id".into(), json!("dark"));
    Value::Object(v)
}

fn dump(name: &str, p: &vx_ui::glass::Pixels) {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("u8");
    std::fs::create_dir_all(&dir).unwrap();
    let f = std::fs::File::create(dir.join(format!("{name}.png"))).unwrap();
    let mut enc = png::Encoder::new(f, p.w as u32, p.h as u32);
    enc.set_color(png::ColorType::Rgb);
    enc.set_depth(png::BitDepth::Eight);
    let rgb: Vec<u8> = p.data.chunks(4).flat_map(|c| [c[0], c[1], c[2]]).collect();
    enc.write_header().unwrap().write_image_data(&rgb).unwrap();
}

fn mod_row(kind: &str, id: &str, name: &str, over: Value) -> Value {
    let native = kind == "native";
    let mut r = json!({
        "author": "Someone", "description": "An invented mod.", "capabilities": [], "permissions": [], "side": "client", "api": "", "game": "26.3",
        "icon": "", "update": null, "compat": {"state": "ok", "text": "Fits this game"},
        "file": format!("{}/{id}.{}", if native { "horizon-native-mods" } else { "horizon-mods" }, if native { "hnmod" } else { "hmod" }),
        "kind": kind, "id": id, "name": name, "version": "1.2.0", "sha256": "a".repeat(64), "size": 4096, "enabled": true, "toggle": true,
        "source": "registry", "horizon": "a1b2c3d4e5f60718293a4b5c6d7e8f9012345678", "hooks": null, "error": null, "signature": "registry", "revoked": null});
    for (k, v) in over.as_object().cloned().unwrap_or_default() {
        r[k] = v;
    }
    r
}

#[test]
fn horizon_pages_and_the_trust_dialog_draw_and_stay_small() {
    vx_ui::i18n::set_locale("en");
    let h = Headless::new(1100, 800).unwrap();
    let blank = h.show(&look(), "home");
    let win = h.window();
    let mut icons = Icons::default();
    let base = rss_kb();

    // the runtime page: a build, the setup track, the gate (no account yet)
    let rt = runtime::Runtime {
        status: Some(
            json!({"step": "none", "owner": false, "supported": true, "builds": [
            {"id": "n1", "title": "Nightly 2026-11-04", "horizon": "0.2.41", "minecraft": "26.3", "launch_api": 3, "prepared": true}]}),
        ),
        tab: "runtime".into(),
    };
    let info =
        json!({"features": {"microsoft_login": true}, "configured": {"microsoft_client_id": true}});
    let sn = runtime::snap(&rt, &info, &json!({"accounts": []}), &Default::default());
    u6view::apply(win, &sn, 0.0, 828.0, 600.0, &mut icons);
    let page = h.show(&look(), "horizon");
    assert_ne!(
        page.data, blank.data,
        "the runtime page changes the picture"
    );
    dump("runtime", &page);

    // a Native instance: 300 mods keep the page windowed
    let inst =
        json!({"id": "i1", "name": "Modded", "type": "horizon", "horizon_channel": "native"});
    let mut rows = vec![];
    let chan = hzc::Card {
        instance: inst.clone(),
        builds: Some(
            json!({"channel": "native", "value": "", "newest": "Built on Nightly 2026-11-03", "options": []}),
        ),
        ..hzc::Card::default()
    };
    rows.extend(card(chan.rows()));
    let many: Vec<Value> = (0..300)
        .map(|i| {
            mod_row(
                if i % 3 == 0 { "native" } else { "content" },
                &format!("mod_{i}"),
                &format!("Mod {i}"),
                json!({}),
            )
        })
        .collect();
    let panel = prepare::Panel {
        view: json!({"mods": many, "status": {"state": "not_built"}, "prerequisites": null, "profile": "performance", "base_title": "Nightly 2026-11-03", "building": false,
            "estimate": {"minutes_low": 20, "minutes_high": 30, "bytes": 6u64 << 30, "free_bytes": 92u64 << 30}, "java_mods": [], "history": []}),
        log: (0..150)
            .map(|i| format!("   Compiling crate_{i} v0.{i}.0 (/src/horizon/crates/crate_{i})"))
            .collect(),
        ..prepare::Panel::default()
    };
    let (notes, prow) = prepare::rows(&panel, Some((Some(0.4), "Compiling the game".into())));
    rows.extend(card(prow));
    let m = mods::Mods {
        view: Some(panel.view.clone()),
        ..mods::Mods::default()
    };
    let mut mc = vec![RowSpec::header("Mods"), RowSpec::note("Java note.")];
    mc.extend(m.rows());
    rows.extend(card(mc));
    rows.extend(card(sets::rows(&json!({"sets": [{"id": "plain", "name": "Vanilla", "active": false, "built": true, "builtin": true, "count": 0}]}))));
    rows.extend(card(config::rows(&[
        json!({"file": "lumen_hud.toml", "size": 2048, "editable": true}),
    ])));
    let sn = Snap {
        page: "horizon".into(),
        heading: "Modded".into(),
        state: "ready".into(),
        toolbar: mods::header_acts(),
        notices: notes,
        rows,
        ..Snap::default()
    };
    let total_rows = sn.rows.len();
    u6view::apply(win, &sn, 0.0, 828.0, 600.0, &mut icons);
    let d = win.global::<vx_ui::shell::ui::U6Data>();
    let shown = slint::Model::row_count(&d.get_rows());
    assert!(
        total_rows > 300 && shown > 0 && shown < 30,
        "windowed: {shown} of {total_rows} rows exist as elements"
    );
    let page2 = h.show(&look(), "horizon");
    assert_ne!(page2.data, page.data);
    dump("native-instance", &page2);

    // a failed build: the banner, the retry buttons and the log of what went wrong; and a ready one
    for (name, status) in [
        (
            "native-failed",
            json!({"state": "failed", "error": "error[E0432]: unresolved import `lumen::hud`"}),
        ),
        (
            "native-ready",
            json!({"state": "up_to_date", "version": "0.2.41", "base": "Nightly 2026-11-03", "profile": "performance", "seconds": 600, "first": true, "foreign": [], "left_out": []}),
        ),
    ] {
        let mut view = panel.view.clone();
        view["status"] = status;
        let p2 = prepare::Panel {
            view,
            log: panel.log.clone(),
            ..prepare::Panel::default()
        };
        let (n2, r2) = prepare::rows(&p2, None);
        let sn2 = Snap {
            page: "horizon".into(),
            heading: "Modded".into(),
            state: "ready".into(),
            notices: n2,
            rows: card(r2),
            ..Snap::default()
        };
        u6view::apply(win, &sn2, 0.0, 828.0, 600.0, &mut icons);
        dump(name, &h.show(&look(), "horizon"));
    }
    let _ = RowSpec::default();

    // the trust dialog through the real form: the build button sleeps until the box is ticked
    let review = json!({"review_id": "r", "fingerprint": "f", "sentence": "This compiles and runs code from these mods on your computer.", "commit": "a1b2c3d", "base": "Nightly 2026-11-03",
        "profile": "performance", "isolate": false, "foreign": [], "note": "", "warning": "Some of these mods are unsigned.", "estimate": {"minutes_high": 30, "minutes_low": 20, "bytes": 1u64 << 30, "free_bytes": 9u64 << 30},
        "mods": [{"id": "lumen_hud", "version": "1.2.0", "sha256": "a".repeat(64), "signature": "unsigned", "source": "local"}]});
    let (tx, rx) = channel();
    let mut form = AskForm::new(trust::dialog(&review), tx);
    use vx_ui::pages::dialogs::Form;
    u6view::apply_form(win, Some(&form));
    let dlg = h.show(&look(), "horizon");
    assert_ne!(dlg.data, page2.data, "the dialog is on screen");
    dump("trust-dialog", &dlg);
    let buttons = |f: &AskForm| {
        f.buttons()
            .into_iter()
            .find(|b| b.id == "confirm")
            .map(|b| b.enabled)
    };
    assert_eq!(buttons(&form), Some(false));
    form.check("accept", true);
    assert_eq!(buttons(&form), Some(true));
    assert!(form.press("confirm"));
    assert!(rx.try_recv().unwrap().ticked("accept"));

    let after = rss_kb();
    eprintln!(
        "U8 RSS: before {base} kB, after the Horizon pages and dialog {after} kB (+{} kB)",
        after.saturating_sub(base)
    );
    assert!(
        after.saturating_sub(base) < 60 * 1024,
        "the Horizon pages add under 60 MB"
    );
}
