//! U7 page checks on the headless software renderer: Settings (index, subpages, search, controls writing the config),
//! the Security centre, the Design gallery, Theme Lab and the theme editor draw real data and free their state when left.
//! Numbers (RSS) go to target/native-ui-u7/rss.json and docs/native-ui/U7-NOTES.md.
#![cfg(feature = "gui")]

use serde_json::{json, Value};
use slint::{ComponentHandle, Model};
use vx_ui::pages_u5::testing as t5;
use vx_ui::pages_u7::testing as t;
use vx_ui::shell::ui::{IData, SData};
use vx_ui::shell_layout::Headless;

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

fn save(px: &vx_ui::glass::Pixels, name: &str) {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("native-ui-u7");
    let _ = std::fs::create_dir_all(&dir);
    let f = std::fs::File::create(dir.join(name)).unwrap();
    let mut enc = png::Encoder::new(std::io::BufWriter::new(f), px.w as u32, px.h as u32);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header()
        .unwrap()
        .write_image_data(&px.data)
        .unwrap();
}

fn config() -> Value {
    let mut ui = Value::Object(vx_ui::presets::look_defaults());
    for (k, v) in [
        ("lite", json!(false)),
        ("splash", json!(true)),
        ("reduced_motion", json!(false)),
        ("nav", json!("sidebar")),
        ("nav_compact", json!(false)),
        ("title_bar", json!(true)),
        ("tabs_order", json!([])),
        ("tabs_hidden", json!([])),
        ("themes", json!([])),
        ("presets", json!([])),
        ("preset_id", json!("")),
        ("layout", json!("vortex")),
        ("skin_source", json!("account")),
        ("surface_style", json!("auto")),
    ] {
        ui[k] = v;
    }
    json!({"ui": ui, "launcher": {"start_on": "last", "prefetch": true, "tray": true, "check_updates": true}, "downloads": {"max_parallel": 4, "resume": "ask"},
           "trash": {"keep_days": 14, "max_mb": 2048}, "world_trash": {"keep_days": 7, "max_gb": 50}})
}

fn non_blank(px: &vx_ui::glass::Pixels) -> bool {
    px.data.iter().any(|b| *b != px.data[0])
}

