//! color_core.js: everything that decides a colour before first paint, plus the contrast maths. Hex strings in and out
//! (`#rrggbb`), the same OKLCH steps, the same loops, so a look paints the same colours as the webview build
//! (`tests/fixtures/color_vectors.json` is made by running the JS).

use serde_json::{json, Map, Value};

pub const FLOOR: [&str; 8] = [
    "bg",
    "surface-1",
    "surface-2",
    "surface-3",
    "border",
    "text-1",
    "text-2",
    "text-3",
];
pub const STATUS: [&str; 4] = [
    "status-danger",
    "status-success",
    "status-warning",
    "status-info",
];
const INK: &str = "#081116";

/// The VortexMC layout's own neutrals (the redesign's mockup A), in `FLOOR` order.
const CINEMA_DARK: [&str; 8] = [
    "#0c0f15", "#171b24", "#222836", "#2d3446", "#272c37", "#f3f5f9", "#a6afc2", "#8a93a8",
];
const CINEMA_LIGHT: [&str; 8] = [
    "#f1f3f8", "#ffffff", "#e6e9f1", "#dadfea", "#d3d8e4", "#121826", "#46506a", "#57627a",
];

/// The native look of the VortexMC layout's dark and light themes. Every other look keeps the webview's colours.
fn cinema(ui: &Value) -> Option<[&'static str; 8]> {
    match (theme_of(ui), ui["layout"] == "vortex") {
        ("dark", true) => Some(CINEMA_DARK),
        ("light", true) => Some(CINEMA_LIGHT),
        _ => None,
    }
}

pub const THEMES: [&str; 6] = [
    "dark",
    "light",
    "amoled",
    "glass-dark",
    "glass-light",
    "high-contrast",
];

/// The neutral and status colours of a theme (NEUTRALS in color_core.js), in `FLOOR` then `STATUS` order.
pub fn neutrals(theme: &str) -> Vec<(&'static str, &'static str)> {
    let (floor, status): ([&str; 8], [&str; 4]) = match theme {
        "light" => (
            [
                "#f1f5f8", "#fbfdfe", "#e9eff2", "#dee5ea", "#ced6dc", "#162026", "#444f56",
                "#5a656c",
            ],
            ["#aa292e", "#0c6944", "#6c5901", "#13618d"],
        ),
        "amoled" => (
            [
                "#000000", "#070d11", "#0e161b", "#172127", "#222d33", "#e8eef1", "#b1bcc4",
                "#93a1a9",
            ],
            ["#fd736f", "#52db9c", "#ead956", "#6bc3f4"],
        ),
        "glass-dark" => (
            [
                "#081116", "#0c151b", "#172229", "#202d34", "#2c3941", "#eef3f5", "#bdc7ce",
                "#a3b0b7",
            ],
            ["#fd736f", "#52db9c", "#ead956", "#6bc3f4"],
        ),
        "glass-light" => (
            [
                "#e6edf2", "#f7fafc", "#e9eff2", "#dee5ea", "#ced6dc", "#121b20", "#3c474e",
                "#4e5960",
            ],
            ["#aa292e", "#0c6944", "#6c5901", "#13618d"],
        ),
        "high-contrast" => (
            [
                "#000000", "#000000", "#0f0f0f", "#242424", "#ffffff", "#ffffff", "#ededed",
                "#ededed",
            ],
            ["#ffb3b3", "#7dffc4", "#ffe27a", "#b3dcff"],
        ),
        _ => (
            [
                "#081116", "#0f1920", "#172229", "#202d34", "#2c3941", "#e8eef1", "#b1bcc4",
                "#93a1a9",
            ],
            ["#fd736f", "#52db9c", "#ead956", "#6bc3f4"],
        ),
    };
    FLOOR
        .iter()
        .copied()
        .zip(floor)
        .chain(STATUS.iter().copied().zip(status))
        .collect()
}

