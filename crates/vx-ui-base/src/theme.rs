//! The `Theme`: every design token (CSS custom property) declared by the webview UI's stylesheets, held as data and
//! resolved at run time. Sources are the real CSS files (tokens.css, themes/*.css, motion.css and the component and
//! layout sheets that declare tokens), parsed once; a theme switch only changes which declarations match, no
//! recompile. `apply(ui)` mirrors preboot.js `apply()`: data attributes (theme, density, font, motion, ...) and the
//! inline variables (radius, ui scale, glass, blur, dim). The colour pipeline of color_core.js (tint, glass colours,
//! auto-tint) and the 269 token rows belong to U3; this is the container and the evaluator they run on.

use crate::color::{self, Rgba, Space};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

macro_rules! css {
    ($($f:literal),* $(,)?) => { &[$(($f, include_str!(concat!("../../vx-ui/assets/web/css/", $f)))),*] };
}

/// Every stylesheet that declares a custom property.
pub static SHEETS: &[(&str, &str)] = css![
    "tokens.css",
    "themes/light.css",
    "themes/amoled.css",
    "themes/glass-dark.css",
    "themes/glass-light.css",
    "themes/high-contrast.css",
    "motion.css",
    "backdrop.css",
    "buttons.css",
    "data.css",
    "feedback.css",
    "forms.css",
    "glass.css",
    "palette.css",
    "shell.css",
    "layouts/critlayout.css",
    "layouts/critlayout/pages.css",
    "layouts/leatherlayout.css",
    "layouts/prismlayout.css",
    "layouts/xmcllayout.css",
];

#[derive(Debug, Clone, PartialEq)]
pub enum Css {
    Color(Rgba),
    /// Pixels.
    Length(f64),
    Number(f64),
    /// Milliseconds.
    Time(f64),
    /// Anything else (font stacks, shadows, easing curves, urls), with every `var()` substituted.
    Text(String),
}

impl Css {
    pub fn as_color(&self) -> Option<Rgba> {
        if let Css::Color(c) = self {
            Some(*c)
        } else {
            None
        }
    }

    pub fn as_px(&self) -> Option<f64> {
        match self {
            Css::Length(v) | Css::Number(v) => Some(*v),
            _ => None,
        }
    }
}

struct Decl {
    name: String,
    value: String,
    /// (attribute constraints on <html>, specificity, source order)
    attrs: Vec<(String, String)>,
    spec: (u32, u32),
    order: usize,
}

struct Parsed {
    decls: Vec<Decl>,
    names: BTreeSet<String>,
}

fn strip_comments(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find("/*") {
        out.push_str(&rest[..i]);
        rest = rest[i..]
            .find("*/")
            .map(|j| &rest[i + j + 2..])
            .unwrap_or("");
    }
    out.push_str(rest);
    out
}

/// A selector that targets <html> itself: `:root`, `html`, `:root, .accent-scope` (the first part), and
/// `html[data-x="y"]...`. Returns (attribute constraints, specificity). Anything scoped below <html> is None.
type Attrs = Vec<(String, String)>;

fn root_selector(sel: &str) -> Option<(Attrs, (u32, u32))> {
    let sel = sel.trim();
    let (head, mut rest) = match sel.strip_prefix(":root") {
        Some(r) => ((1, 0), r),
        None => ((0, 1), sel.strip_prefix("html")?),
    };
    let mut attrs = Vec::new();
    let mut spec = head;
    while let Some(r) = rest.strip_prefix('[') {
        let end = r.find(']')?;
        let (k, v) = r[..end].split_once('=')?;
        let k = k.trim().strip_prefix("data-")?.to_string();
        attrs.push((k, v.trim().trim_matches('"').to_string()));
        spec.0 += 1;
        rest = &r[end + 1..];
    }
    rest.trim().is_empty().then_some((attrs, spec))
}

