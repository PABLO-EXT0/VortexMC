//! The U6 views drawn headless: Discover cards, Packs rows, Trash rows and a dialog, windowed from long lists, with their
//! pictures decoded at display size into the bounded cache, and the RSS they cost (numbers in docs/native-ui/U6-NOTES.md).
#![cfg(feature = "gui")]

use serde_json::json;
use slint::{ComponentHandle, Model};
use vx_ui::imgcache::Entry;
use vx_ui::pages::dialogs::{AskForm, Form};
use vx_ui::pages::port::{Ask, Block, Button, ButtonKind};
use vx_ui::pages::snap::*;
use vx_ui::shell::ui::U6Data;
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

fn look() -> serde_json::Value {
    let mut v = vx_ui::layouts::pick("vortex");
    v.insert("colors".into(), json!({}));
    v.insert("theme".into(), json!("dark"));
    v.insert("theme_id".into(), json!("dark"));
    serde_json::Value::Object(v)
}

fn cards(n: usize) -> Vec<CardSpec> {
    (0..n)
        .map(|i| CardSpec {
            key: format!("modrinth:p{i}"),
            title: format!("Project {i}"),
            meta: "by someone · 1.2M downloads".into(),
            summary: "Smoother lighting updates and fewer stutters when chunks load, with a long enough summary to wrap.".into(),
            tags: vec![("".into(), "Modrinth".into())],
            age: "updated 3 days ago".into(),
            icon_url: format!("https://cdn.modrinth.com/{i}.png"),
            acts: vec![ActSpec::new("install", "Install", "secondary"), ActSpec::new("versions", "", "secondary").icon("layers")],
            ..CardSpec::default()
        })
        .collect()
}

fn png(path: &std::path::Path, side: u32) {
    let f = std::fs::File::create(path).unwrap();
    let mut enc = png::Encoder::new(f, side, side);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    let data: Vec<u8> = (0..side * side)
        .flat_map(|i| [(i % 251) as u8, 120, 200, 255])
        .collect();
    enc.write_header().unwrap().write_image_data(&data).unwrap();
}

fn dump(name: &str, p: &vx_ui::glass::Pixels) {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("u6");
    std::fs::create_dir_all(&dir).unwrap();
    let f = std::fs::File::create(dir.join(format!("{name}.png"))).unwrap();
    let mut enc = png::Encoder::new(f, p.w as u32, p.h as u32);
    enc.set_color(png::ColorType::Rgb);
    enc.set_depth(png::BitDepth::Eight);
    let rgb: Vec<u8> = p.data.chunks(4).flat_map(|c| [c[0], c[1], c[2]]).collect();
    enc.write_header().unwrap().write_image_data(&rgb).unwrap();
}

