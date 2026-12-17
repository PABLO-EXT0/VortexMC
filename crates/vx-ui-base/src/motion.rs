//! motion/** and motion.css: the pure parts of the motion system as data and maths. Durations and easings are the
//! `--dur-*`/`--ease-*` tokens (resolved by `Theme`), multiplied by `--motion-scale` (0 for reduced motion, 0.5 for
//! Lite); the keyframes of motion.css (and the splash/accounts/notify sheets) are parsed from the real CSS so a native
//! animation reads the same from/to values, and the spring is the closed form of motion/spring.js. Slint `animate`
//! blocks take their duration and easing from here; nothing moves when `motion_scale` is 0.

use crate::theme::Theme;
use std::collections::BTreeMap;

// ---- math.js ------------------------------------------------------------------------------------------------------

/// "cubic-bezier(0.2, 0, 0, 1)" -> [0.2, 0, 0, 1].
pub fn parse_bezier(text: &str) -> Option<[f64; 4]> {
    let inner = text
        .trim()
        .strip_prefix("cubic-bezier(")?
        .strip_suffix(')')?;
    let v: Vec<f64> = inner
        .split(',')
        .map(|s| s.trim().parse::<f64>().ok().filter(|x| x.is_finite()))
        .collect::<Option<_>>()?;
    <[f64; 4]>::try_from(v).ok()
}

/// Easing for a cubic Bezier from (0,0) to (1,1): progress in, progress out (Newton, then bisection).
pub fn bezier(p: [f64; 4]) -> impl Fn(f64) -> f64 {
    let [x1, y1, x2, y2] = p;
    let (ax, bx, cx) = (3.0 * x1 - 3.0 * x2 + 1.0, 3.0 * x2 - 6.0 * x1, 3.0 * x1);
    let (ay, by, cy) = (3.0 * y1 - 3.0 * y2 + 1.0, 3.0 * y2 - 6.0 * y1, 3.0 * y1);
    let x = move |t: f64| ((ax * t + bx) * t + cx) * t;
    let y = move |t: f64| ((ay * t + by) * t + cy) * t;
    let dx = move |t: f64| (3.0 * ax * t + 2.0 * bx) * t + cx;
    move |p| {
        if p <= 0.0 {
            return 0.0;
        }
        if p >= 1.0 {
            return 1.0;
        }
        let mut t = p;
        for _ in 0..8 {
            let err = x(t) - p;
            if err.abs() < 1e-5 {
                return y(t);
            }
            let d = dx(t);
            if d.abs() < 1e-6 {
                break;
            }
            t -= err / d;
        }
        let (mut lo, mut hi) = (0.0, 1.0);
        t = p;
        for _ in 0..24 {
            let err = x(t) - p;
            if err.abs() < 1e-5 {
                break;
            }
            if err > 0.0 {
                hi = t;
            } else {
                lo = t;
            }
            t = (lo + hi) / 2.0;
        }
        y(t)
    }
}

/// "linear(0, 0.5 40%, 1)" -> points with every x filled in (missing ones spread evenly, as CSS does).
pub fn parse_linear(text: &str) -> Option<Vec<(f64, f64)>> {
    let inner = text.trim().strip_prefix("linear(")?.strip_suffix(')')?;
    let mut pts: Vec<(Option<f64>, f64)> = vec![];
    for part in inner.split(',') {
        let mut bits = part.split_whitespace();
        let y: f64 = bits.next()?.parse().ok().filter(|v: &f64| v.is_finite())?;
        let xs: Vec<f64> = bits
            .map(|b| {
                b.strip_suffix('%')
                    .and_then(|n| n.parse::<f64>().ok())
                    .map(|n| n / 100.0)
            })
            .collect::<Option<_>>()?;
        if xs.is_empty() {
            pts.push((None, y));
        } else {
            for x in xs {
                pts.push((Some(x), y));
            }
        }
    }
    if pts.len() < 2 {
        return None;
    }
    pts[0].0.get_or_insert(0.0);
    let last = pts.len() - 1;
    pts[last].0.get_or_insert(1.0);
    for i in 1..pts.len() {
        if let (Some(a), Some(b)) = (pts[i - 1].0, pts[i].0) {
            pts[i].0 = Some(b.max(a));
        }
    }
    let mut i = 1;
    while i < pts.len() {
        if pts[i].0.is_none() {
            let mut j = i;
            while pts[j].0.is_none() {
                j += 1;
            }
            let a = pts[i - 1].0?;
            let step = (pts[j].0? - a) / (j - i + 1) as f64;
            for k in i..j {
                pts[k].0 = Some(a + step * (k - i + 1) as f64);
            }
            i = j;
        }
        i += 1;
    }
    Some(
        pts.into_iter()
            .map(|(x, y)| (x.unwrap_or(0.0), y))
            .collect(),
    )
}

