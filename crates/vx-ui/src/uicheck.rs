//! Dev-only layout check (feature `uicheck`, built with `SLINT_EMIT_DEBUG_INFO=1`): after a page paints, walks every visible
//! element and reports any whose rect leaves the window or its enclosing `Card` sideways. Run by `cargo xtask uicheck`.
use crate::shell::ui::AppWindow;
use i_slint_backend_testing::{ElementHandle, ElementQuery};
use slint::ComponentHandle;
use std::ops::ControlFlow;

const EPS: f32 = 1.5;

struct R {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    name: String,
}

fn rect(e: &ElementHandle) -> R {
    let (p, s) = (e.absolute_position(), e.size());
    let ty = e.type_name().map(|t| t.to_string()).unwrap_or_default();
    let id = e.id().map(|t| t.to_string()).unwrap_or_default();
    let label = e
        .accessible_label()
        .map(|t| t.to_string())
        .unwrap_or_default();
    R {
        x: p.x,
        y: p.y,
        w: s.width,
        h: s.height,
        name: format!(
            "{ty}[{id}]{}",
            if label.is_empty() {
                String::new()
            } else {
                format!(" \"{}\"", label.chars().take(40).collect::<String>())
            }
        ),
    }
}

/// Findings for the current frame: "<element> x1..x2 leaves <window|card> x1..x2".
pub fn check(win: &AppWindow) -> Vec<String> {
    let ww = win.window().size().width as f32 / win.window().scale_factor();
    let all = ElementQuery::from_root(win)
        .match_predicate(|_| true)
        .find_all();
    let mut out = Vec::new();
    // the compositor may have clamped the window: then the run did not test the width it claims
    if let Some(want) = std::env::var("VORTEXMC_UI_CHECK_W")
        .ok()
        .and_then(|v| v.parse::<f32>().ok())
    {
        if (ww - want).abs() > 1.0 {
            out.push(format!(
                "window is {ww:.0} logical wide, wanted {want:.0} x 0..0 window size"
            ));
        }
    }
    for e in &all {
        let r = rect(e);
        if r.w <= 0.0 || r.h <= 0.0 {
            continue;
        }
        if r.x + r.w > ww + EPS || r.x < -EPS {
            out.push(format!(
                "{} x {:.0}..{:.0} leaves the window (0..{:.0})",
                r.name,
                r.x,
                r.x + r.w,
                ww
            ));
        }
        let is_card = e.type_name().is_some_and(|t| t == "Card")
            || e.bases().is_some_and(|mut b| b.any(|t| t == "Card"));
        if !is_card {
            continue;
        }
        e.visit_descendants(|d| {
            let c = rect(&d);
            if c.w > 0.0
                && c.h > 0.0
                && c.y + c.h > r.y
                && c.y < r.y + r.h
                && (c.x + c.w > r.x + r.w + EPS || c.x < r.x - EPS)
            {
                out.push(format!(
                    "{} x {:.0}..{:.0} leaves {} {:.0}..{:.0}",
                    c.name,
                    c.x,
                    c.x + c.w,
                    r.name,
                    r.x,
                    r.x + r.w
                ));
            }
            ControlFlow::<()>::Continue(())
        });
    }
    // one line per span: the named component (Btn, TabsRow ...) beats its Rectangle/TouchArea/Ring innards
    let mut best: std::collections::BTreeMap<String, String> = Default::default();
    for l in out {
        let key = l.split(" x ").nth(1).unwrap_or(&l).to_string();
        let plain = l.starts_with(|c: char| "[RFTHVPI".contains(c))
            && !l.contains("[Btn")
            && !l.contains("TabsRow");
        let e = best.entry(key).or_insert_with(|| l.clone());
        if !plain
            && (e.starts_with("Rectangle")
                || e.starts_with("Focus")
                || e.starts_with("Touch")
                || e.starts_with("Ring")
                || e.starts_with("Horiz")
                || e.starts_with("Vert")
                || e.starts_with("Path")
                || e.starts_with("[]"))
        {
            *e = l;
        }
    }
    best.into_values().collect()
}