fn color_key(k: &str) -> &str {
    match k {
        "surface" => "surface-1",
        "surface-hover" => "surface-3",
        "text" => "text-1",
        "text-dim" => "text-2",
        "danger" => "status-danger",
        "success" => "status-success",
        "warning" => "status-warning",
        o => o,
    }
}

pub fn hex_to_rgb(hex: &str) -> [f64; 3] {
    let n = u32::from_str_radix(hex.trim_start_matches('#'), 16).unwrap_or(0);
    [
        ((n >> 16) & 255) as f64,
        ((n >> 8) & 255) as f64,
        (n & 255) as f64,
    ]
}

pub fn rgb_to_hex(rgb: [f64; 3]) -> String {
    // JS Math.round: halves go up; channels are never negative here.
    let r = |v: f64| (v + 0.5).floor().clamp(0.0, 255.0) as u8;
    format!("#{:02x}{:02x}{:02x}", r(rgb[0]), r(rgb[1]), r(rgb[2]))
}

fn to_linear(v: f64) -> f64 {
    let v = v / 255.0;
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}
fn from_linear(v: f64) -> f64 {
    255.0
        * if v <= 0.0031308 {
            12.92 * v
        } else {
            1.055 * v.powf(1.0 / 2.4) - 0.055
        }
}

pub fn luminance(hex: &str) -> f64 {
    let c = hex_to_rgb(hex).map(to_linear);
    0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]
}