pub fn linear_ease(pts: Vec<(f64, f64)>) -> impl Fn(f64) -> f64 {
    move |p| {
        if p <= pts[0].0 {
            return pts[0].1;
        }
        for i in 1..pts.len() {
            let (x1, y1) = pts[i];
            if p <= x1 {
                let (x0, y0) = pts[i - 1];
                return if x1 == x0 {
                    y1
                } else {
                    y0 + (y1 - y0) * (p - x0) / (x1 - x0)
                };
            }
        }
        pts[pts.len() - 1].1
    }
}

/// An easing function for any easing text the UI uses (`cubic-bezier()` or `linear()`).
pub fn ease_from(text: &str) -> Option<Box<dyn Fn(f64) -> f64>> {
    if let Some(b) = parse_bezier(text) {
        return Some(Box::new(bezier(b)));
    }
    parse_linear(text).map(|l| Box::new(linear_ease(l)) as Box<dyn Fn(f64) -> f64>)
}

/// "0.15s" or "150ms" -> milliseconds. Unknown text -> 0.
pub fn to_ms(text: &str) -> f64 {
    let t = text.trim();
    if let Some(n) = t.strip_suffix("ms") {
        n.trim().parse().unwrap_or(0.0)
    } else if let Some(n) = t.strip_suffix('s') {
        n.trim().parse::<f64>().map(|v| v * 1000.0).unwrap_or(0.0)
    } else {
        0.0
    }
}

/// Value of a tween at elapsed/duration; always lands exactly on `to`.
pub fn tween_at(from: f64, to: f64, elapsed: f64, duration: f64, ease: &dyn Fn(f64) -> f64) -> f64 {
    if duration <= 0.0 || elapsed >= duration {
        to
    } else {
        from + (to - from) * ease(elapsed / duration)
    }
}

/// How far each kept item moved (FLIP): `(dx, dy)` per key; moves under `min` px are ignored.
pub fn flip_deltas(
    before: &BTreeMap<String, (f64, f64)>,
    after: &BTreeMap<String, (f64, f64)>,
    min: f64,
) -> BTreeMap<String, (f64, f64)> {
    let mut out = BTreeMap::new();
    for (k, now) in after {
        if let Some(was) = before.get(k) {
            let (dx, dy) = (was.0 - now.0, was.1 - now.1);
            if dx.abs() >= min || dy.abs() >= min {
                out.insert(k.clone(), (dx, dy));
            }
        }
    }
    out
}

pub fn added_keys<'a>(
    before: &BTreeMap<String, (f64, f64)>,
    after: &'a BTreeMap<String, (f64, f64)>,
) -> Vec<&'a String> {
    after.keys().filter(|k| !before.contains_key(*k)).collect()
}

// ---- spring.js ------------------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spring {
    pub k: f64,
    pub c: f64,
    pub m: f64,
}
/// The one spring that gives the UI its personality: stiffness 576, damping 35, mass 1.
pub const SPRING: Spring = Spring {
    k: 576.0,
    c: 35.0,
    m: 1.0,
};
/// A pointer-follower should not wobble: same stiffness, damping raised to critical.
pub const CRITICAL: Spring = Spring {
    k: 576.0,
    c: 48.0,
    m: 1.0,
};

/// Position of a spring released at 0 with target 1, `t` seconds later.
pub fn spring_at(t: f64, s: Spring) -> f64 {
    let w0 = (s.k / s.m).sqrt();
    let z = s.c / (2.0 * (s.k * s.m).sqrt());
    if t <= 0.0 {
        return 0.0;
    }
    if z >= 1.0 {
        return 1.0 - (-w0 * t).exp() * (1.0 + w0 * t);
    }
    let wd = w0 * (1.0 - z * z).sqrt();
    1.0 - (-z * w0 * t).exp() * ((wd * t).cos() + (z * w0 / wd) * (wd * t).sin())
}

/// Seconds until the spring stays within `eps` of its target.
pub fn settle_time(s: Spring, eps: f64) -> f64 {
    // The JS accumulates `t += 0.001`; the same float steps give the same printed curve.
    let mut last = 0.0;
    let mut t = 0.0;
    while t < 4.0 {
        if (1.0 - spring_at(t, s)).abs() > eps {
            last = t;
        }
        t += 0.001;
    }
    (last * 1000.0).ceil() / 1000.0
}

