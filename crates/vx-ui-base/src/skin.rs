//! The page-body styling of each layout (css/layouts/*layout.css `cr-*`, `lr-*`, `pl-*`, `xm-*` measures), as data.
//!
//! One page body is drawn for every layout (Decisions.md 22); the layout's own measures reach it through the `Skin`
//! global (ui/theme.slint): the page's padding and column width, the card and button radii, the hairline colour, and
//! whether Prism's tile grid and side tab list replace the grid of cards and the tab strip. Switching layout is a batch
//! of property writes: nothing is built for a layout that is not active.

use crate::theme::Theme;

#[derive(Clone, Debug, PartialEq)]
pub struct Skin {
    pub look: &'static str,
    /// Padding around the page (Crit 28, Prism 12, the rest 24).
    pub page_pad: f64,
    /// Widest the page column grows (Crit and Leather 980); 0 = the whole width.
    pub col_max: f64,
    /// Leather centres the column (`margin-inline: auto`); Crit's hugs the left.
    pub centred: bool,
    pub card_r: f64,
    pub btn_r: f64,
    /// The token the hairlines use (`--cr-soft`, `--pl-rule`, `--xm-rule`, else `--border`).
    pub rule: &'static str,
    /// Prism: instances as grouped tiles, the instance window's pages as a side list.
    pub prism: bool,
    pub tile_w: f64,
    pub tile_h: f64,
    pub tile_gap: f64,
    pub group_h: f64,
    pub side_w: f64,
    pub row_h: f64,
    /// Crit and Leather: Settings and Accounts are framed modals; Settings is grouped by `CRIT_SETTINGS`.
    pub crit: bool,
    /// XMCL: overlines over section titles, rounded rows.
    pub xmcl: bool,
}

/// The skin of `layout`, measures read from the stylesheets through `t` (same fallbacks as the CSS).
pub fn skin(layout: &str, t: &Theme) -> Skin {
    let px = |n: &str, d: f64| t.px(n).unwrap_or(d);
    let base = Skin {
        look: "vortexlayout",
        page_pad: 24.0,
        col_max: 0.0,
        centred: false,
        card_r: px("--radius", 12.0),
        btn_r: px("--radius-sm", 8.0),
        rule: "--border",
        prism: false,
        tile_w: 0.0,
        tile_h: 0.0,
        tile_gap: 0.0,
        group_h: 0.0,
        side_w: 0.0,
        row_h: 0.0,
        crit: false,
        xmcl: false,
    };
    match layout {
        "critlayout" | "leatherlayout" => {
            let leather = layout == "leatherlayout";
            Skin {
                look: if leather {
                    "leatherlayout"
                } else {
                    "critlayout"
                },
                page_pad: px("--cr-pad", 28.0),
                col_max: px("--cr-col", 980.0),
                centred: true,
                card_r: px("--cr-card-r", 14.0),
                btn_r: px("--cr-btn-r", if leather { 8.0 } else { 10.0 }),
                rule: "--cr-soft",
                crit: true,
                ..base
            }
        }
        "prismlayout" => Skin {
            look: "prismlayout",
            page_pad: px("--pl-pad", 12.0),
            card_r: px("--radius-sm", 4.0),
            btn_r: px("--radius-sm", 4.0),
            rule: "--pl-rule",
            prism: true,
            tile_w: px("--pl-tile-w", 100.0),
            tile_h: px("--pl-tile-icon", 48.0)
                + px("--pl-tile-label-h", 23.0)
                + 2.0 * px("--pl-gap", 6.0),
            tile_gap: px("--pl-tile-gap", 5.0),
            group_h: px("--pl-group-h", 24.0),
            side_w: px("--pl-sidelist-w", 132.0).max(150.0),
            row_h: px("--pl-sidelist-row-h", 32.0),
            ..base
        },
        "xmcllayout" => Skin {
            look: "xmcllayout",
            card_r: px("--xm-card-r", 16.0),
            btn_r: px("--xm-row-r", 12.0),
            rule: "--xm-rule",
            xmcl: true,
            ..base
        },
        _ => base,
    }
}

