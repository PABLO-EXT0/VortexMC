//! U5 page checks on the headless software renderer: the Instances page and the Instance page draw real data, a 300-mod list
//! creates only the rows near the view, scrolling moves the window, and leaving the page frees its state. Numbers (RSS) go
//! to target/native-ui-u5/rss.json and docs/native-ui/U5-NOTES.md.
#![cfg(feature = "gui")]

use serde_json::{json, Value};
use slint::{ComponentHandle, Model};
use vx_ui::pages_u5::testing as t;
use vx_ui::shell::ui::IData;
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
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("native-ui-u5");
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

fn mods(n: usize) -> Value {
    let list: Vec<Value> = (0..n)
        .map(|i| {
            json!({"path": format!("mods/mod{i}.jar"), "file": format!("mod{i}.jar"), "title": format!("Mod number {i}"), "mod_id": format!("mod{i}"),
                "enabled": i % 9 != 0, "tracked": i % 2 == 0, "source": if i % 2 == 0 {"modrinth"} else {"manual"}, "version": "1.2.3", "size": 150_000 + i * 100,
                "prov": {"state": if i % 2 == 0 {"verified"} else {"manual"}, "reason": "r"}, "project_id": format!("P{i}")})
        })
        .collect();
    json!({"mods": list, "history": [], "mc_version": "1.21", "loader": "fabric"})
}

fn instances(n: usize) -> Vec<Value> {
    (0..n)
        .map(|i| json!({"id": format!("inst{i}"), "name": format!("Instance {i}"), "mc_version": "1.21", "loader": if i % 3 == 0 { json!("fabric") } else { Value::Null },
            "playtime_s": 3600 * i, "last_played": 1_700_000_000 + i, "created": 1_600_000_000, "type": "java", "state": "idle"}))
        .collect()
}