pub fn overshoot(s: Spring) -> f64 {
    let end = settle_time(s, 0.001);
    let mut peak: f64 = 0.0;
    let mut t = 0.0;
    while t <= end {
        peak = peak.max(spring_at(t, s));
        t += 0.0005;
    }
    (peak - 1.0).max(0.0)
}

/// The spring sampled as a CSS `linear()` easing (motion.css holds the printed curve).
pub fn spring_curve(s: Spring, points: usize) -> String {
    let end = settle_time(s, 0.001);
    let v: Vec<String> = (0..=points)
        .map(|i| {
            let v = if i == points {
                1.0
            } else {
                spring_at(end * i as f64 / points as f64, s)
            };
            let r = (v * 10000.0).round() / 10000.0;
            format!("{r}")
        })
        .collect();
    format!("linear({})", v.join(", "))
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SpringState {
    pub x: f64,
    pub v: f64,
}

/// One step of a moving spring toward `target` (semi-implicit Euler); a long frame is cut into small steps.
pub fn step_spring(st: &mut SpringState, target: f64, dt: f64, s: Spring) {
    let mut left = dt.min(0.25);
    while left > 0.0 {
        let h = left.min(1.0 / 120.0);
        let a = (-s.k * (st.x - target) - s.c * st.v) / s.m;
        st.v += a * h;
        st.x += st.v * h;
        left -= h;
    }
}

pub fn at_rest(st: &SpringState, target: f64, eps: f64) -> bool {
    (st.x - target).abs() < eps && st.v.abs() < eps * 10.0
}

// ---- tokens.js and the reduced-motion rules of motion.css ----------------------------------------------------------

/// The switch behind the added motion (`Motion.rich`): the VortexMC layout, set to Animated, and not reduced motion.
pub fn rich_motion(theme: &Theme) -> bool {
    crate::layouts::layout_of(theme.ui()) == "vortex"
        && theme.ui()["motion_mode"] != "motionless"
        && motion_scale(theme, false) > 0.0
}

/// `--motion-scale`: reduced motion (the setting or the OS) is 0 and always wins, Lite is 0.5, else 1.
pub fn motion_scale(theme: &Theme, os_prefers_reduced: bool) -> f64 {
    if os_prefers_reduced || theme.attr("motion") == Some("reduced") {
        0.0
    } else if theme.attr("lite") == Some("on") {
        0.5
    } else {
        1.0
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct MotionTokens {
    /// `--dur-1..4` and `--stagger`, in milliseconds, already multiplied by the scale.
    pub d1: f64,
    pub d2: f64,
    pub d3: f64,
    pub d4: f64,
    pub stagger: f64,
    pub standard: String,
    pub out: String,
    pub inn: String,
    pub spring: String,
    pub off: bool,
}

/// tokens(): the durations and easings the active theme resolves to, scaled.
pub fn tokens(theme: &Theme, os_prefers_reduced: bool) -> MotionTokens {
    let scale = motion_scale(theme, os_prefers_reduced);
    let ms = |n: &str, d: f64| {
        theme
            .text(n)
            .map(|t| to_ms(&t))
            .filter(|v| *v > 0.0)
            .unwrap_or(d)
            * scale
    };
    // The tokens are `calc(90ms * var(--motion-scale))`: the theme already folds the scale in only if the attribute
    // drives `--motion-scale`, so durations are read at scale 1 from the base declaration.
    let base = |n: &str, d: f64| -> f64 {
        theme
            .text(n)
            .and_then(|t| {
                t.split("calc(")
                    .nth(1)
                    .and_then(|r| r.split('*').next())
                    .map(to_ms)
            })
            .filter(|v| *v > 0.0)
            .unwrap_or(d)
            * scale
    };
    let _ = ms;
    let text = |n: &str, d: &str| theme.text(n).unwrap_or_else(|| d.into());
    MotionTokens {
        d1: base("--dur-1", 90.0),
        d2: base("--dur-2", 150.0),
        d3: base("--dur-3", 220.0),
        d4: base("--dur-4", 360.0),
        stagger: base("--stagger", 30.0),
        standard: text("--ease-standard", "cubic-bezier(0.2, 0, 0, 1)"),
        out: text("--ease-out", "cubic-bezier(0.05, 0.7, 0.1, 1)"),
        inn: text("--ease-in", "cubic-bezier(0.3, 0, 0.8, 0.15)"),
        spring: text("--ease-spring", "cubic-bezier(0.3, 1.3, 0.55, 1)"),
        off: scale == 0.0,
    }
}

// ---- keyframes parsed from the real stylesheets -------------------------------------------------------------------

/// One animated state: opacity and a transform decomposed into the parts the sheets use.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub opacity: Option<f64>,
    pub tx: f64,
    pub ty: f64,
    pub sx: f64,
    pub sy: f64,
    pub rot: f64,
    pub skew: f64,
    /// `translateX(100%)`-style values are in units of the element's own size.
    pub tx_pct: f64,
    pub ty_pct: f64,
}
impl Default for Pose {
    fn default() -> Self {
        Pose {
            opacity: None,
            tx: 0.0,
            ty: 0.0,
            sx: 1.0,
            sy: 1.0,
            rot: 0.0,
            skew: 0.0,
            tx_pct: 0.0,
            ty_pct: 0.0,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Keyframes {
    pub name: String,
    /// (offset 0..1, pose), sorted.
    pub stops: Vec<(f64, Pose)>,
}

fn px(text: &str) -> (f64, f64) {
    let t = text.trim();
    if let Some(p) = t.strip_suffix('%') {
        (0.0, p.trim().parse().unwrap_or(0.0) / 100.0)
    } else {
        (t.trim_end_matches("px").trim().parse().unwrap_or(0.0), 0.0)
    }
}

/// Resolve `calc(<px> * <n>)`, `calc(-50% + <px>)` and plain lengths after `var()` substitution.
fn length(theme: &Theme, text: &str) -> (f64, f64) {
    let t = theme.expand(text).unwrap_or_else(|| text.to_string());
    let t = t.trim();
    let Some(inner) = t.strip_prefix("calc(").and_then(|s| s.strip_suffix(')')) else {
        return px(t);
    };
    if let Some((a, b)) = inner.split_once('*') {
        let k: f64 = b.trim().parse().unwrap_or(1.0);
        let (v, p) = px(a);
        return (v * k, p * k);
    }
    if let Some((a, b)) = inner.split_once('/') {
        let k: f64 = b.trim().parse().unwrap_or(1.0);
        let (v, p) = px(a);
        return (v / k, p / k);
    }
    if let Some(i) = inner[1..].find(" + ").map(|i| i + 1) {
        let ((v1, p1), (v2, p2)) = (px(&inner[..i]), px(&inner[i + 3..]));
        return (v1 + v2, p1 + p2);
    }
    px(inner)
}

fn args(s: &str) -> Vec<&str> {
    let mut out = vec![];
    let (mut depth, mut start) = (0, 0);
    for (i, c) in s.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            ',' if depth == 0 => {
                out.push(s[start..i].trim());
                start = i + 1;
            }
            _ => {}
        }
    }
    out.push(s[start..].trim());
    out
}

fn parse_transform(theme: &Theme, text: &str, pose: &mut Pose) {
    let mut rest = text.trim();
    while !rest.is_empty() {
        if rest.starts_with("none") {
            rest = rest[4..].trim_start();
            continue;
        }
        let Some(open) = rest.find('(') else { break };
        let name = rest[..open].trim();
        let mut depth = 0;
        let mut close = open;
        for (i, c) in rest[open..].char_indices() {
            match c {
                '(' => depth += 1,
                ')' => {
                    depth -= 1;
                    if depth == 0 {
                        close = open + i;
                        break;
                    }
                }
                _ => {}
            }
        }
        let a = args(&rest[open + 1..close]);
        let num = |s: &str| {
            theme
                .expand(s)
                .unwrap_or_else(|| s.into())
                .trim()
                .trim_end_matches("deg")
                .parse::<f64>()
                .unwrap_or(0.0)
        };
        match name {
            "translate" => {
                let (x, xp) = length(theme, a[0]);
                let (y, yp) = a.get(1).map_or((0.0, 0.0), |s| length(theme, s));
                (pose.tx, pose.tx_pct, pose.ty, pose.ty_pct) = (x, xp, y, yp);
            }
            "translateX" => (pose.tx, pose.tx_pct) = length(theme, a[0]),
            "translateY" => (pose.ty, pose.ty_pct) = length(theme, a[0]),
            "scale" => {
                pose.sx = num(a[0]);
                pose.sy = a.get(1).map_or(pose.sx, |s| num(s));
            }
            "scaleX" => pose.sx = num(a[0]),
            "rotate" => pose.rot = num(a[0]),
            "skewX" => pose.skew = num(a[0]),
            _ => {}
        }
        rest = rest[close + 1..].trim_start();
    }
}

fn decls(body: &str) -> Vec<(&str, &str)> {
    body.split(';')
        .filter_map(|d| d.split_once(':'))
        .map(|(k, v)| (k.trim(), v.trim()))
        .collect()
}

/// Every `@keyframes` rule of the stylesheet text, with `var()` resolved against `theme`.
pub fn parse_keyframes(css: &str, theme: &Theme) -> Vec<Keyframes> {
    let mut out = vec![];
    let mut rest = css;
    while let Some(i) = rest.find("@keyframes") {
        rest = &rest[i + 10..];
        let Some(brace) = rest.find('{') else { break };
        let name = rest[..brace].trim().to_string();
        let mut depth = 0;
        let mut end = brace;
        for (j, c) in rest[brace..].char_indices() {
            match c {
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        end = brace + j;
                        break;
                    }
                }
                _ => {}
            }
        }
        let body = &rest[brace + 1..end];
        rest = &rest[end + 1..];
        let mut stops = vec![];
        let mut b = body;
        while let Some(o) = b.find('{') {
            let sel = b[..o].trim();
            let Some(c) = b[o..].find('}') else { break };
            let inner = &b[o + 1..o + c];
            b = &b[o + c + 1..];
            let mut pose = Pose::default();
            for (k, v) in decls(inner) {
                match k {
                    "opacity" => {
                        pose.opacity = theme
                            .expand(v)
                            .unwrap_or_else(|| v.into())
                            .trim()
                            .parse()
                            .ok()
                    }
                    "transform" => parse_transform(theme, v, &mut pose),
                    _ => {}
                }
            }
            for s in sel.split(',') {
                let off = match s.trim() {
                    "from" => 0.0,
                    "to" => 1.0,
                    p => p.trim_end_matches('%').parse::<f64>().unwrap_or(0.0) / 100.0,
                };
                stops.push((off, pose));
            }
        }
        stops.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
        out.push(Keyframes { name, stops });
    }
    out
}

impl Keyframes {
    /// The pose at `p` (0..1): linear between stops, opacity and each transform part on its own. A missing `from`
    /// or `to` is the element's resting pose (opaque, no transform).
    pub fn at(&self, p: f64) -> Pose {
        let rest = Pose {
            opacity: Some(1.0),
            ..Pose::default()
        };
        let mut stops = self.stops.clone();
        if stops.first().is_none_or(|s| s.0 > 0.0) {
            stops.insert(0, (0.0, rest));
        }
        if stops.last().is_none_or(|s| s.0 < 1.0) {
            stops.push((1.0, rest));
        }
        let p = p.clamp(0.0, 1.0);
        let i = stops
            .iter()
            .position(|s| s.0 >= p)
            .unwrap_or(stops.len() - 1);
        if i == 0 {
            return stops[0].1;
        }
        let (a, b) = (stops[i - 1], stops[i]);
        let f = if b.0 == a.0 {
            1.0
        } else {
            (p - a.0) / (b.0 - a.0)
        };
        let l = |x: f64, y: f64| x + (y - x) * f;
        let op = match (a.1.opacity, b.1.opacity) {
            (Some(x), Some(y)) => Some(l(x, y)),
            (x, y) => x.or(y),
        };
        Pose {
            opacity: op,
            tx: l(a.1.tx, b.1.tx),
            ty: l(a.1.ty, b.1.ty),
            sx: l(a.1.sx, b.1.sx),
            sy: l(a.1.sy, b.1.sy),
            rot: l(a.1.rot, b.1.rot),
            skew: l(a.1.skew, b.1.skew),
            tx_pct: l(a.1.tx_pct, b.1.tx_pct),
            ty_pct: l(a.1.ty_pct, b.1.ty_pct),
        }
    }
}

/// Every keyframe set of the UI, from the same sheets the webview loads.
pub fn all_keyframes(theme: &Theme) -> Vec<Keyframes> {
    let mut v = vec![];
    for (name, css) in crate::theme::SHEETS {
        if css.contains("@keyframes") || *name == "motion.css" {
            v.extend(parse_keyframes(css, theme));
        }
    }
    for css in KEYFRAME_ONLY {
        v.extend(parse_keyframes(css, theme));
    }
    v
}

/// Sheets that hold keyframes but declare no custom property (so `theme::SHEETS` does not list them).
const KEYFRAME_ONLY: &[&str] = &[
    include_str!("../../vx-ui/assets/web/css/splash.css"),
    include_str!("../../vx-ui/assets/web/css/accounts.css"),
    include_str!("../../vx-ui/assets/web/css/notify.css"),
    include_str!("../../vx-ui/assets/web/css/instances.css"),
    include_str!("../../vx-ui/assets/web/css/settings.css"),
];

// ---- alive/flags.js ------------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AliveFlags {
    pub lite: bool,
    pub reduced: bool,
    /// Sheen, magnetic pull, tilt, glass light.
    pub fx: bool,
}