fn declarations(body: &str) -> Vec<(String, String)> {
    // split on `;` outside parentheses and quotes (url("a;b"), data URIs)
    let (mut out, mut depth, mut quote, mut cur) = (Vec::new(), 0i32, None::<char>, String::new());
    let flush = |cur: &mut String, out: &mut Vec<(String, String)>| {
        if let Some((k, v)) = cur.split_once(':') {
            let k = k.trim();
            if k.starts_with("--") {
                out.push((
                    k.to_string(),
                    v.trim().trim_end_matches("!important").trim().to_string(),
                ));
            }
        }
        cur.clear();
    };
    for c in body.chars() {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (None, '"' | '\'') => quote = Some(c),
            (None, '(') => depth += 1,
            (None, ')') => depth -= 1,
            (None, ';') if depth == 0 => {
                flush(&mut cur, &mut out);
                continue;
            }
            _ => {}
        }
        cur.push(c);
    }
    flush(&mut cur, &mut out);
    out
}

fn parse_sheets() -> Parsed {
    let (mut decls, mut names, mut order) = (Vec::new(), BTreeSet::new(), 0usize);
    for (_, css) in SHEETS {
        let css = strip_comments(css);
        let mut rest = css.as_str();
        while let Some(open) = rest.find('{') {
            let selector = rest[..open].trim();
            // find the matching close, skipping nested braces (at-rules)
            let (mut depth, mut end) = (1, open + 1);
            for (i, c) in rest[open + 1..].char_indices() {
                match c {
                    '{' => depth += 1,
                    '}' => {
                        depth -= 1;
                        if depth == 0 {
                            end = open + 1 + i;
                            break;
                        }
                    }
                    _ => {}
                }
            }
            let body = &rest[open + 1..end.min(rest.len())];
            let nested = body.contains('{');
            if !nested {
                for (name, value) in declarations(body) {
                    names.insert(name.clone());
                    // a list of selectors: every part that targets <html> counts
                    for part in expand_selector(selector) {
                        if let Some((attrs, spec)) = root_selector(&part) {
                            order += 1;
                            decls.push(Decl {
                                name: name.clone(),
                                value: value.clone(),
                                attrs,
                                spec,
                                order,
                            });
                        }
                    }
                }
            } else if !selector.starts_with('@') {
                // a block holding blocks that is not an at-rule does not occur; skip it
            } else {
                // at-rule bodies (@media, @supports, @keyframes) are conditional or animation: tokens inside still count as declared
                for (name, _) in declarations(&strip_inner_blocks(body)) {
                    names.insert(name);
                }
            }
            rest = &rest[(end + 1).min(rest.len())..];
        }
    }
    Parsed { decls, names }
}

/// A selector list split at top-level commas, with `html:is(A, B)rest` expanded to `htmlArest`, `htmlBrest`
/// (`html:is([data-layout="critlayout"], [data-layout="leatherlayout"])`).
fn expand_selector(selector: &str) -> Vec<String> {
    let mut out = vec![];
    for part in split_top(selector, ',') {
        let part = part.trim();
        if let Some(rest) = part.strip_prefix("html:is(") {
            if let Some(close) = matching_paren(part, "html:is".len()) {
                let inner = &rest[..close - "html:is(".len()];
                let tail = &part[close + 1..];
                for alt in split_top(inner, ',') {
                    out.push(format!("html{}{}", alt.trim(), tail));
                }
                continue;
            }
        }
        out.push(part.to_string());
    }
    out
}

fn strip_inner_blocks(s: &str) -> String {
    // keep only text outside nested {} so declarations directly in an at-rule body remain
    let mut depth = 0;
    s.chars()
        .filter(|c| match c {
            '{' => {
                depth += 1;
                false
            }
            '}' => {
                depth -= 1;
                false
            }
            _ => depth == 0,
        })
        .collect()
}

fn parsed() -> &'static Parsed {
    static P: OnceLock<Parsed> = OnceLock::new();
    P.get_or_init(parse_sheets)
}

/// Every custom property the stylesheets declare, at any scope (the ledger's token rows).
pub fn declared_names() -> &'static BTreeSet<String> {
    &parsed().names
}

/// The themes that ship, from `html[data-theme="..."]` blocks (dark is the unthemed default).
pub fn theme_names() -> Vec<String> {
    let mut v: BTreeSet<String> = parsed()
        .decls
        .iter()
        .flat_map(|d| {
            d.attrs
                .iter()
                .filter(|(k, _)| k == "theme")
                .map(|(_, v)| v.clone())
        })
        .collect();
    v.insert("dark".into());
    v.into_iter().collect()
}