pub fn ratio(a: &str, b: &str) -> f64 {
    let (x, y) = (luminance(a), luminance(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

pub fn mix(a: &str, b: &str, share: f64) -> String {
    let (x, y) = (hex_to_rgb(a), hex_to_rgb(b));
    rgb_to_hex([0, 1, 2].map(|i| x[i] * share + y[i] * (1.0 - share)))
}

pub fn over(top: &str, under: &str, alpha: f64) -> String {
    mix(top, under, alpha)
}

pub fn on_color(hex: &str) -> &'static str {
    if ratio(hex, INK) >= ratio(hex, "#ffffff") {
        INK
    } else {
        "#ffffff"
    }
}

fn to_oklab(hex: &str) -> [f64; 3] {
    let c = hex_to_rgb(hex).map(to_linear);
    let l = (0.4122214708 * c[0] + 0.5363325363 * c[1] + 0.0514459929 * c[2]).cbrt();
    let m = (0.2119034982 * c[0] + 0.6806995451 * c[1] + 0.1073969566 * c[2]).cbrt();
    let s = (0.0883024619 * c[0] + 0.2817188376 * c[1] + 0.6299787005 * c[2]).cbrt();
    [
        0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s,
        1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s,
        0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s,
    ]
}

fn linear_from_oklab(l: f64, a: f64, b: f64) -> [f64; 3] {
    let lp = (l + 0.3963377774 * a + 0.2158037573 * b).powi(3);
    let mp = (l - 0.1055613458 * a - 0.0638541728 * b).powi(3);
    let sp = (l - 0.0894841775 * a - 1.291485548 * b).powi(3);
    [
        4.0767416621 * lp - 3.3077115913 * mp + 0.2309699292 * sp,
        -1.2684380046 * lp + 2.6097574011 * mp - 0.3413193965 * sp,
        -0.0041960863 * lp - 0.7034186147 * mp + 1.707614701 * sp,
    ]
}

/// Out-of-gamut colours keep lightness and hue and lose chroma, so contrast survives the clamp.
fn from_oklab(l: f64, a: f64, b: f64) -> String {
    let l = l.clamp(0.0, 1.0);
    let mut k = 1.0;
    for _ in 0..24 {
        let c = linear_from_oklab(l, a * k, b * k);
        let lo = c[0].min(c[1]).min(c[2]);
        let hi = c[0].max(c[1]).max(c[2]);
        if lo >= -0.0005 && hi <= 1.0005 {
            return rgb_to_hex(c.map(|v| from_linear(v.clamp(0.0, 1.0))));
        }
        k *= 0.92;
    }
    rgb_to_hex(linear_from_oklab(l, 0.0, 0.0).map(|v| from_linear(v.clamp(0.0, 1.0))))
}

/// (lightness, chroma, hue in degrees).
pub fn to_oklch(hex: &str) -> (f64, f64, f64) {
    let lab = to_oklab(hex);
    (
        lab[0],
        lab[1].hypot(lab[2]),
        (lab[2].atan2(lab[1]).to_degrees() + 360.0).rem_euclid(360.0),
    )
}

pub fn from_oklch(l: f64, c: f64, h: f64) -> String {
    let r = h.to_radians();
    from_oklab(l, c * r.cos(), c * r.sin())
}

pub fn is_light(theme: &str) -> bool {
    theme == "light" || theme == "glass-light"
}

fn num(ui: &Value, k: &str) -> Option<f64> {
    ui.get(k).and_then(|v| {
        v.as_f64()
            .or_else(|| v.as_str().and_then(|s| s.parse().ok()))
    })
}
pub fn theme_of(ui: &Value) -> &str {
    ui["theme"]
        .as_str()
        .filter(|s| !s.is_empty())
        .unwrap_or("dark")
}

/// High contrast is always solid; otherwise `surface_style`, else the glass themes are glass.
pub fn surface_of(ui: &Value) -> &'static str {
    let theme = theme_of(ui);
    if theme == "high-contrast" {
        return "solid";
    }
    match ui["surface_style"].as_str() {
        Some("solid") => "solid",
        Some("frosted") => "frosted",
        Some("glass") => "glass",
        _ if theme.starts_with("glass-") => "glass",
        _ => "solid",
    }
}

fn room(l: f64) -> f64 {
    (l / 0.2).min((1.0 - l) / 0.06).clamp(0.0, 1.0)
}
const TINT_C: f64 = 0.045;
const WARM_C: f64 = 0.012;
const WARM_H: f64 = 70.0;
const COOL_H: f64 = 236.0;

/// The tint moves a neutral's chroma toward the hue and leaves lightness alone.
pub fn tint(hex: &str, hue: f64, strength: f64, warmth: f64) -> String {
    let lab = to_oklab(hex);
    let s = strength / 100.0;
    let cap = TINT_C * room(lab[0]);
    let r = hue.to_radians();
    let mut a = lab[1] * (1.0 - s) + cap * r.cos() * s;
    let mut b = lab[2] * (1.0 - s) + cap * r.sin() * s;
    if warmth != 0.0 {
        let w = (if warmth > 0.0 { WARM_H } else { COOL_H }).to_radians();
        let amount = WARM_C * warmth.abs() / 100.0 * room(lab[0]);
        a += amount * w.cos();
        b += amount * w.sin();
    }
    from_oklab(lab[0], a, b)
}

/// A light theme cannot fill with a bright accent and put readable text on it, so the same hue goes darker.
pub fn accent_fill(hex: &str, theme: &str) -> String {
    if !is_light(theme) {
        return hex.to_string();
    }
    if hex == "#f7a830" {
        return "#aa5f04".into();
    }
    if ratio(hex, "#ffffff") >= 4.7 {
        return hex.to_string();
    }
    let (l0, c0, h) = to_oklch(hex);
    let mut l = l0;
    while l > 0.2 {
        let next = from_oklch(l, c0 * (0.55 + 0.45 * l / l0), h);
        if ratio(&next, "#ffffff") >= 4.7 {
            return next;
        }
        l -= 0.005;
    }
    "#000000".into()
}

pub const BLUR_MEDIUM: f64 = 18.0;
const TEXT_AA: f64 = 4.5;
const EXTREMES: [&str; 2] = ["#ffffff", "#000000"];

fn sheen_of(theme: &str) -> f64 {
    if is_light(theme) {
        0.38
    } else {
        0.07
    }
}
fn passes(pal: &Pal, back: &str, keys: &[&str]) -> bool {
    keys.iter().all(|k| ratio(pal.get(k), back) >= TEXT_AA)
}
fn up(x: f64) -> f64 {
    (x * 100.0).ceil() / 100.0
}

/// Ordered colour map of a look (insertion order = neutrals first, then overrides).
#[derive(Clone, Debug, PartialEq)]
pub struct Pal(pub Vec<(String, String)>);
impl Pal {
    pub fn get(&self, k: &str) -> &str {
        self.0
            .iter()
            .find(|(n, _)| n == k)
            .map(|(_, v)| v.as_str())
            .unwrap_or("#000000")
    }
    fn set(&mut self, k: &str, v: String) {
        match self.0.iter_mut().find(|(n, _)| n == k) {
            Some(e) => e.1 = v,
            None => self.0.push((k.to_string(), v)),
        }
    }
}

fn valid_hex(s: &str) -> bool {
    s.len() == 7 && s.starts_with('#') && s[1..].chars().all(|c| c.is_ascii_hexdigit())
}

/// Every neutral and status colour this ui paints, after colour overrides, border strength, tint and warmth.
pub fn palette(ui: &Value) -> Pal {
    let t = theme_of(ui);
    let theme = if THEMES.contains(&t) { t } else { "dark" };
    let mut out = Pal(neutrals(theme)
        .into_iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect());
    if let Some(own) = cinema(ui) {
        // under the user's own colours, border strength and tint, which still apply on top
        for (k, v) in FLOOR.iter().zip(own) {
            out.set(k, v.to_string());
        }
    }
    if let Some(colors) = ui["colors"].as_object() {
        for (k, v) in colors {
            if let Some(v) = v.as_str() {
                out.set(color_key(k), v.to_string());
            }
        }
    }
    if theme == "high-contrast" {
        return out;
    }
    let strength = num(ui, "border_strength").unwrap_or(50.0);
    if strength != 50.0 {
        let k = (strength - 50.0) / 50.0;
        let b = if k > 0.0 {
            mix(out.get("text-2"), out.get("border"), k * 0.6)
        } else {
            mix(out.get("surface-1"), out.get("border"), -k * 0.7)
        };
        out.set("border", b);
    }
    let s = num(ui, "tint_strength").unwrap_or(0.0);
    let w = num(ui, "warmth").unwrap_or(0.0);
    let hue = num(ui, "tint_hue").unwrap_or(0.0);
    if s != 0.0 || w != 0.0 {
        for name in FLOOR {
            let v = tint(out.get(name), hue, s, w);
            out.set(name, v);
        }
    }
    out
}

fn accent_of(ui: &Value) -> String {
    ui["accent"]
        .as_str()
        .filter(|a| valid_hex(a))
        .unwrap_or("#f7a830")
        .to_lowercase()
}

/// The three tones of the built-in gradient (backdrop.css) for this look.
pub fn backdrop_tones(ui: &Value) -> [String; 3] {
    let theme = theme_of(ui);
    let light = is_light(theme);
    let h = to_oklch(&accent_of(ui)).2;
    let s = num(ui, "tint_strength").unwrap_or(0.0);
    let deep = if s != 0.0 && theme != "high-contrast" {
        num(ui, "tint_hue").unwrap_or(0.0)
    } else {
        226.0
    };
    if light {
        [
            from_oklch(0.76, 0.15, h),
            from_oklch(0.78, 0.11, deep),
            from_oklch(0.82, 0.09, (deep + 40.0) % 360.0),
        ]
    } else {
        [
            from_oklch(0.5, 0.15, h),
            from_oklch(0.42, 0.11, deep),
            from_oklch(0.35, 0.09, (deep + 40.0) % 360.0),
        ]
    }
}

fn backdrop_colors(ui: &Value, pal: &Pal, picture: Option<&[String]>) -> Vec<String> {
    if let Some(p) = picture {
        return if p.is_empty() {
            EXTREMES.iter().map(|s| s.to_string()).collect()
        } else {
            p.to_vec()
        };
    }
    let theme = theme_of(ui);
    if theme == "amoled" || theme == "high-contrast" {
        return vec![pal.get("bg").to_string()];
    }
    let mut v = backdrop_tones(ui).to_vec();
    v.push(pal.get("bg").to_string());
    v
}

fn scrim_floor(pal: &Pal, backs: &[String]) -> f64 {
    let mut d = 0.0;
    while d <= 0.95 {
        if backs
            .iter()
            .all(|x| passes(pal, &over(pal.get("bg"), x, d), &["text-1", "text-2"]))
        {
            return up(d);
        }
        d += 0.01;
    }
    0.95
}

fn glass_floor(pal: &Pal, theme: &str, scrim: f64, colors: &[String]) -> f64 {
    let tint_hex = pal.get("surface-1");
    let sheen = sheen_of(theme);
    let backs: Vec<String> = colors
        .iter()
        .map(|x| over(pal.get("bg"), x, scrim))
        .collect();
    let keys = ["text-1", "text-2", "text-3"];
    let mut a = 0.0;
    while a <= 1.0 {
        let ok = backs.iter().all(|b| {
            let g = over(tint_hex, b, a);
            passes(pal, &g, &keys) && passes(pal, &over("#ffffff", &g, sheen), &keys)
        });
        if ok {
            return up(a);
        }
        a += 0.01;
    }
    1.0
}

#[derive(Clone, Debug, PartialEq)]
pub struct GlassLook {
    pub surface: &'static str,
    pub blur: f64,
    pub raw: f64,
    pub floor: f64,
    pub scrim: f64,
    pub a1: f64,
    pub a2: f64,
    pub a3: f64,
}

/// What the glass needs for this look. `picture`: None (no background picture), Some(&[]) (loading: assume the worst) or
/// its measured [brightest, darkest].
pub fn glass_look(ui: &Value, picture: Option<&[String]>) -> GlassLook {
    let theme = theme_of(ui);
    let surface = surface_of(ui);
    let pal = palette(ui);
    let colors = backdrop_colors(ui, &pal, picture);
    let scrim = scrim_floor(&pal, &colors);
    let floor = glass_floor(&pal, theme, scrim, &colors);
    let i = num(ui, "glass_intensity").unwrap_or(60.0).clamp(0.0, 100.0) / 100.0;
    let raw = match num(ui, "glass_opacity") {
        Some(o) if o >= 0.0 => o / 100.0,
        _ if surface == "frosted" => 0.95 - 0.13 * i,
        _ if is_light(theme) => 0.78 - 0.4 * i,
        _ => 0.86 - 0.36 * i,
    };
    let a1 = raw.max(floor);
    let level = |share: f64| up((a1 + (1.0 - a1) * share).min(1.0));
    let px = match num(ui, "glass_blur") {
        Some(b) if b >= 0.0 => b,
        _ => BLUR_MEDIUM,
    };
    GlassLook {
        surface,
        blur: if surface == "frosted" {
            (px * 0.6).round()
        } else {
            px
        },
        raw,
        floor,
        scrim,
        a1: up(a1),
        a2: level(0.4),
        a3: level(0.6),
    }
}

/// Everything `css_vars` may ever set, so a new look can clear what it no longer needs (`MANAGED`).
pub fn managed() -> Vec<String> {
    FLOOR
        .iter()
        .chain(STATUS.iter())
        .map(|k| format!("--{k}"))
        .chain(
            [
                "--accent",
                "--on-accent",
                "--shadow-rgb",
                "--backdrop-a",
                "--backdrop-b",
                "--backdrop-c",
                "--shadow-user",
                "--glass-blur",
                "--glass-a1",
                "--glass-a2",
                "--glass-a3",
                "--scrim-floor",
                "--glass-sat",
            ]
            .map(String::from),
        )
        .collect()
}

fn js_num(v: f64) -> String {
    if v.fract() == 0.0 {
        format!("{}", v as i64)
    } else {
        format!("{v}")
    }
}

/// The inline custom properties for this ui (`cssVars`). Keys left out fall back to the theme CSS.
pub fn css_vars(ui: &Value, picture: Option<&[String]>) -> Vec<(String, String)> {
    let theme = theme_of(ui);
    let base = neutrals(if THEMES.contains(&theme) {
        theme
    } else {
        "dark"
    });
    let pal = palette(ui);
    let mut vars: Vec<(String, String)> = vec![];
    for (k, v) in &pal.0 {
        if base.iter().find(|(n, _)| n == k).map(|(_, b)| *b) != Some(v.as_str()) {
            vars.push((format!("--{k}"), v.clone()));
        }
    }
    if ui["accent"].as_str().is_some_and(valid_hex) {
        let fill = accent_fill(&accent_of(ui), theme);
        vars.push(("--on-accent".into(), on_color(&fill).into()));
        vars.push(("--accent".into(), fill));
    }
    let s = num(ui, "tint_strength").unwrap_or(0.0);
    if s != 0.0 && theme != "high-contrast" {
        let hue = num(ui, "tint_hue").unwrap_or(0.0);
        let rgb = hex_to_rgb(&from_oklch(
            if is_light(theme) { 0.3 } else { 0.12 },
            0.05 * s / 100.0,
            hue,
        ));
        vars.push((
            "--shadow-rgb".into(),
            rgb.iter().map(|v| js_num(*v)).collect::<Vec<_>>().join(" "),
        ));
    }
    let tones = backdrop_tones(ui);
    for (n, t) in ["a", "b", "c"].iter().zip(tones) {
        vars.push((format!("--backdrop-{n}"), t));
    }
    if let Some(v) = num(ui, "shadow_strength") {
        vars.push(("--shadow-user".into(), js_num(v / 100.0)));
    }
    let g = glass_look(ui, picture);
    vars.push(("--glass-blur".into(), format!("{}px", js_num(g.blur))));
    vars.push(("--glass-a1".into(), js_num(g.a1)));
    vars.push(("--glass-a2".into(), js_num(g.a2)));
    vars.push(("--glass-a3".into(), js_num(g.a3)));
    vars.push(("--scrim-floor".into(), js_num(g.scrim)));
    if let Some(v) = num(ui, "glass_sat") {
        vars.push(("--glass-sat".into(), js_num(v / 100.0)));
    }
    vars
}

/// The palette as a JSON object (for callers that want data, not a list).
pub fn palette_json(ui: &Value) -> Value {
    let mut m = Map::new();
    for (k, v) in palette(ui).0 {
        m.insert(k, json!(v));
    }
    Value::Object(m)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> Value {
        serde_json::from_str(include_str!(
            "../../vx-ui/tests/fixtures/color_vectors.json"
        ))
        .unwrap()
    }

    #[test]
    fn cinema_colours_are_the_vortex_layouts_dark_and_light_looks_only() {
        for (theme, bg) in [("dark", "#0c0f15"), ("light", "#f1f3f8")] {
            let vortex = json!({"theme": theme, "layout": "vortex"});
            assert_eq!(palette(&vortex).get("bg"), bg);
            assert!(css_vars(&vortex, None).contains(&("--bg".into(), bg.into())));
            let other = json!({"theme": theme, "layout": "prismlayout"});
            assert_ne!(palette(&other).get("bg"), bg);
        }
        let amoled = json!({"theme": "amoled", "layout": "vortex"});
        assert_eq!(palette(&amoled).get("bg"), "#000000");
        let own = json!({"theme": "dark", "layout": "vortex", "colors": {"bg": "#101010"}});
        assert_eq!(palette(&own).get("bg"), "#101010");
    }

    #[test]
    fn palette_matches_the_js() {
        for c in fixture()["cases"].as_array().unwrap() {
            let got = palette_json(&c["ui"]);
            assert_eq!(got, c["palette"], "palette for {}", c["ui"]);
        }
    }

    #[test]
    fn glass_matches_the_js() {
        for c in fixture()["cases"].as_array().unwrap() {
            let pic = ["#a0a0a0".to_string(), "#202020".to_string()];
            for (g, key) in [
                (glass_look(&c["ui"], None), "glass"),
                (glass_look(&c["ui"], Some(&pic)), "glassPic"),
            ] {
                let w = &c[key];
                for (name, v) in [
                    ("blur", g.blur),
                    ("raw", g.raw),
                    ("floor", g.floor),
                    ("scrim", g.scrim),
                    ("a1", g.a1),
                    ("a2", g.a2),
                    ("a3", g.a3),
                ] {
                    let want = w[name].as_f64().unwrap();
                    assert!(
                        (want - v).abs() < 1e-9,
                        "{key}.{name}: {v} vs {want} for {}",
                        c["ui"]
                    );
                }
                assert_eq!(w["surface"], g.surface);
            }
        }
    }

    #[test]
    fn css_vars_match_the_js() {
        for c in fixture()["cases"].as_array().unwrap() {
            let got: Map<String, Value> = css_vars(&c["ui"], None)
                .into_iter()
                .map(|(k, v)| (k, json!(v)))
                .collect();
            let want = c["vars"].as_object().unwrap();
            assert_eq!(got.len(), want.len(), "{}: {:?}", c["ui"], got.keys());
            for (k, v) in want {
                assert_eq!(got.get(k), Some(v), "{k} for {}", c["ui"]);
            }
        }
    }

    #[test]
    fn contrast_oklch_and_fill_match_the_js() {
        let f = fixture();
        for r in f["ratio"].as_array().unwrap() {
            let got = ratio(r[0].as_str().unwrap(), r[1].as_str().unwrap());
            assert!((got - r[2].as_f64().unwrap()).abs() < 1e-9);
        }
        for o in f["oklch"].as_array().unwrap() {
            let (l, c, h) = to_oklch(o[0].as_str().unwrap());
            assert!((l - o[1]["l"].as_f64().unwrap()).abs() < 1e-9);
            assert!((c - o[1]["c"].as_f64().unwrap()).abs() < 1e-9);
            assert!((h - o[1]["h"].as_f64().unwrap()).abs() < 1e-9);
        }
        for r in f["fill"].as_array().unwrap() {
            let h = r[0].as_str().unwrap();
            assert_eq!(accent_fill(h, "light"), r[1].as_str().unwrap());
            assert_eq!(accent_fill(h, "dark"), r[2].as_str().unwrap());
        }
    }

    /// test_glass.py: the clearest glass each glass theme allows is still readable over a black or a white picture.
    #[test]
    fn glass_text_is_readable_over_any_backdrop_and_so_is_the_solid_fallback() {
        for theme in ["glass-dark", "glass-light"] {
            let ui = json!({"theme": theme, "glass_intensity": 100, "colors": {}});
            let pal = palette(&ui);
            let look = glass_look(&ui, Some(&[])); // an unmeasured picture: the worst case is assumed
            for picture in ["#000000", "#ffffff"] {
                let backdrop = over(pal.get("bg"), picture, look.scrim);
                let surface = over(pal.get("surface-1"), &backdrop, look.a1);
                for key in ["text-1", "text-2"] {
                    assert!(
                        ratio(pal.get(key), &surface) >= 4.5,
                        "{theme} {key} {backdrop}"
                    );
                }
                for key in ["status-danger", "status-success", "status-warning"] {
                    assert!(
                        ratio(pal.get(key), &surface) >= 3.0,
                        "{theme} {key} {backdrop}"
                    );
                }
            }
            for layer in ["surface-1", "surface-2", "surface-3"] {
                assert!(
                    ratio(pal.get("text-1"), pal.get(layer)) >= 7.0,
                    "{theme} {layer}"
                );
                assert!(
                    ratio(pal.get("text-2"), pal.get(layer)) >= 4.5,
                    "{theme} {layer}"
                );
            }
            for key in ["status-danger", "status-success", "status-warning"] {
                assert!(
                    ratio(pal.get(key), pal.get("surface-1")) >= 4.5,
                    "{theme} {key}"
                );
            }
        }
    }

    // test_design.py: every built-in theme, preset and accent swatch stays readable.
    fn check_palette(label: &str, pal: &Pal, on_danger: &str) {
        let layers = ["bg", "surface-1", "surface-2", "surface-3"].map(|k| pal.get(k).to_string());
        for layer in &layers {
            for key in ["text-1", "text-2", "text-3"] {
                assert!(
                    ratio(pal.get(key), layer) >= 4.5,
                    "{label} {key} on {layer}"
                );
            }
        }
        for key in STATUS {
            for layer in &layers[1..] {
                assert!(
                    ratio(pal.get(key), layer) >= 4.5,
                    "{label} {key} on {layer}"
                );
                let tint = mix(pal.get(key), layer, 0.10);
                assert!(
                    ratio(pal.get(key), &tint) >= 4.5,
                    "{label} {key} on its soft tint"
                );
            }
        }
        assert!(
            ratio(on_danger, pal.get("status-danger")) >= 4.5,
            "{label} on-danger"
        );
        for layer in &layers {
            let edge = mix(pal.get("text-2"), pal.get("surface-1"), 0.90);
            assert!(
                ratio(&edge, layer) >= 3.0,
                "{label} control edge on {layer}"
            );
        }
    }

    fn looks() -> Vec<(String, Value)> {
        let mut out: Vec<(String, Value)> = THEMES
            .iter()
            .map(|t| (t.to_string(), json!({"theme": t, "colors": {}})))
            .collect();
        out.extend(
            crate::presets::builtins()
                .into_iter()
                .map(|b| (b.id.to_string(), b.values)),
        );
        out
    }

    /// "--on-danger" as the theme's own stylesheet declares it (dark's value otherwise).
    fn declared(theme: &str, name: &str, otherwise: &str) -> String {
        let css = std::fs::read_to_string(format!(
            "{}/../vx-ui/assets/web/css/themes/{theme}.css",
            env!("CARGO_MANIFEST_DIR")
        ))
        .unwrap_or_default();
        css.lines()
            .find_map(|l| l.trim().strip_prefix(&format!("{name}:")))
            .map(|v| v.split(';').next().unwrap_or("").trim().to_string())
            .unwrap_or_else(|| otherwise.to_string())
    }

    #[test]
    fn every_theme_and_preset_passes_contrast() {
        for (label, ui) in looks() {
            let theme = ui["theme"].as_str().unwrap();
            check_palette(
                &label,
                &palette(&ui),
                &declared(theme, "--on-danger", "#081116"),
            );
        }
    }

    #[test]
    fn accent_text_and_ring_are_readable_for_every_swatch() {
        for (label, ui) in looks() {
            let theme = ui["theme"].as_str().unwrap();
            let share: f64 = declared(theme, "--accent-text-mix", "60%")
                .trim_end_matches('%')
                .parse()
                .unwrap();
            let pal = palette(&ui);
            let accents: Vec<&str> = match ui["accent"].as_str() {
                Some(a) => vec![a],
                None => crate::presets::ACCENTS.to_vec(),
            };
            // dark ink means a light theme, which paints a darkened accent
            let light = pal.get("text-1") < "#808080";
            for a in accents {
                let fill = if light {
                    accent_fill(a, "light")
                } else {
                    a.to_string()
                };
                let ink = mix(&fill, pal.get("text-1"), share / 100.0);
                for layer in ["surface-1", "surface-2"] {
                    assert!(ratio(&ink, pal.get(layer)) >= 4.5, "{label} {a} on {layer}");
                }
            }
        }
    }
}
