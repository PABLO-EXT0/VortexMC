//! components/ui.js: the shared builders' behaviour as data: button variants/sizes and the states a button walks
//! (idle, busy, progress fill, success for 1.4 s, error nudge), toggle button, banner roles, badge classes,
//! removable chips, page header, progress bar / ring maths (value 0..1 or indeterminate), skeleton lines.

use super::format::format_percent;
use crate::i18n::t_with;

pub const SUCCESS_MS: u64 = 1400;
pub const RING_R: f64 = 16.0;
pub const RING_C: f64 = 2.0 * std::f64::consts::PI * RING_R;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Variant {
    #[default]
    Secondary,
    Primary,
    Ghost,
    Danger,
    DangerQuiet,
}

impl Variant {
    pub fn parse(s: &str) -> Self {
        match s {
            "primary" => Self::Primary,
            "ghost" => Self::Ghost,
            "danger" => Self::Danger,
            "danger-quiet" => Self::DangerQuiet,
            _ => Self::Secondary,
        }
    }
    /// CSS class suffix of the webview build (kept so the gallery can name states the same way).
    pub fn class(self) -> &'static str {
        match self {
            Self::Secondary => "",
            Self::Primary => " btn-primary",
            Self::Ghost => " btn-ghost",
            Self::Danger => " btn-danger",
            Self::DangerQuiet => " btn-danger-quiet",
        }
    }
    /// Only a primary button carries the sheen band.
    pub fn sheen(self) -> bool {
        self == Self::Primary
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Size {
    Sm,
    #[default]
    Md,
    Lg,
}

impl Size {
    pub fn parse(s: &str) -> Self {
        match s {
            "sm" => Self::Sm,
            "lg" => Self::Lg,
            _ => Self::Md,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BtnState {
    Idle,
    Busy,
    Progress(f64),
    Success,
    Error,
}

/// What the button shows for a state. `busy` and progress ignore clicks.
#[derive(Debug, Clone, PartialEq)]
pub struct BtnView {
    pub aria_busy: bool,
    pub fill: Option<f64>,
    pub progress_pct: Option<u32>,
    pub check: bool,
    pub nudge: bool,
    pub accepts_click: bool,
    /// The state clears itself after this many ms (success).
    pub clears_after: Option<u64>,
}

pub fn button_view(s: BtnState, disabled: bool) -> BtnView {
    let mut v = BtnView {
        aria_busy: false,
        fill: None,
        progress_pct: None,
        check: false,
        nudge: false,
        accepts_click: !disabled,
        clears_after: None,
    };
    match s {
        BtnState::Idle => {}
        BtnState::Busy => {
            v.aria_busy = true;
            v.accepts_click = false;
        }
        BtnState::Progress(p) => {
            let p = p.clamp(0.0, 1.0);
            v.aria_busy = true;
            v.fill = Some(p);
            v.progress_pct = Some((p * 100.0).round() as u32);
            v.accepts_click = false;
        }
        BtnState::Success => {
            v.check = true;
            v.clears_after = Some(SUCCESS_MS);
        }
        BtnState::Error => v.nudge = true,
    }
    v
}

/// toggleButton: a click flips aria-pressed and reports the new state.
pub fn toggle(pressed: bool) -> bool {
    !pressed
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BannerKind {
    Info,
    Success,
    Warning,
    Danger,
    Offline,
}

impl BannerKind {
    pub fn icon(self) -> &'static str {
        match self {
            Self::Info => "info",
            Self::Success => "circle-check",
            Self::Warning => "triangle-alert",
            Self::Danger => "circle-x",
            Self::Offline => "wifi-off",
        }
    }
    /// A danger banner interrupts (role alert); the rest are polite status.
    pub fn role(self) -> &'static str {
        if self == Self::Danger {
            "alert"
        } else {
            "status"
        }
    }
}

/// badge(): classes and flags. kind: "" | ok | warn | bad | info | accent.
pub fn badge_class(kind: &str, dot: bool, live: bool, count: bool) -> String {
    format!(
        "badge{}{}{}{}",
        if kind.is_empty() {
            String::new()
        } else {
            format!(" badge-{kind}")
        },
        if dot || live { " badge-dot" } else { "" },
        if live { " badge-live" } else { "" },
        if count { " badge-count" } else { "" }
    )
}

pub fn chip_remove_label(label: &str) -> String {
    t_with("ui.remove_label", &[("label", label)])
}

/// progressBar / ring value: None = indeterminate (ring shows a quarter arc), else clamped 0..1.
#[derive(Debug, Clone, PartialEq)]
pub struct Progress {
    pub indeterminate: bool,
    pub p: f64,
    /// aria-valuenow (percent), absent when indeterminate.
    pub now: Option<u32>,
    pub dash_offset: f64,
    pub label: String,
}

pub fn progress(value: Option<f64>, show_value: bool) -> Progress {
    let p = value.map_or(0.25, |v| v.clamp(0.0, 1.0));
    Progress {
        indeterminate: value.is_none(),
        p,
        now: value.map(|_| (p * 100.0).round() as u32),
        dash_offset: RING_C * (1.0 - p),
        label: if show_value && value.is_some() {
            format_percent(p)
        } else {
            String::new()
        },
    }
}

/// skeletonLines: the last line is short.
pub fn skeleton_lines(n: usize) -> Vec<bool> {
    (0..n).map(|i| i + 1 == n).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn variants_and_sizes() {
        assert_eq!(Variant::parse("danger-quiet").class(), " btn-danger-quiet");
        assert_eq!(Variant::parse("nope"), Variant::Secondary);
        assert!(Variant::Primary.sheen() && !Variant::Ghost.sheen());
        assert_eq!(Size::parse("lg"), Size::Lg);
        assert_eq!(Size::parse("x"), Size::Md);
    }

    #[test]
    fn button_states_never_change_width_and_block_clicks_when_busy() {
        let v = button_view(BtnState::Busy, false);
        assert!(v.aria_busy && !v.accepts_click);
        let v = button_view(BtnState::Progress(1.7), false);
        assert_eq!(
            (v.fill, v.progress_pct, v.aria_busy),
            (Some(1.0), Some(100), true)
        );
        assert_eq!(
            button_view(BtnState::Progress(-1.0), false).progress_pct,
            Some(0)
        );
        let v = button_view(BtnState::Success, false);
        assert!(v.check && v.clears_after == Some(1400) && v.accepts_click);
        assert!(button_view(BtnState::Error, false).nudge);
        assert!(!button_view(BtnState::Idle, true).accepts_click);
        assert_eq!(
            button_view(BtnState::Idle, false),
            BtnView {
                aria_busy: false,
                fill: None,
                progress_pct: None,
                check: false,
                nudge: false,
                accepts_click: true,
                clears_after: None
            }
        );
    }

    #[test]
    fn toggle_flips() {
        assert!(toggle(false) && !toggle(true));
    }

    #[test]
    fn banners() {
        assert_eq!(BannerKind::Danger.role(), "alert");
        assert_eq!(BannerKind::Offline.role(), "status");
        assert_eq!(BannerKind::Offline.icon(), "wifi-off");
        assert_eq!(BannerKind::Warning.icon(), "triangle-alert");
    }

    #[test]
    fn badge_classes() {
        assert_eq!(badge_class("", false, false, false), "badge");
        assert_eq!(
            badge_class("ok", true, false, false),
            "badge badge-ok badge-dot"
        );
        assert_eq!(
            badge_class("ok", false, true, false),
            "badge badge-ok badge-dot badge-live"
        );
        assert_eq!(
            badge_class("info", false, false, true),
            "badge badge-info badge-count"
        );
    }

    #[test]
    fn chip_label() {
        crate::i18n::set_locale("en");
        assert!(chip_remove_label("Fabric").contains("Fabric"));
    }

    #[test]
    fn progress_maths() {
        crate::i18n::set_locale("en");
        let p = progress(Some(0.5), true);
        assert_eq!((p.now, p.label.as_str()), (Some(50), "50%"));
        assert!((p.dash_offset - RING_C / 2.0).abs() < 1e-9);
        let i = progress(None, true);
        assert!(i.indeterminate && i.now.is_none() && i.label.is_empty() && i.p == 0.25);
        assert_eq!(progress(Some(9.0), false).now, Some(100));
        assert_eq!(progress(Some(-1.0), false).p, 0.0);
    }

    #[test]
    fn skeleton() {
        assert_eq!(skeleton_lines(3), [false, false, true]);
        assert!(skeleton_lines(0).is_empty());
    }
}