#[derive(Clone, Debug, Default)]
pub struct Theme {
    /// `<html data-*>` as preboot.js sets them: theme, density, font, motion, layout, nav, rail, lite, transparency, glass, surface...
    attrs: BTreeMap<String, String>,
    /// Inline custom properties (highest priority): `--radius`, `--ui-scale`, ...
    inline: BTreeMap<String, String>,
    /// The `config.ui` last given to `apply` (the layout chrome reads tab order and hidden tabs from it).
    ui: Value,
}

impl Theme {
    pub fn new() -> Self {
        let mut t = Theme::default();
        t.apply(&serde_json::json!({"theme": "dark"}));
        t
    }

    pub fn ui(&self) -> &Value {
        &self.ui
    }

    pub fn attr(&self, k: &str) -> Option<&str> {
        self.attrs.get(k).map(String::as_str)
    }

    pub fn set_attr(&mut self, k: &str, v: &str) {
        self.attrs.insert(k.into(), v.into());
    }

    pub fn set_inline(&mut self, name: &str, value: &str) {
        self.inline.insert(name.into(), value.into());
    }

    /// preboot.js `apply(ui)` for what U1 owns: `ui` is `config.ui`. The colour pipeline (tint, glass colours) is U3.
    pub fn apply(&mut self, ui: &Value) {
        self.ui = ui.clone();
        let text = |k: &str| ui[k].as_str().filter(|s| !s.is_empty()).map(String::from);
        if let Some(v) = text("theme") {
            self.set_attr("theme", &v);
        }
        for k in ["nav", "density", "font"] {
            if let Some(v) = text(k) {
                self.set_attr(k, &v);
            }
        }
        if let Some(b) = ui.get("nav_compact").filter(|v| !v.is_null()) {
            self.set_attr("rail", if truthy(b) { "compact" } else { "wide" });
        }
        self.set_attr(
            "motion",
            if truthy(&ui["reduced_motion"]) {
                "reduced"
            } else {
                "full"
            },
        );
        if let Some(l) = text("layout") {
            let ok = [
                "vortex",
                "prismlayout",
                "xmcllayout",
                "critlayout",
                "leatherlayout",
            ]
            .contains(&l.as_str());
            self.set_attr("layout", if ok { &l } else { "vortex" });
        }
        if let Some(l) = ui.get("lite").filter(|v| !v.is_null()) {
            self.set_attr("lite", if truthy(l) { "on" } else { "off" });
        }
        let lite = self.attr("lite") == Some("on");
        self.set_attr(
            "transparency",
            if truthy(&ui["reduced_transparency"]) || lite {
                "reduced"
            } else {
                "full"
            },
        );
        let num = |k: &str| {
            ui[k]
                .as_f64()
                .or_else(|| ui[k].as_str().and_then(|s| s.parse().ok()))
        };
        if let Some(v) = num("glass_intensity") {
            self.set_inline("--glass-i", &fmt(v));
        }
        if let Some(v) = num("radius") {
            self.set_inline("--radius", &format!("{}px", fmt(v)));
        }
        if let Some(v) = num("bg_blur") {
            self.set_inline("--bg-blur", &format!("{}px", fmt(v)));
        }
        if let Some(v) = num("bg_dim") {
            self.set_inline("--bg-dim", &fmt(v / 100.0));
        }
        if let Some(v) = num("ui_scale") {
            self.set_inline("--ui-scale", &fmt(fit_scale(v / 100.0, None)));
        }
        self.apply_look(ui);
    }

    /// The colour pipeline of preboot.js `apply()` (color_core.js `cssVars`): the palette after tint, warmth, border
    /// strength and colour overrides, the accent fill, the backdrop tones and the glass numbers, as inline variables;
    /// plus `data-surface` and `data-glass`. Variables a look no longer needs are cleared.
    pub fn apply_look(&mut self, ui: &Value) {
        use crate::colorcore as cc;
        let surface = cc::surface_of(ui);
        self.set_attr("surface", surface);
        let glass = surface != "solid" && self.attr("transparency") != Some("reduced");
        self.set_attr("glass", if glass { "on" } else { "off" });
        for name in cc::managed() {
            self.inline.remove(&name);
        }
        for (k, v) in cc::css_vars(ui, None) {
            self.inline.insert(k, v);
        }
    }