// One test: Slint windows belong to one thread for the life of the process.
#[test]
fn settings_security_design_pages_draw_write_and_free() {
    let h = Headless::new(1100, 800).unwrap();
    let win = h.window();
    let data = tempfile::tempdir().unwrap();
    vx_ui::i18n::set_locale("en");
    let core = t5::core();
    core.adopt_config(config());
    t5::install_on(win, core.clone(), data.path().to_path_buf());
    let look = json!({"theme": "dark", "theme_id": "dark"});
    let d = win.global::<SData>();
    let before = rss_kb();

    // ---- Settings: the index lists every subpage in four groups; the first subpage is Appearance
    t::mount("settings", &[]);
    assert_eq!(win.global::<IData>().get_page(), "settings");
    assert_eq!(d.get_nav().row_count(), 11);
    assert_eq!(d.get_title(), "Appearance");
    assert!(
        d.get_fields().row_count() > 15,
        "presets, theme, accent, tint, share, background"
    );
    assert!(non_blank(&h.show(&look, "settings-appearance")));
    save(
        &h.show(&look, "settings-appearance"),
        "settings-appearance.png",
    );

    // ---- every subpage opens and has rows
    for id in [
        "layout",
        "home",
        "motion",
        "launcher",
        "downloads",
        "storage",
        "security",
        "updates",
        "about",
    ] {
        d.invoke_nav_chose(id.into());
        assert_eq!(t::section(), id);
        assert!(d.get_fields().row_count() > 0, "{id}");
    }
    // ---- ?section= and the older ?focus= links
    t::mount("settings", &[("focus", "trash")]);
    assert_eq!(t::section(), "storage");
    t::mount("settings", &[("section", "java")]);
    assert_eq!(t::section(), "java");

    // ---- a control writes the config at once (store first) and persists through set_config
    t::mount("settings", &[("section", "layout")]);
    win.global::<IData>()
        .invoke_field_toggled("u7".into(), "title_bar".into(), false);
    assert_eq!(core.store.get().ui()["title_bar"], json!(false));
    win.global::<IData>()
        .invoke_field_chose("u7".into(), "density".into(), 1);
    assert_eq!(core.store.get().ui()["density"], json!("compact"));

    // ---- search looks through the real rows of every subpage and lands on the match
    t::page_mut_env(|e| {
        e.integ = Some(
            json!({"tray": {"supported": true}, "discord": {"configured": false, "state": "off"}}),
        )
    });
    d.invoke_search_edited("tray".into());
    assert!(d.get_searching());
    assert!(
        d.get_hits().row_count() >= 2,
        "tray icon and keep running in the tray"
    );
    d.invoke_hit_chose(0);
    assert!(!d.get_searching());
    assert_eq!(t::section(), "launcher");
    d.invoke_search_edited("zzzzqq".into());
    assert_eq!(d.get_hits().row_count(), 0);
    assert!(d.get_no_hits().contains("zzzzqq"));
    d.invoke_search_edited("".into());

    // ---- backend events reach the sheet that shows them
    t::mount("settings", &[("section", "updates")]);
    t::event(
        "update",
        json!({"state": "available", "latest": "2.0.0", "current": "1.1.0", "asset": {"kind": "zip", "size": 10}}),
    );
    assert!(d
        .get_fields()
        .iter()
        .any(|f| f.key == "upd-install" && f.label == "Install"));
    t::event(
        "update_result",
        json!({"result": "replaced", "version": "2.0.0"}),
    );
    assert!(d.get_fields().iter().any(|f| f.key == "upd-quit"));
    t::mount("settings", &[("section", "launcher")]);
    t::page_mut_env(|e| {
        e.integ = Some(
            json!({"tray": {"supported": true}, "discord": {"configured": true, "state": "idle"}}),
        )
    });
    t::event(
        "presence",
        json!({"configured": true, "state": "connected"}),
    );
    assert!(
        d.get_fields()
            .iter()
            .any(|f| f.key == "discord_rpc" && f.label.contains("Showing")),
        "the Discord state follows the event"
    );
    t::mount("settings", &[("section", "storage")]);
    t::event(
        "trash",
        json!({"count": 3, "size": 2048, "max_bytes": 4096}),
    );
    t::event(
        "world_trash",
        json!({"count": 0, "size": 0, "max_bytes": 1}),
    );
    t::event("accounts", json!({}));
    assert!(t::held());

    // ---- Storage and Updates draw with data
    t::mount("settings", &[("section", "storage")]);
    t::page_mut_env(|e| {
        e.usage = Some(Ok(
            json!({"total": 5_000_000, "exact": true, "scanned_at": 1000, "categories": [{"key": "worlds", "size": 3_000_000, "exact": true}],
            "worlds": [], "more_worlds": 0, "instances": []}),
        ));
        e.folder = Some(Ok(
            json!({"path": "/data", "is_default": true, "locked": false, "pending": ""}),
        ));
        e.paths = Some(Ok(
            json!({"data": "/d", "logs": "/l", "instances": "/i", "themes": "/t"}),
        ));
    });
    assert!(non_blank(&h.show(&look, "settings-storage")));
    t::mount("settings", &[("section", "updates")]);
    t::page_mut_env(|e| {
        e.update.status = Some(
            json!({"state": "available", "latest": "9.9.9", "current": "1.1.0", "asset": {"kind": "installer", "size": 4_000_000}, "notes": "Notes"}),
        )
    });
    assert!(d.get_fields().iter().any(|f| f.key == "upd-install"));
    // installing waits for a click and a confirmation
    win.global::<IData>()
        .invoke_field_act("u7".into(), "upd-install".into());
    assert!(win.global::<IData>().get_dialog_open(), "the confirmation");
    t5::close_dialog();

    // ---- the theme editor previews live and puts the look back when closed
    t::mount("settings", &[("section", "appearance")]);
    win.global::<IData>()
        .invoke_field_act("u7".into(), "theme-customize".into());
    assert!(win.global::<IData>().get_dialog_open());
    assert!(win.global::<IData>().get_dialog_fields().row_count() > 10);
    win.global::<IData>()
        .invoke_field_slider("dialog".into(), "te-radius".into(), 1.0);
    assert!(t::preview_dirty());
    win.global::<IData>().invoke_dialog_closed();
    assert!(!win.global::<IData>().get_dialog_open());
    assert!(
        !t::preview_dirty(),
        "closing the editor puts the saved look back"
    );

    // ---- Security
    t::mount("security", &[]);
    t::security(
        json!({"worst": "ok", "items": [{"label": "Sandbox", "detail": "on", "state": "ok"}], "privacy": ["Nothing leaves this computer"],
               "stats": {"cache_bytes": 4096, "microsoft_login": true, "tokens": 1}}),
        vec![json!({"t": 1_700_000_000, "action": "install", "name": "Sodium"})],
    );
    assert!(d.get_fields().iter().any(|f| f.key == "sec-tokens"));
    assert!(d.get_fields().iter().any(|f| f.key == "audit-row"));
    assert!(non_blank(&h.show(&look, "security")));
    // typing in the audit search filters the rows without building its own box again (it would lose the focus)
    let search_card = || {
        [
            d.get_groups(),
            d.get_groups_l(),
            d.get_groups_r(),
            d.get_groups_b(),
        ]
        .into_iter()
        .flat_map(|m| m.iter().collect::<Vec<_>>())
        .find(|g| g.fields.iter().any(|f| f.key == "audit-search"))
        .expect("the audit card")
    };
    let typed_in = search_card();
    win.global::<IData>()
        .invoke_field_edited("u7".into(), "audit-search".into(), "zzz".into());
    let after = search_card();
    assert!(
        typed_in.fields == after.fields,
        "the search box was rebuilt"
    );
    assert!(
        after.fields.iter().all(|f| f.key != "audit-row"),
        "filtered"
    );
    win.global::<IData>()
        .invoke_field_edited("u7".into(), "audit-search".into(), "".into());
    // forgetting sign-ins asks first
    let i = d
        .get_fields()
        .iter()
        .position(|f| f.key == "sec-tokens")
        .unwrap();
    assert_eq!(d.get_fields().row_data(i).unwrap().options.row_count(), 1);
    win.global::<IData>()
        .invoke_field_chose("u7".into(), "sec-tokens".into(), 0);
    assert!(win.global::<IData>().get_dialog_open());
    t5::close_dialog();

    // ---- Design: 14 tabs, a theme preview that is not saved and is undone on leave
    t::mount("design", &[("tab", "foundations")]);
    assert_eq!(d.get_tabs().row_count(), 14);
    assert!(d.get_fields().row_count() > 40);
    win.global::<IData>()
        .invoke_field_chose("u7h".into(), "gx-theme".into(), 1);
    assert!(t::preview_dirty());
    assert_eq!(
        core.store.get().ui()["theme"],
        json!("dark"),
        "previewing saves nothing"
    );
    d.invoke_tab_chose("motion".into());
    assert_eq!(t::section(), "motion");
    assert!(non_blank(&h.show(&look, "design")));
    t::mount("themelab", &[]);
    assert!(d.get_fields().row_count() > 30);

    // ---- leaving frees the page
    let held = rss_kb();
    t::leave();
    assert!(!t::held());
    assert!(!t::preview_dirty());
    for _ in 0..40 {
        t::mount("settings", &[("section", "storage")]);
        t::leave();
    }
    let after = rss_kb();
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("native-ui-u7");
    let _ = std::fs::create_dir_all(&dir);
    std::fs::write(
        dir.join("rss.json"),
        json!({"before_kb": before, "pages_open_kb": held, "after_40_visits_kb": after})
            .to_string(),
    )
    .unwrap();
    eprintln!(
        "U7 RSS: before {} MB, pages {} MB, after 40 visits {} MB",
        before / 1024,
        held / 1024,
        after / 1024
    );
    assert!(after < held + 30 * 1024, "no growth over repeated visits");
}