/// What the alive layer may do right now: Lite and reduced motion win, then the player's `pointer_effects` switch.
pub fn alive_flags(
    ui: &serde_json::Value,
    os_reduced_motion: bool,
    fine_pointer: bool,
) -> AliveFlags {
    let lite = ui["lite"].as_bool().unwrap_or(false);
    let reduced = ui["reduced_motion"].as_bool().unwrap_or(false) || os_reduced_motion;
    AliveFlags {
        lite,
        reduced,
        fx: !lite && !reduced && fine_pointer && ui["pointer_effects"] != serde_json::json!(false),
    }
}

/// The settings that change the flags (`ALIVE_KEYS`).
pub const ALIVE_KEYS: [&str; 4] = [
    "lite",
    "reduced_motion",
    "pointer_effects",
    "follow_system_motion",
];

// ---- loading.js ----------------------------------------------------------------------------------------------------

pub const LOADING_DELAY_MS: u64 = 120;
pub const LOADING_MIN_MS: u64 = 300;

/// Loading without flashing: nothing shows for a fast load, and a skeleton that did appear stays long enough to read as
/// a state. Perceptual thresholds, not animation timings: they do not scale with the motion scale. Time is passed in.
#[derive(Clone, Debug)]
pub struct LoadingGate {
    delay: u64,
    min: u64,
    started: Option<u64>,
    shown_at: Option<u64>,
    done: bool,
}

