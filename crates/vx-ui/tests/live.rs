//! Live switching on one window: layout, theme, glass and the rail change by property writes and leave no stale state;
//! plus the RSS cost of glass (numbers go to target/native-ui-golden/rss.json and docs/native-ui/U3-NOTES.md).
#![cfg(feature = "gui")]

use serde_json::{json, Value};
use slint::ComponentHandle;
use vx_ui::shell::ui::LayoutTheme;
use vx_ui::shell_layout::Headless;

fn look(layout: &str, theme: &str) -> Value {
    let mut v = if layout == "vortex" {
        let mut m = vx_ui::layouts::pick("vortex");
        m.insert("colors".into(), json!({}));
        m
    } else {
        vx_ui::layouts::pick(layout)
    };
    v.insert("theme".into(), json!(theme));
    v.insert("theme_id".into(), json!(theme));
    Value::Object(v)
}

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

// One test: Slint windows belong to one thread for the life of the process.
#[test]
fn live_switching_and_the_cost_of_glass() {
    let h = Headless::new(1100, 800).unwrap();
    switching(&h);
    partial_redraw_equals_full(&h);
    wallpaper(&h);
    glass_cost(&h);
}

/// The real window draws only what changed (dirty regions on a reused buffer). A page switch must leave exactly what a full
/// draw of the new page would: anything else is the ghosting the owner saw (stale text, half-cleared cards).
fn partial_redraw_equals_full(h: &Headless) {
    for layout in ["vortex", "prismlayout", "critlayout"] {
        let ui = look(layout, "dark");
        let routes = [
            "home",
            "discover",
            "instances",
            "horizon",
            "accounts",
            "settings",
            "home",
        ];
        h.show(&ui, routes[0]);
        for r in &routes[1..] {
            let partial = h.show(&ui, r);
            let full = h.show_full(&ui, r);
            let bad = (0..full.data.len() / 4)
                .filter(|i| partial.data[i * 4..i * 4 + 3] != full.data[i * 4..i * 4 + 3])
                .count();
            assert_eq!(bad, 0, "{layout}: switching to {r} left {bad} stale pixels");
        }
    }
}

fn switching(h: &Headless) {
    let g = || h.window().global::<LayoutTheme>();
    let first = h.show(&look("critlayout", "dark"), "home");
    assert_eq!(
        (g().get_rail_w(), g().get_top_h(), g().get_bar_full()),
        (80.0, 62.0, false)
    );
    let leather = h.show(&look("leatherlayout", "dark"), "instances");
    assert_eq!(
        (
            g().get_rail_w(),
            g().get_top_h(),
            g().get_bar_full(),
            g().get_labels()
        ),
        (208.0, 48.0, true, true)
    );
    assert!(
        first.data != leather.data,
        "first and leather frames identical; first px {:?}",
        &first.data[..8]
    );
    let mut glassy = look("prismlayout", "glass-dark");
    glassy["surface_style"] = json!("auto"); // Prism's own look is solid; the player asks for glass
    let prism = h.show(&glassy, "home");
    assert!(!g().get_rail() && g().get_glass_on() && g().get_status_h() == 52.0);
    assert!(g().get_sheen_on());
    let xmcl = h.show(&look("xmcllayout", "light"), "home");
    assert!((g().get_rail_w(), g().get_top_h()) == (80.0, 30.0) && !g().get_glass_on());
    assert_ne!(prism.data, xmcl.data);
    // the selected item follows the page
    let sel = |name: &str| {
        let items = g().get_items();
        (0..slint::Model::row_count(&items))
            .filter_map(|i| slint::Model::row_data(&items, i))
            .find(|e| e.selected)
            .map(|e| e.id.to_string())
            .unwrap_or_else(|| name.into())
    };
    h.show(&look("critlayout", "dark"), "instance");
    assert_eq!(
        sel("-"),
        "instances",
        "a child page keeps its parent's tab selected"
    );
    let again = h.show(&look("critlayout", "dark"), "home");
    let bad: Vec<usize> = (0..first.data.len() / 4)
        .filter(|i| first.data[i * 4..i * 4 + 3] != again.data[i * 4..i * 4 + 3])
        .collect();
    let bbox = bad.iter().fold((9999, 9999, 0, 0), |b, i| {
        (
            b.0.min(i % 1100),
            b.1.min(i / 1100),
            b.2.max(i % 1100),
            b.3.max(i / 1100),
        )
    });
    let dump = |n: &str, p: &vx_ui::glass::Pixels| {
        let f = std::fs::File::create(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../target/native-ui-golden")
                .join(n),
        )
        .unwrap();
        let mut e = png::Encoder::new(std::io::BufWriter::new(f), p.w as u32, p.h as u32);
        e.set_color(png::ColorType::Rgba);
        e.set_depth(png::BitDepth::Eight);
        e.write_header().unwrap().write_image_data(&p.data).unwrap();
    };
    dump("live-first.png", &first);
    dump("live-again.png", &again);
    // Only glyph anti-aliasing may move (the title lands on a sub-pixel the first time); nothing else may differ.
    assert!(
        bad.len() * 1000 < first.data.len() / 4 && bbox.1 >= 20 && bbox.3 <= 40,
        "going back draws what the first draw did: {} px differ within {:?}",
        bad.len(),
        bbox
    );
    // reduced transparency and Lite turn glass off at once
    let mut ui = look("vortex", "glass-dark");
    ui["lite"] = json!(true);
    h.show(&ui, "home");
    assert!(!g().get_glass_on() && !g().get_sheen_on());
    // reduced motion: the rail does not slide
    let mut ui = look("vortex", "dark");
    ui["reduced_motion"] = json!(true);
    h.show(&ui, "home");
    assert_eq!(g().get_dur_2(), 0);
}