static LEATHER_ON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Whether Leather is the layout on screen (the Discover cards are laid out 3 across at Leather's size only then).
pub fn leather_on() -> bool {
    LEATHER_ON.load(std::sync::atomic::Ordering::Relaxed)
}

pub fn set_leather_on(on: bool) {
    LEATHER_ON.store(on, std::sync::atomic::Ordering::Relaxed);
}

static PRISM_ON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Whether Prism is the layout on screen (Discover is then a one-column resource browser).
pub fn prism_on() -> bool {
    PRISM_ON.load(std::sync::atomic::Ordering::Relaxed)
}

pub fn set_prism_on(on: bool) {
    PRISM_ON.store(on, std::sync::atomic::Ordering::Relaxed);
}

static XMCL_ON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// XMCL is the layout on screen.
pub fn xmcl_on() -> bool {
    XMCL_ON.load(std::sync::atomic::Ordering::Relaxed)
}

pub fn set_xmcl_on(on: bool) {
    XMCL_ON.store(on, std::sync::atomic::Ordering::Relaxed);
}

static CRIT_ON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Crit is the layout on screen.
pub fn crit_on() -> bool {
    CRIT_ON.load(std::sync::atomic::Ordering::Relaxed)
}

pub fn set_crit_on(on: bool) {
    CRIT_ON.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// The VortexMC layout is on screen: Prism, XMCL, Crit and Leather keep their own Discover behaviour.
pub fn unified() -> bool {
    !(prism_on() || leather_on() || xmcl_on() || crit_on())
}

/// How many tiles of `tile_w` with `gap` between fit in `avail` (at least one).
pub fn tile_cols(avail: f64, tile_w: f64, gap: f64) -> usize {
    (((avail + gap) / (tile_w + gap)).floor() as usize).max(1)
}

/// The page column inside `width`: its left edge and its width.
pub fn column(width: f64, s: &Skin) -> (f64, f64) {
    let avail = (width - 2.0 * s.page_pad).max(0.0);
    let w = if s.col_max > 0.0 {
        avail.min(s.col_max)
    } else {
        avail
    };
    let x = if s.centred {
        (width - w) / 2.0
    } else {
        s.page_pad
    };
    (x, w)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(col_max: f64, centred: bool) -> Skin {
        Skin {
            look: "x",
            page_pad: 28.0,
            col_max,
            centred,
            card_r: 0.0,
            btn_r: 0.0,
            rule: "--border",
            prism: false,
            tile_w: 0.0,
            tile_h: 0.0,
            tile_gap: 0.0,
            group_h: 0.0,
            side_w: 0.0,
            row_h: 0.0,
            crit: false,
            xmcl: false,
        }
    }

    #[test]
    fn tiles_fit() {
        assert_eq!(tile_cols(0.0, 100.0, 5.0), 1);
        assert_eq!(tile_cols(205.0, 100.0, 5.0), 2);
        assert_eq!(tile_cols(204.0, 100.0, 5.0), 1);
    }

    #[test]
    fn column_is_capped() {
        assert_eq!(column(1400.0, &s(980.0, false)), (28.0, 980.0));
        assert_eq!(column(1400.0, &s(980.0, true)), (210.0, 980.0));
        assert_eq!(column(800.0, &s(980.0, true)), (28.0, 744.0));
        assert_eq!(column(800.0, &s(0.0, false)), (28.0, 744.0));
    }

    fn of(layout: &str) -> Skin {
        let ui = serde_json::json!({"theme": "dark", "layout": layout});
        let mut t = Theme::new();
        t.apply(&ui);
        skin(layout, &t)
    }

    #[test]
    fn each_layout_reads_its_own_measures_from_the_stylesheet() {
        let c = of("critlayout");
        assert_eq!(
            (c.page_pad, c.col_max, c.card_r, c.btn_r),
            (28.0, 980.0, 14.0, 10.0)
        );
        assert!(c.crit && !c.prism && c.centred);
        let l = of("leatherlayout");
        assert_eq!((l.btn_r, l.centred, l.crit), (8.0, true, true));
        let p = of("prismlayout");
        assert_eq!(
            (p.page_pad, p.tile_w, p.tile_gap, p.group_h, p.side_w, p.row_h),
            (12.0, 100.0, 5.0, 24.0, 150.0, 32.0)
        );
        assert!(p.prism && p.tile_h > 60.0);
        let x = of("xmcllayout");
        assert!(x.xmcl && x.card_r >= x.btn_r);
        let v = of("vortex");
        assert_eq!((v.page_pad, v.col_max, v.look), (24.0, 0.0, "vortexlayout"));
    }
}