impl Default for LoadingGate {
    fn default() -> Self {
        LoadingGate::new(LOADING_DELAY_MS, LOADING_MIN_MS)
    }
}

impl LoadingGate {
    pub fn new(delay: u64, min: u64) -> Self {
        LoadingGate {
            delay,
            min,
            started: None,
            shown_at: None,
            done: false,
        }
    }
    pub fn start(&mut self, now: u64) {
        *self = LoadingGate {
            started: Some(now),
            ..LoadingGate::new(self.delay, self.min)
        };
    }
    /// The skeleton should be on screen at `now` (call on a timer at `start + delay`). Marks it shown.
    pub fn due(&mut self, now: u64) -> bool {
        match (self.started, self.shown_at, self.done) {
            (Some(s), None, false) if now >= s + self.delay => {
                self.shown_at = Some(now);
                true
            }
            _ => false,
        }
    }
    pub fn shown(&self) -> bool {
        self.shown_at.is_some()
    }
    /// The load finished: how long to keep the skeleton up still (0 when it never showed).
    pub fn finish(&mut self, now: u64) -> u64 {
        self.done = true;
        self.shown_at
            .map_or(0, |at| self.min.saturating_sub(now.saturating_sub(at)))
    }
    pub fn cancel(&mut self) {
        self.done = true;
    }
}