fn wallpaper(h: &Headless) {
    let dir = tempfile::tempdir().unwrap();
    let name = "0123456789abcdef.png";
    let f = std::fs::File::create(dir.path().join(name)).unwrap();
    let mut e = png::Encoder::new(std::io::BufWriter::new(f), 64, 36);
    e.set_color(png::ColorType::Rgb);
    e.set_depth(png::BitDepth::Eight);
    e.write_header()
        .unwrap()
        .write_image_data(&[220u8, 30, 30].repeat(64 * 36))
        .unwrap();
    vx_ui::shell_layout::set_backgrounds_dir(dir.path().to_path_buf());
    let g = || h.window().global::<LayoutTheme>();
    let plain = h.show(&look("critlayout", "dark"), "home");
    assert!(!g().get_backdrop_on());
    let mut ui = look("critlayout", "dark");
    ui["bg_image"] = json!(name);
    ui["bg_blur"] = json!(4);
    let pic = h.show(&ui, "home");
    assert!(
        g().get_backdrop_on() && !g().get_glass_on(),
        "a picture shows under a solid look too"
    );
    let px = |p: &vx_ui::glass::Pixels| p.px(700, 400);
    assert!(
        px(&pic)[0] as i32 > px(&pic)[1] as i32 + 25,
        "the page area wears the picture: {:?}",
        px(&pic)
    );
    assert!(
        px(&plain)[0] <= px(&plain)[1],
        "no picture, no red: {:?}",
        px(&plain)
    );
    // a name the backend never stores is not opened
    ui["bg_image"] = json!("../../etc/passwd");
    h.show(&ui, "home");
    assert!(!g().get_backdrop_on());
    ui["bg_image"] = json!("");
    h.show(&ui, "home");
    assert!(
        !g().get_backdrop_on(),
        "clearing the picture frees the buffers"
    );
}

fn glass_cost(h: &Headless) {
    h.show(&look("vortex", "dark"), "home");
    h.show(&look("vortex", "dark"), "home");
    let off = rss_kb();
    h.show(&look("vortex", "glass-dark"), "home");
    let on = rss_kb();
    let t = vx_ui::glass::render(&look("vortex", "glass-dark"), 1100, 800, None, false);
    h.show(&look("vortex", "dark"), "home");
    let back = rss_kb();
    let report = json!({"window": "1100x800", "rss_kb_glass_off": off, "rss_kb_glass_on": on, "rss_kb_back_off": back,
        "texture_bytes": t.bytes(), "backdrop_bytes": t.backdrop.bytes(), "glass_bytes": t.glass.as_ref().map(|g| g.bytes())});
    let out =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/native-ui-golden");
    std::fs::create_dir_all(&out).unwrap();
    std::fs::write(
        out.join("rss.json"),
        serde_json::to_string_pretty(&report).unwrap(),
    )
    .unwrap();
    assert!(
        t.bytes() < 4 * 1024 * 1024,
        "both textures stay under 4 MB: {}",
        t.bytes()
    );
    assert!(
        on.saturating_sub(off) < 24 * 1024,
        "glass adds under 24 MB of RSS: {} kB",
        on.saturating_sub(off)
    );
}