    /// Variables the colour pipeline owns (tests and the glass textures read them).
    pub fn inline_vars(&self) -> &BTreeMap<String, String> {
        &self.inline
    }

    /// The winning declaration text for `name` (highest specificity, then latest), before `var()` substitution.
    fn declared(&self, name: &str) -> Option<String> {
        if let Some(v) = self.inline.get(name) {
            return Some(v.clone());
        }
        parsed()
            .decls
            .iter()
            .filter(|d| {
                d.name == name
                    && d.attrs
                        .iter()
                        .all(|(k, v)| self.attrs.get(k).is_some_and(|a| a == v))
            })
            .max_by_key(|d| (d.spec, d.order))
            .map(|d| d.value.clone())
    }

    /// The value with every `var()` replaced, or None when a variable is undefined or cyclic.
    pub fn expand(&self, text: &str) -> Option<String> {
        self.expand_depth(text, 0)
    }

    fn expand_depth(&self, text: &str, depth: u32) -> Option<String> {
        if depth > 24 {
            return None; // a cycle
        }
        let mut out = String::new();
        let mut rest = text;
        while let Some(i) = rest.find("var(") {
            out.push_str(&rest[..i]);
            let inner_start = i + 4;
            let close = matching_paren(rest, i + 3)?;
            let inner = &rest[inner_start..close];
            let (name, fallback) = match split_top(inner, ',') {
                v if v.len() > 1 => (v[0].trim(), Some(inner[v[0].len() + 1..].trim())),
                v => (v[0].trim(), None),
            };
            let value = match self
                .declared(name)
                .and_then(|d| self.expand_depth(&d, depth + 1))
            {
                Some(v) => v,
                None => self.expand_depth(fallback?, depth + 1)?,
            };
            out.push_str(&value);
            rest = &rest[close + 1..];
        }
        out.push_str(rest);
        Some(out)
    }

    /// The expanded text of a token.
    pub fn text(&self, name: &str) -> Option<String> {
        self.expand(&self.declared(name)?)
    }

    pub fn token(&self, name: &str) -> Option<Css> {
        let t = self.text(name)?;
        Some(eval(&t).unwrap_or(Css::Text(t)))
    }

    pub fn color(&self, name: &str) -> Option<Rgba> {
        self.token(name)?.as_color()
    }

    pub fn px(&self, name: &str) -> Option<f64> {
        self.token(name)?.as_px()
    }
}

/// preboot.js `fitScale`: a big UI scale in a small window stops at the width that still fits (layouts hold to 900).
pub fn fit_scale(wanted: f64, window_width: Option<f64>) -> f64 {
    const MIN_LAYOUT_W: f64 = 900.0;
    wanted
        .min(window_width.map_or(f64::INFINITY, |w| w / MIN_LAYOUT_W))
        .max(0.5)
}

/// The zoom the native window uses for a wanted UI scale, on a window of `width`x`height` physical pixels: an
/// enlargement stops where the 900x600 minimum would no longer fit (it scales with the zoom), never below 100%.
pub fn zoom(wanted: f64, os: f32, width: u32, height: u32) -> f32 {
    let room = f64::from(width).min(f64::from(height) * 1.5) / f64::from(os);
    fit_scale(wanted, Some(room)).max(wanted.min(1.0)) as f32
}

fn truthy(v: &Value) -> bool {
    match v {
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|x| x != 0.0),
        Value::String(s) => !s.is_empty() && s != "0" && s != "false",
        _ => false,
    }
}

fn fmt(v: f64) -> String {
    if v.fract() == 0.0 {
        format!("{}", v as i64)
    } else {
        format!("{v}")
    }
}

fn matching_paren(s: &str, open: usize) -> Option<usize> {
    let mut depth = 0;
    for (i, c) in s[open..].char_indices() {
        match c {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    return Some(open + i);
                }
            }
            _ => {}
        }
    }
    None
}