// One test: Slint windows belong to one thread for the life of the process.
#[test]
fn instances_and_instance_pages_draw_and_free() {
    let h = Headless::new(1100, 800).unwrap();
    let win = h.window();
    let data = tempfile::tempdir().unwrap();
    vx_ui::i18n::set_locale("en");
    t::install_on(win, t::core(), data.path().to_path_buf());
    let look = json!({"theme": "dark", "theme_id": "dark"});
    let d = || win.global::<IData>();

    // ---- Instances: 200 instances in rows of cards, filters and the count
    let before = rss_kb();
    t::instances(instances(200), 876.0);
    assert_eq!(d().get_page(), "instances");
    assert!(d().get_many() && d().get_chips_visible());
    assert_eq!(d().get_count(), "200 instances");
    let rows = d().get_card_rows();
    assert_eq!(rows.row_count(), 100); // two cards per row at this width
    assert_eq!(rows.row_data(0).unwrap().cards.row_count(), 2);
    let card = rows.row_data(0).unwrap().cards.row_data(0).unwrap();
    assert_eq!(card.play_label, "Play");
    let px = h.show(&look, "instances");
    assert!(
        px.data.iter().any(|b| *b != px.data[0]),
        "the page drew something"
    );
    save(&px, "instances.png");
    let list_rss = rss_kb();

    // ---- New instance: each mod loader has its icon beside its name
    assert_eq!(
        t::new_instance_loader_icons(),
        ["box", "puzzle", "layers", "wrench", "zap"]
    );
    assert!(t::new_instance_name_stays(), "typing rebuilt the name box");
    assert_eq!(
        t::escape_with_a_menu_over_a_dialog(win),
        (false, true),
        "Esc closes the menu and leaves the dialog under it"
    );

    // ---- Prism with a saved "list" view still shows its tiles (it was a blank page in the real window)
    t::leave();
    let core = t::core();
    core.store.set(|s| vx_ui::store::AppState {
        config: Some(json!({"ui": {"layout": "prismlayout", "instances_view": "list"}})),
        ..s.clone()
    });
    t::install_on(win, core, data.path().to_path_buf());
    win.global::<vx_ui::shell::ui::Skin>().set_prism(true);
    t::instances(instances(3), 876.0);
    assert!(t::prism_rows() > 0, "no tiles");
    win.global::<vx_ui::shell::ui::Skin>().set_prism(false);
    t::leave();
    t::install_on(win, t::core(), data.path().to_path_buf());

    // ---- Instance page, Content tab, 300 mods: only the rows near the view are elements
    let inst = json!({"id": "big", "name": "Big Pack", "mc_version": "1.21", "loader": "fabric", "loader_version": "0.15", "memory_mb": 6144, "type": "java"});
    t::instance(inst.clone(), "mods", Some(mods(300)), 876.0);
    assert_eq!(d().get_page(), "instance");
    // rows with marks are two lines in a list of 600 px or less (mods.css container query): 64 or 104 px each
    assert!((300.0 * 64.0..=300.0 * 104.0).contains(&d().get_mod_total()));
    let first = d().get_mod_rows().row_count();
    assert!(first > 0 && first < 40, "window of {first} rows");
    assert_eq!(
        d().get_mod_rows().row_data(0).unwrap().title,
        "Mod number 0"
    );
    let px = h.show(&look, "instance");
    assert!(px.data.iter().any(|b| *b != px.data[0]));
    save(&px, "instance-mods.png");
    let mut peak = rss_kb();
    for step in 0..60 {
        t::scroll_mods(step as f32 * 300.0, 560.0);
        assert!(d().get_mod_rows().row_count() < 40);
        peak = peak.max(rss_kb());
    }
    t::scroll_mods(d().get_mod_total() - 500.0, 560.0);
    let last = d()
        .get_mod_rows()
        .row_data(d().get_mod_rows().row_count() - 1)
        .unwrap();
    assert_eq!(last.title, "Mod number 299");
    // the chips and the head read like the JS
    assert_eq!(d().get_mods_sub(), "300 mods · 34 turned off");
    assert!(d().get_mods_filter_visible());
    let page_rss = rss_kb();
    // RAM gate (PLAN.md 1.6): the Instance page with 300 mods may use at most 180 MB in the whole app; the backend is about 95 MB
    // of that (U1 notes), so the UI's share, measured from before the page, is at most 85 MB
    assert!(
        page_rss.saturating_sub(before) < 85 * 1024,
        "the 300-mod Instance page costs {} kB of RSS",
        page_rss.saturating_sub(before)
    );

    // ---- every tab draws without a backend answer yet
    for tab in [
        "overview",
        "worlds",
        "screenshots",
        "console",
        "health",
        "settings",
        "appearance",
    ] {
        t::instance(inst.clone(), tab, None, 1100.0);
        let px = h.show(&look, "instance");
        save(&px, &format!("instance-{tab}.png"));
        assert_eq!(d().get_tab(), tab);
    }

    // ---- Enter in a dialog's text field presses its primary button (issues.js, servers, rename)
    let (opened, after_enter, blank) = t::ignore_reason_flow();
    assert!(opened && blank && !after_enter);
    t::leave();

    // ---- leaving frees the page
    t::instance(inst.clone(), "mods", Some(mods(300)), 876.0);
    assert!(t::page_held());
    t::leave();
    assert!(!t::page_held());
    assert_eq!(d().get_page(), "");
    let after = rss_kb();

    // ---- a short soak: 40 visits of the 300-mod page do not make the process grow without bound
    for round in 0..40 {
        t::instance(inst.clone(), "mods", Some(mods(300)), 876.0);
        t::scroll_mods((round % 20) as f32 * 700.0, 560.0);
        t::leave();
    }
    let soaked = rss_kb();
    assert!(
        soaked < after + 20 * 1024,
        "RSS grew {} kB over 40 visits",
        soaked.saturating_sub(after)
    );

    let out = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("u5-rss.json");
    let _ = std::fs::write(&out, json!({"before_kb": before, "instances_200_kb": list_rss, "mods_300_kb": page_rss, "peak_while_scrolling_kb": peak, "after_leave_kb": after, "after_40_visits_kb": soaked}).to_string());
    eprintln!("RSS kB: before {before}, 200 instances {list_rss}, 300 mods {page_rss}, peak {peak}, after leaving {after}, after 40 more visits {soaked}");
}