#[test]
fn views_draw_window_long_lists_and_keep_pictures_bounded() {
    vx_ui::i18n::set_locale("en");
    let h = Headless::new(1100, 800).unwrap();
    let blank = h.show(&look(), "home");
    let win = h.window();
    let mut icons = Icons::default();

    // Discover: 5000 results, only the window exists as elements
    let mut sn = Snap {
        page: "discover".into(),
        state: "ready".into(),
        cards: cards(5000),
        more_label: "Load more".into(),
        ..Snap::default()
    };
    sn.tabs = vec![
        ("mod".into(), "Mods".into(), 0),
        ("modpack".into(), "Modpacks".into(), 0),
    ];
    sn.tab = "mod".into();
    sn.field = Some(("Search".into(), "Search...".into()));
    sn.target = Some((
        "Install to".into(),
        "Alpha".into(),
        "Fabric 0.16 · Minecraft 1.21".into(),
    ));
    sn.count_text = "5000 results".into();
    let before = rss_kb();
    let missing = u6view::apply(win, &sn, 0.0, 860.0, 520.0, &mut icons);
    let d = win.global::<U6Data>();
    let shown = d.get_cards().row_count();
    assert!(
        shown > 0 && shown <= 12,
        "windowed: {shown} cards for 5000 results"
    );
    assert!(
        d.get_cards_total() > 5000.0 / 2.0 * 100.0,
        "the scrollbar spans every row"
    );
    assert_eq!(
        missing.len(),
        shown,
        "every shown picture is asked for, none decoded yet"
    );
    let first = h.show(&look(), "discover");
    assert_ne!(first.data, blank.data, "the page changes the picture");
    dump("discover", &first);

    // pictures: decoded at display size, cache bounded
    let dir = tempfile::tempdir().unwrap();
    let big = dir.path().join("big.png");
    png(&big, 1024);
    let px = u6view::decode_file(&big).expect("decode");
    assert!(
        px.w <= u6view::ICON_PX && px.h <= u6view::ICON_PX,
        "decoded at {}x{}, never the 1024 source",
        px.w,
        px.h
    );
    for k in &missing {
        icons.cache.put(k, Entry::Ready(px.clone()));
    }
    u6view::apply(win, &sn, 0.0, 860.0, 520.0, &mut icons);
    assert!(d.get_cards().row_data(0).unwrap().has_icon);
    for i in 0..5000 {
        icons.cache.put(&format!("k{i}"), Entry::Ready(px.clone()));
    }
    assert!(
        icons.cache.used() <= vx_ui::imgcache::DEFAULT_BUDGET,
        "bounded: {} bytes",
        icons.cache.used()
    );
    assert!(icons.cache.len() < 1000);

    // scrolling far down shows other cards, still a window
    u6view::apply(win, &sn, 40_000.0, 860.0, 520.0, &mut icons);
    let c = d.get_cards().row_data(0).unwrap();
    assert!(c.title.starts_with("Project ") && c.title != "Project 0");
    assert!(d.get_cards().row_count() <= 12);
    let rss_discover = rss_kb();

    // Packs: variable rows, headers and notes
    let mut rows = vec![RowSpec::header("On"), RowSpec::note("Order matters")];
    for i in 0..3000 {
        let mut r = RowSpec::row(&format!("p{i}"), &format!("Pack {i}"));
        r.toggle = "on".into();
        r.rank = (i + 1).to_string();
        r.sub = "1.0 · 2 kB".into();
        r.acts = vec![
            ActSpec::new("up", "", "secondary").icon("chevron-up"),
            ActSpec::new("remove", "", "secondary").icon("trash-2"),
        ];
        rows.push(r);
    }
    let sn = Snap {
        page: "packs".into(),
        state: "ready".into(),
        heading: "Alpha".into(),
        back_label: "Back to Alpha".into(),
        back_sub: "Fabric · 1.21".into(),
        rows,
        ..Snap::default()
    };
    u6view::apply(win, &sn, 100_000.0, 860.0, 520.0, &mut icons);
    let shown = d.get_rows().row_count();
    assert!(shown > 0 && shown < 30, "{shown} rows of 3002");
    let packs = h.show(&look(), "packs");
    assert_ne!(packs.data, first.data);
    dump("packs", &packs);

    // Trash with a meter, chips and a selection bar
    let mut sn = Snap {
        page: "trash".into(),
        state: "ready".into(),
        heading: "Trash".into(),
        subheading: "Deleted items wait here".into(),
        ..Snap::default()
    };
    sn.meter = Some((0.4, "3 items, 82.1 MB of 2 GB".into()));
    sn.kind_chips = vec![
        ActSpec::new("", "Everything", ""),
        ActSpec::new("mod", "Mod", ""),
    ];
    sn.selected_text = "2 selected".into();
    sn.selection_acts = vec![ActSpec::new(
        "restore_selected",
        "Restore selected",
        "secondary",
    )];
    let mut r = RowSpec::row("a", "Lithium");
    r.mono = "instances/survival/mods/lithium.jar".into();
    r.badges = vec![("warn".into(), "Leaving soon".into())];
    r.acts = vec![ActSpec::new("restore", "Restore", "secondary").icon("rotate-ccw")];
    sn.rows = vec![r];
    u6view::apply(win, &sn, 0.0, 860.0, 520.0, &mut icons);
    let trash = h.show(&look(), "trash");
    assert_ne!(trash.data, packs.data);
    dump("trash", &trash);

    // a dialog from an Ask: the typed word wakes the confirm button
    let (tx, _rx) = std::sync::mpsc::channel();
    let mut f = AskForm::new(
        Ask {
            title: "Delete Alpha for good".into(),
            blocks: vec![Block::TypeToConfirm {
                label: "Type Alpha to confirm".into(),
                word: "Alpha".into(),
            }],
            buttons: vec![Button::new(
                "confirm",
                "Delete for good".into(),
                ButtonKind::Danger,
            )],
            has_confirm: true,
        },
        tx,
    );
    u6view::apply_form(win, Some(&f));
    assert!(d.get_dlg_open());
    let enabled = |d: &U6Data| {
        d.get_dlg_buttons()
            .iter()
            .find(|b| b.id == "confirm")
            .map(|b| b.enabled)
    };
    assert_eq!(enabled(&d), Some(false));
    let with_dialog = h.show(&look(), "trash");
    assert_ne!(with_dialog.data, trash.data);
    dump("dialog", &with_dialog);
    f.text("type", "Alpha");
    u6view::apply_buttons(win, &f);
    assert_eq!(enabled(&d), Some(true));
    u6view::apply_form(win, None);
    assert!(!d.get_dlg_open());

    let after = rss_kb();
    let out = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("u6-rss.json");
    std::fs::write(
        &out,
        json!({"before_kb": before, "after_discover_kb": rss_discover, "after_all_kb": after})
            .to_string(),
    )
    .unwrap();
    eprintln!("u6 rss: before {before} kB, after discover {rss_discover} kB, after all {after} kB");
    assert!(
        after.saturating_sub(before) < 60_000,
        "the three pages cost {} kB",
        after - before
    );
}