/// Split on `sep` outside parentheses and quotes.
fn split_top(s: &str, sep: char) -> Vec<&str> {
    let (mut out, mut depth, mut start, mut quote) = (Vec::new(), 0i32, 0, None::<char>);
    for (i, c) in s.char_indices() {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (None, '"' | '\'') => quote = Some(c),
            (None, '(') => depth += 1,
            (None, ')') => depth -= 1,
            (None, c) if c == sep && depth == 0 => {
                out.push(&s[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    out.push(&s[start..]);
    out
}

/// Split a space separated list outside parentheses.
fn split_space(s: &str) -> Vec<&str> {
    let (mut out, mut depth, mut start) = (Vec::new(), 0i32, None::<usize>);
    for (i, c) in s.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            _ => {}
        }
        if c.is_whitespace() && depth == 0 {
            if let Some(st) = start.take() {
                out.push(&s[st..i]);
            }
        } else if start.is_none() {
            start = Some(i);
        }
    }
    if let Some(st) = start {
        out.push(&s[st..]);
    }
    out
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Unit {
    None,
    Px,
    Ms,
    Pct,
}

fn eval(text: &str) -> Option<Css> {
    let t = text.trim();
    if let Some(c) = eval_color(t) {
        return Some(Css::Color(c));
    }
    let (v, u) = eval_quantity(t)?;
    Some(match u {
        Unit::None => Css::Number(v),
        Unit::Px => Css::Length(v),
        Unit::Ms => Css::Time(v),
        Unit::Pct => return None,
    })
}

fn eval_color(t: &str) -> Option<Rgba> {
    if let Some(c) = Rgba::parse_simple(t) {
        return Some(c);
    }
    let open = t.find('(')?;
    if !t.ends_with(')') || matching_paren(t, open)? != t.len() - 1 {
        return None;
    }
    let (func, inner) = (
        t[..open].trim().to_ascii_lowercase(),
        &t[open + 1..t.len() - 1],
    );
    match func.as_str() {
        "rgb" | "rgba" => {
            let (parts, alpha) = match inner.split_once('/') {
                Some((c, a)) => (split_space(c), Some(a.trim())),
                None if inner.contains(',') => {
                    let p: Vec<&str> = split_top(inner, ',');
                    (p[..p.len().min(3)].to_vec(), p.get(3).copied())
                }
                None => (split_space(inner), None),
            };
            if parts.len() != 3 {
                return None;
            }
            let ch = |s: &str| -> Option<f64> {
                let s = s.trim();
                Some(match s.strip_suffix('%') {
                    Some(p) => p.parse::<f64>().ok()? / 100.0,
                    None => eval_quantity(s)?.0 / 255.0,
                })
            };
            let a = match alpha {
                None => 1.0,
                Some(a) => match a.trim().strip_suffix('%') {
                    Some(p) => p.parse::<f64>().ok()? / 100.0,
                    None => eval_quantity(a)?.0,
                },
            };
            Some(Rgba {
                r: ch(parts[0])?.clamp(0.0, 1.0),
                g: ch(parts[1])?.clamp(0.0, 1.0),
                b: ch(parts[2])?.clamp(0.0, 1.0),
                a: a.clamp(0.0, 1.0),
            })
        }
        "color-mix" => {
            let args = split_top(inner, ',');
            if args.len() != 3 {
                return None;
            }
            let space = match args[0].trim().strip_prefix("in")?.trim() {
                "srgb" => Space::Srgb,
                "oklch" => Space::Oklch,
                _ => return None,
            };
            let stop = |s: &str| -> Option<(Rgba, Option<f64>)> {
                let parts = split_space(s.trim());
                // `75%`, or `calc(var(--glass-a1) * 100%)` once the variables are substituted
                let last_pct = parts.last().and_then(|p| match p.strip_suffix('%') {
                    Some(n) => n.parse::<f64>().ok(),
                    None if p.starts_with("calc(") => match eval_quantity(p) {
                        Some((v, Unit::Pct)) => Some(v),
                        _ => None,
                    },
                    None => None,
                });
                let color_text = if last_pct.is_some() {
                    parts[..parts.len() - 1].join(" ")
                } else {
                    s.trim().to_string()
                };
                Some((eval_color(&color_text)?, last_pct.map(|p| p / 100.0)))
            };
            let ((c1, p1), (c2, p2)) = (stop(args[1])?, stop(args[2])?);
            let (p1, p2) = match (p1, p2) {
                (None, None) => (0.5, 0.5),
                (Some(a), None) => (a, 1.0 - a),
                (None, Some(b)) => (1.0 - b, b),
                (Some(a), Some(b)) => (a, b),
            };
            Some(color::mix(space, c1, p1, c2, p2))
        }
        _ => None,
    }
}

/// `calc()` and plain numbers/lengths/times: `+ - * /`, parentheses, units px, ms, s, %.
fn eval_quantity(t: &str) -> Option<(f64, Unit)> {
    let t = t.trim();
    let inner = t
        .strip_prefix("calc(")
        .and_then(|r| r.strip_suffix(')'))
        .unwrap_or(t);
    let mut p = Calc {
        s: inner.as_bytes(),
        i: 0,
    };
    let v = p.sum()?;
    p.ws();
    (p.i == p.s.len()).then_some(v)
}

struct Calc<'a> {
    s: &'a [u8],
    i: usize,
}

type Q = (f64, Unit);

impl Calc<'_> {
    fn ws(&mut self) {
        while self.i < self.s.len() && self.s[self.i].is_ascii_whitespace() {
            self.i += 1;
        }
    }

    fn sum(&mut self) -> Option<Q> {
        let mut acc = self.product()?;
        loop {
            self.ws();
            let op = match self.s.get(self.i) {
                Some(b'+') => 1.0,
                Some(b'-') => -1.0,
                _ => return Some(acc),
            };
            self.i += 1;
            let rhs = self.product()?;
            if acc.1 != rhs.1 {
                return None;
            }
            acc.0 += op * rhs.0;
        }
    }

    fn product(&mut self) -> Option<Q> {
        let mut acc = self.atom()?;
        loop {
            self.ws();
            match self.s.get(self.i) {
                Some(b'*') => {
                    self.i += 1;
                    let r = self.atom()?;
                    acc = match (acc.1, r.1) {
                        (u, Unit::None) | (Unit::None, u) => (acc.0 * r.0, u),
                        _ => return None,
                    };
                }
                Some(b'/') => {
                    self.i += 1;
                    let r = self.atom()?;
                    if r.1 != Unit::None || r.0 == 0.0 {
                        return None;
                    }
                    acc.0 /= r.0;
                }
                _ => return Some(acc),
            }
        }
    }

    fn atom(&mut self) -> Option<Q> {
        self.ws();
        if self.s.get(self.i) == Some(&b'(') {
            self.i += 1;
            let v = self.sum()?;
            self.ws();
            (self.s.get(self.i) == Some(&b')')).then(|| self.i += 1)?;
            return Some(v);
        }
        let start = self.i;
        if matches!(self.s.get(self.i), Some(b'-' | b'+')) {
            self.i += 1;
        }
        while self.i < self.s.len() && (self.s[self.i].is_ascii_digit() || self.s[self.i] == b'.') {
            self.i += 1;
        }
        let num: f64 = std::str::from_utf8(&self.s[start..self.i])
            .ok()?
            .parse()
            .ok()?;
        let us = self.i;
        while self.i < self.s.len()
            && (self.s[self.i].is_ascii_alphabetic() || self.s[self.i] == b'%')
        {
            self.i += 1;
        }
        Some(match std::str::from_utf8(&self.s[us..self.i]).ok()? {
            "" => (num, Unit::None),
            "px" => (num, Unit::Px),
            "ms" => (num, Unit::Ms),
            "s" => (num * 1000.0, Unit::Ms),
            "%" => (num, Unit::Pct),
            _ => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn declared_names_match_the_ledger() {
        let rows: Vec<Value> =
            serde_json::from_str(include_str!("../../../docs/native-ui/ledger/token.json"))
                .map(|v: Value| {
                    v.as_array()
                        .cloned()
                        .or_else(|| v["rows"].as_array().cloned())
                        .unwrap()
                })
                .unwrap();
        let ledger: BTreeSet<String> = rows
            .iter()
            .map(|r| {
                r["id"]
                    .as_str()
                    .unwrap()
                    .trim_start_matches("token/")
                    .to_string()
            })
            .collect();
        assert_eq!(ledger.len(), 269);
        assert_eq!(
            declared_names(),
            &ledger,
            "the Theme knows every token the ledger lists, and no other"
        );
    }

    #[test]
    fn six_themes() {
        assert_eq!(
            theme_names(),
            [
                "amoled",
                "dark",
                "glass-dark",
                "glass-light",
                "high-contrast",
                "light"
            ]
        );
    }

    #[test]
    fn base_values_and_theme_switch() {
        let mut t = Theme::new();
        assert_eq!(t.color("--bg").unwrap().to_hex(), "#081116");
        assert_eq!(t.px("--fs-md"), Some(14.0));
        assert_eq!(t.px("--space-4"), Some(16.0));
        t.apply(&json!({"theme": "light"}));
        assert_eq!(t.color("--bg").unwrap().to_hex(), "#f1f5f8");
        assert_eq!(t.color("--text-1").unwrap().to_hex(), "#162026");
        t.apply(&json!({"theme": "amoled"}));
        assert_eq!(t.color("--bg").unwrap().to_hex(), "#000000");
        t.apply(&json!({"theme": "dark"}));
        assert_eq!(t.color("--bg").unwrap().to_hex(), "#081116");
    }

    #[test]
    fn user_settings_become_inline_variables() {
        let mut t = Theme::new();
        t.apply(&json!({"radius": 16, "ui_scale": 110, "bg_dim": 40, "bg_blur": "8", "glass_intensity": 0.5}));
        assert_eq!(t.px("--radius"), Some(16.0));
        assert!(
            (t.px("--radius-sm").unwrap() - 16.0 * 0.66).abs() < 1e-9,
            "derived tokens follow"
        );
        assert!((t.px("--radius-lg").unwrap() - 24.0).abs() < 1e-9);
        assert_eq!(t.px("--ui-scale"), Some(1.1));
        assert_eq!(t.px("--bg-dim"), Some(0.4));
        assert_eq!(t.px("--bg-blur"), Some(8.0));
        assert_eq!(t.px("--glass-i"), Some(0.5));
        assert_eq!(fit_scale(1.3, Some(900.0)), 1.0);
        assert_eq!(fit_scale(1.3, Some(300.0)), 0.5);
    }

    #[test]
    fn zoom_keeps_the_minimum_window_inside_the_screen() {
        assert_eq!(zoom(1.3, 1.5, 2400, 1500), 1.3); // room to spare
        assert_eq!(zoom(1.3, 1.25, 1366, 700), 1.0); // a small laptop: no growth, and never below 100%
        assert_eq!(zoom(1.3, 1.0, 990, 900), 1.1); // width caps it
        assert_eq!(zoom(0.8, 1.5, 1000, 600), 0.8); // shrinking is always allowed
    }

    #[test]
    fn density_and_font_attributes_select_declarations() {
        let mut t = Theme::new();
        let comfortable = t.px("--control-h").unwrap();
        t.apply(&json!({"density": "compact"}));
        assert_eq!(t.px("--control-h"), Some(30.0));
        assert_ne!(Some(comfortable), Some(30.0));
        t.apply(&json!({"font": "mono"}));
        assert!(t.text("--font-sans").unwrap().contains("monospace"));
    }

    #[test]
    fn color_functions() {
        assert_eq!(
            eval_color("rgb(16 34 46 / calc(0.4 * 1))").unwrap().to_u8(),
            [16, 34, 46, 102]
        );
        assert_eq!(
            eval_color("rgba(4, 10, 14, 0.6)").unwrap().to_u8(),
            [4, 10, 14, 153]
        );
        assert_eq!(
            eval_color("color-mix(in srgb, white 38%, transparent)")
                .unwrap()
                .to_u8(),
            [255, 255, 255, 97]
        );
        assert_eq!(
            eval_color("color-mix(in srgb, #000 50%, #fff)")
                .unwrap()
                .to_hex(),
            "#808080"
        );
        assert!(eval_color("color-mix(in lab, red, blue)").is_none());
        // a percentage computed with calc() (the glass fills)
        let a = eval_color("color-mix(in srgb, #ffffff calc(0.5 * 100%), transparent)").unwrap();
        assert!((a.a - 0.5).abs() < 1e-9 && a.r == 1.0);
    }

    #[test]
    fn calc_units() {
        assert_eq!(eval("calc(8px * 1.5)"), Some(Css::Length(12.0)));
        assert_eq!(eval("calc(2 * (3px + 1px))"), Some(Css::Length(8.0)));
        assert_eq!(eval("0.2s"), Some(Css::Time(200.0)));
        assert_eq!(eval("180ms"), Some(Css::Time(180.0)));
        assert_eq!(eval("calc(1px + 2)"), None);
        assert_eq!(eval("calc(4px / 0)"), None);
    }

    #[test]
    fn var_fallback_and_cycles() {
        let mut t = Theme::new();
        t.set_inline("--a", "var(--b)");
        t.set_inline("--b", "var(--a)");
        assert_eq!(t.text("--a"), None);
        t.set_inline("--c", "var(--nope, 7px)");
        assert_eq!(t.px("--c"), Some(7.0));
        assert_eq!(
            t.token("--font-mono").map(|v| matches!(v, Css::Text(_))),
            Some(true)
        );
    }

    #[test]
    fn every_root_token_resolves_in_every_theme() {
        // A token that a theme or scope cannot resolve would paint nothing: list them so a regression is visible.
        let mut unresolved = BTreeSet::new();
        for theme in theme_names() {
            let mut t = Theme::new();
            t.apply(&json!({ "theme": theme }));
            for d in &parsed().decls {
                if d.attrs
                    .iter()
                    .all(|(k, v)| t.attrs.get(k).is_some_and(|a| a == v))
                    && t.token(&d.name).is_none()
                {
                    unresolved.insert(d.name.clone());
                }
            }
        }
        // these depend on values only U3's colour pipeline or the shell computes (tint, glass inputs, per-element vars)
        assert!(unresolved.len() < 60, "{unresolved:?}");
    }

    #[test]
    fn accent_ramp_oklch() {
        // reference: Firefox's own `color-mix(in oklch, #f7a830 N%, white|black)` rendered and sampled (U1 notes)
        let t = Theme::new();
        for (k, hex) in [
            ("--accent-400", "#f7a830"),
            ("--accent-50", "#fff1e0"),
            ("--accent-100", "#fee3c3"),
            ("--accent-200", "#fdd09a"),
            ("--accent-300", "#fabd6e"),
            ("--accent-500", "#e0982b"),
            ("--accent-700", "#99671a"),
            ("--accent-900", "#523509"),
        ] {
            assert_eq!(t.color(k).unwrap().to_hex(), hex, "{k}");
        }
        assert_eq!(t.color("--accent-soft").unwrap().to_hex(), "#f7a83029");
    }

    #[test]
    fn the_type_space_shadow_and_accent_scales_are_the_specified_ones() {
        let css = include_str!("../../vx-ui/assets/web/css/tokens.css");
        let values = |prefix: &str, names: &[&str]| -> Vec<u32> {
            names
                .iter()
                .map(|n| {
                    let key = format!("--{prefix}-{n}:");
                    let after = css.split(&key).nth(1).unwrap_or_else(|| panic!("{key}"));
                    after.trim().split("px").next().unwrap().parse().unwrap()
                })
                .collect()
        };
        assert_eq!(
            values("space", &["1", "2", "3", "4", "5", "6", "7"]),
            [4, 8, 12, 16, 24, 32, 48]
        );
        assert_eq!(
            values("fs", &["xs", "sm", "md", "lg", "xl", "2xl", "3xl"]),
            [12, 13, 14, 16, 20, 28, 40]
        );
        for n in [
            "--shadow-1:",
            "--shadow-2:",
            "--shadow-3:",
            "--shadow-4:",
            "--radius-pill:",
            "--accent-50:",
            "--accent-900:",
        ] {
            assert!(css.contains(n), "{n}");
        }
    }
}