// ---- sound.js: when sound may play ---------------------------------------------------------------------------------

/// soundPrefs: whether the saved settings allow sound, and how loud (0..1). Lite mutes.
pub fn sound_prefs(ui: &serde_json::Value) -> (bool, f64) {
    let on = ui["sound"].as_bool().unwrap_or(false) && !ui["lite"].as_bool().unwrap_or(false);
    let vol = ui["sound_volume"].as_f64().unwrap_or(40.0) / 100.0;
    (on, if on { vol.clamp(0.0, 1.0) } else { 0.0 })
}

pub fn sound_gain(volume: f64) -> f64 {
    0.22 * volume.clamp(0.0, 1.0).powi(2)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn bezier_endpoints_and_monotonic() {
        let e = ease_from("cubic-bezier(0.2, 0, 0, 1)").unwrap();
        assert_eq!((e(0.0), e(1.0)), (0.0, 1.0));
        let mut last = 0.0;
        for i in 0..=100 {
            let v = e(i as f64 / 100.0);
            assert!(v >= last - 1e-9);
            last = v;
        }
        assert!(e(0.5) > 0.5, "standard easing is front loaded");
        assert!(parse_bezier("ease").is_none());
    }

    #[test]
    fn linear_parses_like_css() {
        let p = parse_linear("linear(0, 0.5 40%, 1)").unwrap();
        assert_eq!(p, vec![(0.0, 0.0), (0.4, 0.5), (1.0, 1.0)]);
        let p = parse_linear("linear(0, 0.25, 0.5, 1)").unwrap();
        assert!((p[1].0 - 1.0 / 3.0).abs() < 1e-9);
        let e = linear_ease(parse_linear("linear(0, 1)").unwrap());
        assert_eq!(e(0.25), 0.25);
        assert!(parse_linear("linear(x)").is_none());
    }

    #[test]
    fn time_tween_and_flip() {
        assert_eq!(to_ms("0.15s"), 150.0);
        assert_eq!(to_ms("90ms"), 90.0);
        assert_eq!(to_ms("fast"), 0.0);
        let id = |p: f64| p;
        assert_eq!(tween_at(0.0, 10.0, 5.0, 10.0, &id), 5.0);
        assert_eq!(tween_at(0.0, 10.0, 11.0, 10.0, &id), 10.0);
        assert_eq!(tween_at(3.0, 9.0, 1.0, 0.0, &id), 9.0);
        let b: BTreeMap<_, _> = [("a".to_string(), (10.0, 10.0)), ("b".into(), (0.0, 0.0))].into();
        let a: BTreeMap<_, _> = [
            ("a".to_string(), (10.0, 30.0)),
            ("b".into(), (0.2, 0.0)),
            ("c".into(), (0.0, 0.0)),
        ]
        .into();
        let d = flip_deltas(&b, &a, 0.5);
        assert_eq!(d.len(), 1);
        assert_eq!(d["a"], (0.0, -20.0));
        assert_eq!(added_keys(&b, &a), vec![&"c".to_string()]);
    }

    #[test]
    fn the_spring_is_the_one_in_motion_css() {
        // motion.css prints the curve; the 33 printed samples equal springCurve(SPRING).
        let css = include_str!("../../vx-ui/assets/web/css/tokens.css");
        let printed = css
            .lines()
            .find(|l| l.contains("--ease-spring: linear("))
            .unwrap();
        let printed = &printed[printed.find("linear(").unwrap()..printed.rfind(')').unwrap() + 1];
        assert_eq!(spring_curve(SPRING, 32), printed);
        assert!(overshoot(SPRING) > 0.03 && overshoot(SPRING) < 0.04);
        assert!(overshoot(CRITICAL) < 1e-6);
        assert!(settle_time(SPRING, 0.001) > 0.3);
    }

    #[test]
    fn stepping_the_spring_converges_without_exploding() {
        let mut s = SpringState::default();
        for _ in 0..240 {
            step_spring(&mut s, 1.0, 1.0 / 60.0, SPRING);
        }
        assert!(at_rest(&s, 1.0, 0.01), "{s:?}");
        let mut s = SpringState::default();
        step_spring(&mut s, 1.0, 5.0, SPRING); // a tab that slept
        assert!(s.x.is_finite() && s.x.abs() < 3.0);
    }

    #[test]
    fn reduced_motion_zeroes_every_duration_and_lite_halves_them() {
        let mut t = Theme::new();
        let full = tokens(&t, false);
        assert_eq!(
            (full.d1, full.d2, full.d3, full.d4, full.stagger),
            (90.0, 150.0, 220.0, 360.0, 30.0)
        );
        assert!(!full.off);
        t.apply(&json!({"theme": "dark", "lite": true}));
        assert_eq!(tokens(&t, false).d3, 110.0);
        t.apply(&json!({"theme": "dark", "reduced_motion": true}));
        let r = tokens(&t, false);
        assert!(r.off && r.d4 == 0.0 && r.stagger == 0.0);
        t.apply(&json!({"theme": "dark", "reduced_motion": false, "lite": false}));
        assert!(
            tokens(&t, true).off,
            "the OS preference wins over the setting"
        );
        assert_eq!(tokens(&t, false).standard, "cubic-bezier(0.2, 0, 0, 1)");
        // reduced wins over Lite
        t.apply(&json!({"theme": "dark", "lite": true, "reduced_motion": true}));
        assert_eq!(motion_scale(&t, false), 0.0);
    }

    #[test]
    fn keyframes_come_from_the_css() {
        let t = Theme::new();
        let all = all_keyframes(&t);
        let names: Vec<_> = all.iter().map(|k| k.name.as_str()).collect();
        for n in [
            "rise-in",
            "pop-in",
            "toast-in",
            "dlg-out",
            "drawer-in",
            "spin",
            "nudge",
            "page-dim",
            "tip-in",
            "splash-spin",
        ] {
            assert!(names.contains(&n), "missing {n}");
        }
        let get = |n: &str| all.iter().find(|k| k.name == n).unwrap();
        let rise = get("rise-in");
        let a = rise.at(0.0);
        assert_eq!((a.opacity, a.ty), (Some(0.0), 6.0), "--enter-dist is 6px");
        let z = rise.at(1.0);
        assert_eq!((z.opacity, z.ty), (Some(1.0), 0.0));
        assert_eq!(get("drawer-in").at(0.0).tx_pct, 1.0);
        assert_eq!(get("spin").at(1.0).rot, 360.0);
        let n = get("nudge").at(0.4);
        assert_eq!(n.tx, 4.0, "calc(var(--space-1) * ...) resolves");
        assert_eq!(get("page-dim").at(1.0).opacity, Some(0.5));
        assert_eq!(get("toast-in").at(0.0).tx, 16.0);
        assert!((get("pop-out").at(1.0).sx - 0.98).abs() < 1e-9);
        // tip-in starts at translate(calc(-50% + 0px), var(--space-1))
        let tip = get("tip-in").at(0.0);
        assert_eq!((tip.tx_pct, tip.ty), (-0.5, 4.0));
    }

    #[test]
    fn every_keyframe_of_the_ledger_is_parsed() {
        let rows: Vec<serde_json::Value> =
            serde_json::from_str(include_str!("../../../docs/native-ui/ledger/motion.json"))
                .unwrap();
        let have: Vec<String> = all_keyframes(&Theme::new())
            .into_iter()
            .map(|k| k.name)
            .collect();
        let want: Vec<&str> = rows
            .iter()
            .filter_map(|r| r["id"].as_str()?.strip_prefix("motion/keyframes/"))
            .collect();
        assert_eq!(want.len(), 52);
        for n in want {
            assert!(have.iter().any(|h| h == n), "keyframes {n} not parsed");
        }
        // none of them is empty
        assert!(all_keyframes(&Theme::new())
            .iter()
            .all(|k| !k.stops.is_empty()));
    }

    #[test]
    fn alive_flags_let_lite_and_reduced_win() {
        let on = alive_flags(&json!({}), false, true);
        assert!(on.fx && !on.lite && !on.reduced);
        assert!(!alive_flags(&json!({"lite": true}), false, true).fx);
        assert!(!alive_flags(&json!({"reduced_motion": true}), false, true).fx);
        assert!(
            !alive_flags(&json!({}), true, true).fx,
            "the OS wish counts"
        );
        assert!(
            !alive_flags(&json!({}), false, false).fx,
            "no fine pointer, no pointer effects"
        );
        assert!(!alive_flags(&json!({"pointer_effects": false}), false, true).fx);
        assert_eq!(ALIVE_KEYS.len(), 4);
    }

    #[test]
    fn a_fast_load_shows_nothing_and_a_slow_one_shows_for_long_enough() {
        let mut g = LoadingGate::default();
        g.start(1000);
        assert!(!g.due(1100), "before the delay");
        assert_eq!(g.finish(1110), 0, "fast load: no skeleton");
        assert!(!g.due(1200));
        let mut g = LoadingGate::default();
        g.start(0);
        assert!(g.due(120) && g.shown());
        assert!(!g.due(130), "shown once");
        assert_eq!(g.finish(200), 220, "stays until 300 ms after it appeared");
        let mut g = LoadingGate::default();
        g.start(0);
        g.due(120);
        assert_eq!(g.finish(900), 0);
        let mut g = LoadingGate::default();
        g.start(0);
        g.cancel();
        assert!(!g.due(500));
    }

    #[test]
    fn sound_follows_the_settings() {
        assert_eq!(
            sound_prefs(&json!({"sound": true, "sound_volume": 50})),
            (true, 0.5)
        );
        assert_eq!(
            sound_prefs(&json!({"sound": true, "lite": true})),
            (false, 0.0)
        );
        assert_eq!(sound_prefs(&json!({})), (false, 0.0));
        assert_eq!(sound_gain(0.0), 0.0);
        assert!((sound_gain(1.0) - 0.22).abs() < 1e-12);
    }
}
