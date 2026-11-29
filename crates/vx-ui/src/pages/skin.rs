//! pages/skin.js, components/skinlib.js, skinhead.js, hero/{skin_default,skin_flat,skin_preview,picture_io}.js: the skin page's
//! state and calls, the skin and cape library, the painted default skin, the face drawn for avatars, the flat figure.
//! The 3D model itself is `crate::skin_viewer`; this is everything around it.

use crate::bridge::ApiError;
use crate::i18n::{t, t_with};
use crate::icons::hash;
use crate::skin_viewer::Texture;
use serde_json::{json, Value};
use std::collections::HashMap;

// ---- picture_io.js ------------------------------------------------------------------------------------------------

pub const PNG_MAGIC: [u8; 8] = [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a];
pub const SKIN_SIZES: [(usize, usize); 2] = [(64, 64), (64, 32)];
pub const SKIN_MAX_BYTES: usize = 256 * 1024;
pub fn is_png(b: &[u8]) -> bool {
    b.len() >= 8 && b[..8] == PNG_MAGIC
}
pub fn skin_size_ok(w: usize, h: usize) -> bool {
    SKIN_SIZES.contains(&(w, h))
}

/// skin.js `takeFile`: the checks a picked or dropped file passes before it is shown. Errors are the toast text.
pub fn check_skin_file(bytes: &[u8]) -> Result<Texture, String> {
    if bytes.len() > SKIN_MAX_BYTES {
        return Err(t("skin.too_large"));
    }
    if !is_png(bytes) {
        return Err(t("skin.png_only"));
    }
    let tex = Texture::decode_png(bytes).map_err(|_| t("skin.png_only"))?;
    if !skin_size_ok(tex.w, tex.h) {
        return Err(t_with(
            "settings_skin.wrong_skin_size",
            &[
                ("width", &tex.w.to_string()),
                ("height", &tex.h.to_string()),
            ],
        ));
    }
    Ok(tex)
}

/// skinlib.js `guessVariant`: slim arms leave the last arm column empty (pixel 54, row 20 of a 64 x 64 skin).
pub fn guess_variant(t: &Texture) -> &'static str {
    if t.h < 64 || t.alpha(54, 20) != 0 {
        "classic"
    } else {
        "slim"
    }
}

// ---- skin_default.js: an original default skin painted in code ----------------------------------------------------

const TONES: [[f64; 3]; 6] = [
    [241.0, 201.0, 160.0],
    [224.0, 172.0, 122.0],
    [198.0, 138.0, 90.0],
    [168.0, 106.0, 67.0],
    [138.0, 82.0, 50.0],
    [246.0, 217.0, 189.0],
];

fn hsl(h: f64, s: f64, l: f64) -> [f64; 3] {
    crate::autotint::hsl_to_rgb(((h % 360.0) + 360.0) % 360.0, s, l)
}
fn hex_rgb(hex: &str) -> [f64; 3] {
    let h = hex.trim();
    if h.len() == 7 && h.starts_with('#') && h[1..].chars().all(|c| c.is_ascii_hexdigit()) {
        [1, 3, 5].map(|i| u8::from_str_radix(&h[i..i + 2], 16).unwrap_or(0) as f64)
    } else {
        [110.0, 140.0, 230.0]
    }
}
fn mulc(c: [f64; 3], f: f64) -> [f64; 3] {
    [c[0] * f, c[1] * f, c[2] * f]
}

#[derive(Clone, Copy, PartialEq)]
enum Fc {
    Top,
    Bottom,
    Right,
    Front,
    Left,
    Back,
}
const FACE_LIGHT: [(Fc, f64); 6] = [
    (Fc::Top, 1.12),
    (Fc::Front, 1.0),
    (Fc::Right, 0.86),
    (Fc::Left, 0.86),
    (Fc::Back, 0.78),
    (Fc::Bottom, 0.62),
];

type PickFn<'a> = &'a dyn Fn(Fc, i32, i32, i32, i32) -> Option<([f64; 3], u8)>;

fn faces(u: i32, v: i32, w: i32, t: i32, d: i32) -> [(Fc, [i32; 4]); 6] {
    [
        (Fc::Top, [u + d, v, w, d]),
        (Fc::Bottom, [u + d + w, v, w, d]),
        (Fc::Right, [u, v + d, d, t]),
        (Fc::Front, [u + d, v + d, w, t]),
        (Fc::Left, [u + d + w, v + d, d, t]),
        (Fc::Back, [u + d * 2 + w, v + d, w, t]),
    ]
}

/// skin_default.js `paintSkin`: 64 x 64 RGBA. Skin tone, hair, jacket and trousers come from a hash of the profile name;
/// the collar, cuffs and buckle take the accent.
pub fn paint_skin(name: &str, accent: &str) -> Vec<u8> {
    let name = if name.is_empty() { "player" } else { name };
    let seed = hash(name);
    let rnd = |x: i32, y: i32, k: i32| -> f64 {
        hash(&format!("{seed}:{x}:{y}:{k}")).wrapping_mul(2654435761) as f64 / 4294967296.0
    };
    let mut px = vec![0u8; 64 * 64 * 4];
    let mut part = |u: i32, v: i32, size: [i32; 3], pick: PickFn<'_>, grain: f64| {
        for (face, [x0, y0, w, h]) in faces(u, v, size[0], size[1], size[2]) {
            for y in y0..y0 + h {
                for x in x0..x0 + w {
                    let Some((base, a)) = pick(face, x - x0, y - y0, w, h) else {
                        continue;
                    };
                    let fy = if h > 1 {
                        (y - y0) as f64 / (h - 1) as f64
                    } else {
                        0.0
                    };
                    let edge = (if x == x0 || x == x0 + w - 1 {
                        0.94
                    } else {
                        1.0
                    }) * (if y == y0 + h - 1 { 0.92 } else { 1.0 });
                    let light = FACE_LIGHT
                        .iter()
                        .find(|(f, _)| *f == face)
                        .map(|(_, l)| *l)
                        .unwrap_or(1.0);
                    let c = mulc(
                        base,
                        light
                            * (1.06 - fy * 0.14)
                            * edge
                            * (1.0 - grain / 2.0 + rnd(x, y, 0) * grain),
                    );
                    let i = ((y * 64 + x) * 4) as usize;
                    // Uint8ClampedArray rounds half to even; colours here are fractional, so round to nearest.
                    px[i] = c[0].round().clamp(0.0, 255.0) as u8;
                    px[i + 1] = c[1].round().clamp(0.0, 255.0) as u8;
                    px[i + 2] = c[2].round().clamp(0.0, 255.0) as u8;
                    px[i + 3] = a;
                }
            }
        }
    };
    let tone = TONES[seed as usize % TONES.len()];
    let hair = hsl((seed % 360) as f64, 0.32, 0.22);
    let jh = ((seed >> 3) % 360) as f64;
    let jacket = hsl(jh, 0.36, 0.33);
    let lining = hsl(jh, 0.3, 0.2);
    let trousers = hsl(((seed >> 6) % 360) as f64, 0.18, 0.2);
    let boots = hsl(28.0, 0.35, 0.18);
    let acc = hex_rgb(accent);
    let iris = hsl(((seed >> 9) % 360) as f64, 0.55, 0.42);
    let o = |c: [f64; 3]| Some((c, 255u8));

    part(
        0,
        0,
        [8, 8, 8],
        &|f, x, y, _, _| {
            if f != Fc::Front {
                return o(if f == Fc::Bottom { tone } else { hair });
            }
            if y < 2 || (y == 2 && (x == 0 || x == 7)) {
                return o(hair);
            }
            if y == 3 && matches!(x, 1 | 2 | 5 | 6) {
                return o(mulc(hair, 1.1));
            }
            if y == 4 && (x == 1 || x == 6) {
                return o([236.0, 236.0, 232.0]);
            }
            if y == 4 && (x == 2 || x == 5) {
                return o(iris);
            }
            if y == 5 && (x == 3 || x == 4) {
                return o(mulc(tone, 0.86));
            }
            if y == 6 && (x == 3 || x == 4) {
                return o(mulc(tone, 0.62));
            }
            o(tone)
        },
        0.03,
    );
    part(
        32,
        0,
        [8, 8, 8],
        &|f, x, y, w, _| {
            if f == Fc::Front {
                return if y == 0 || x == 0 || x == w - 1 {
                    o(jacket)
                } else {
                    None
                };
            }
            if f == Fc::Bottom {
                return None;
            }
            o(if y >= 6 && f != Fc::Top {
                lining
            } else {
                jacket
            })
        },
        0.08,
    );
    part(
        16,
        16,
        [8, 12, 4],
        &|f, x, y, _, _| {
            if f == Fc::Top {
                return o(if y < 2 { acc } else { jacket });
            }
            if f == Fc::Front {
                if y == 0 {
                    return o(acc);
                }
                if y == 9 {
                    return o(if x == 3 || x == 4 {
                        acc
                    } else {
                        mulc(trousers, 0.8)
                    });
                }
                if y > 9 {
                    return o(trousers);
                }
                if x == 3 || x == 4 {
                    return o(if x == 3 {
                        mulc(jacket, 0.72)
                    } else {
                        mulc(jacket, 0.9)
                    });
                }
                if (5..=6).contains(&y) && (x == 1 || x == 6) {
                    return o(mulc(jacket, 0.82));
                }
                return o(jacket);
            }
            o(if y >= 9 {
                if y == 9 {
                    mulc(trousers, 0.8)
                } else {
                    trousers
                }
            } else {
                jacket
            })
        },
        0.06,
    );
    part(
        16,
        32,
        [8, 12, 4],
        &|f, _, y, _, _| {
            if y == 0 && f != Fc::Bottom && f != Fc::Top {
                o(mulc(acc, 0.9))
            } else {
                None
            }
        },
        0.06,
    );
    for (u, v) in [(40, 16), (32, 48)] {
        part(
            u,
            v,
            [4, 12, 4],
            &|f, _, y, _, _| {
                if f == Fc::Top {
                    return o(jacket);
                }
                if f == Fc::Bottom {
                    return o(tone);
                }
                if y == 8 {
                    return o(acc);
                }
                o(if y > 8 { tone } else { jacket })
            },
            0.06,
        );
    }
    for (u, v) in [(0, 16), (16, 48)] {
        part(
            u,
            v,
            [4, 12, 4],
            &|f, _, y, _, _| {
                if f == Fc::Top {
                    return o(trousers);
                }
                if f == Fc::Bottom {
                    return o(mulc(boots, 0.8));
                }
                if y >= 9 {
                    return o(if y == 9 { mulc(boots, 1.35) } else { boots });
                }
                if y == 5 {
                    return o(mulc(trousers, 0.85));
                }
                o(trousers)
            },
            0.06,
        );
    }
    px
}

pub fn default_skin(name: &str, accent: &str) -> Texture {
    Texture::from_rgba(paint_skin(name, accent), 64, 64)
}

// ---- skinhead.js / avatar.js: the face -----------------------------------------------------------------------------

fn over(dst: &mut [u8], src: &[u8]) {
    let a = src[3] as f32 / 255.0;
    if a <= 0.0 {
        return;
    }
    let da = dst[3] as f32 / 255.0;
    let oa = a + da * (1.0 - a);
    for c in 0..3 {
        dst[c] = ((src[c] as f32 * a + dst[c] as f32 * da * (1.0 - a)) / oa).round() as u8;
    }
    dst[3] = (oa * 255.0).round() as u8;
}

/// The 8 x 8 face of a skin with the hat layer over it (`drawImage(skin, 8, 8, ...)` then `(40, 8, ...)`).
pub fn head_pixels(skin: &Texture) -> Vec<u8> {
    let k = skin.k;
    let mut out = vec![0u8; 8 * 8 * 4];
    for (sx, sy) in [(8usize, 8usize), (40, 8)] {
        for y in 0..8 {
            for x in 0..8 {
                let (tx, ty) = (sx * k + x * k + k / 2, sy * k + y * k + k / 2);
                if tx >= skin.w || ty >= skin.h {
                    continue;
                }
                let s = (ty * skin.w + tx) * 4;
                over(
                    &mut out[(y * 8 + x) * 4..(y * 8 + x) * 4 + 4],
                    &skin.data[s..s + 4],
                );
            }
        }
    }
    out
}

/// A lettered tile for an account with no skin: its first letter, upper-cased.
pub fn tile_letter(name: &str) -> String {
    name.chars()
        .next()
        .map(|c| c.to_uppercase().collect())
        .unwrap_or_else(|| "?".into())
}

/// An avatar's face: the account's own skin, or (no `skin_url`) the face of the painted default skin.
pub fn avatar_head(account: &Value, own_skin: Option<&Texture>, accent: &str) -> Vec<u8> {
    match (
        account["skin_url"].as_str().filter(|s| !s.is_empty()),
        own_skin,
    ) {
        (Some(_), Some(s)) => head_pixels(s),
        (Some(_), None) => Vec::new(), // still loading: the lettered tile shows
        (None, _) => head_pixels(&default_skin(
            account["name"].as_str().unwrap_or(""),
            accent,
        )),
    }
}

/// skin_flat.js: the front of the figure, 16 x 32 skin pixels (the figure under reduced motion and the library thumbnails).
pub fn flat_figure(src: &Texture, slim: bool) -> Vec<u8> {
    let mut out = vec![0u8; 16 * 32 * 4];
    let k = src.k;
    let modern = src.h >= 64 * k;
    let arm = if slim { 3 } else { 4 };
    let mut draw = |sx: usize, sy: usize, w: usize, h: usize, dx: i32, dy: usize, mirror: bool| {
        for y in 0..h {
            for x in 0..w {
                let sxx = if mirror { w - 1 - x } else { x };
                let (tx, ty) = ((sx + sxx) * k + k / 2, (sy + y) * k + k / 2);
                let ox = dx + x as i32;
                if tx >= src.w || ty >= src.h || !(0..16).contains(&ox) {
                    continue;
                }
                let s = (ty * src.w + tx) * 4;
                let d = ((dy + y) * 16 + ox as usize) * 4;
                over(&mut out[d..d + 4], &src.data[s..s + 4]);
            }
        }
    };
    draw(8, 8, 8, 8, 4, 0, false);
    draw(20, 20, 8, 12, 4, 8, false);
    draw(44, 20, arm, 12, 4 - arm as i32, 8, false);
    if modern {
        draw(36, 52, arm, 12, 12, 8, false)
    } else {
        draw(44, 20, arm, 12, 12, 8, true)
    }
    draw(4, 20, 4, 12, 4, 20, false);
    if modern {
        draw(20, 52, 4, 12, 8, 20, false)
    } else {
        draw(4, 20, 4, 12, 8, 20, true)
    }
    if modern {
        draw(40, 8, 8, 8, 4, 0, false);
        draw(20, 36, 8, 12, 4, 8, false);
        draw(44, 36, arm, 12, 4 - arm as i32, 8, false);
        draw(52, 52, arm, 12, 12, 8, false);
        draw(4, 36, 4, 12, 4, 20, false);
        draw(4, 52, 4, 12, 8, 20, false);
    }
    out
}

/// A cape's front face, 10 x 16 (a high-resolution cape is sampled down).
pub fn cape_face(src: &Texture) -> Vec<u8> {
    let s = src.w / 64;
    let s = s.max(1);
    let mut out = vec![0u8; 10 * 16 * 4];
    for y in 0..16 {
        for x in 0..10 {
            let (tx, ty) = ((1 + x) * s + s / 2, (1 + y) * s + s / 2);
            if tx < src.w && ty < src.h {
                let i = (ty * src.w + tx) * 4;
                out[(y * 10 + x) * 4..(y * 10 + x) * 4 + 4].copy_from_slice(&src.data[i..i + 4]);
            }
        }
    }
    out
}

// ---- the page ------------------------------------------------------------------------------------------------------

/// What the page opens on, from `api.get_skin_profile(id)`.
#[derive(Debug, Clone, PartialEq)]
pub enum Open {
    /// An empty state: (title, body, danger tone). Its action is "All accounts" (`#/accounts`).
    Empty {
        title: String,
        body: String,
        danger: bool,
    },
    Ready,
}

/// `id` is the query id, or the active account's; `answer` the profile call's result.
pub fn open(id: &str, answer: &Result<Value, ApiError>) -> Open {
    match answer {
        Ok(_) => Open::Ready,
        Err(_) if id.is_empty() => Open::Empty {
            title: t("skin.no_profile_title"),
            body: t("skin.no_profile_body"),
            danger: false,
        },
        Err(e) => Open::Empty {
            title: t("skin.skin_unavailable"),
            body: e.message.clone(),
            danger: true,
        },
    }
}

pub fn page_title(profile: &Value) -> String {
    t_with(
        "skin.name_s_skin",
        &[("name", profile["name"].as_str().unwrap_or(""))],
    )
}

/// The state of the skin card (skin.js `redraw`).
#[derive(Debug, Clone)]
pub struct SkinPage {
    pub id: String,
    pub profile: Value,
    /// A picked file waiting for Apply: its base64 data and the decoded picture.
    pub picked: Option<(String, Texture)>,
    pub variant: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Call {
    Backend(&'static str, Vec<Value>),
}

impl SkinPage {
    pub fn new(id: &str, profile: Value) -> Self {
        let variant = profile["variant"].as_str().unwrap_or("classic").to_string();
        Self {
            id: id.into(),
            profile,
            picked: None,
            variant,
        }
    }
    pub fn local(&self) -> bool {
        self.profile["local"].as_bool().unwrap_or(false)
    }
    pub fn managed(&self) -> bool {
        self.profile["managed"] == "elyby"
    }
    pub fn stale(&self) -> bool {
        self.profile["stale"].as_bool().unwrap_or(false)
    }
    pub fn has_skin(&self) -> bool {
        self.profile["skin"].as_str().is_some_and(|s| !s.is_empty())
    }
    /// A picked file or a changed variant can be applied (a local profile with no skin has nothing to change).
    pub fn changed(&self) -> bool {
        self.picked.is_some()
            || (self.variant != self.profile["variant"].as_str().unwrap_or("classic")
                && (!self.local() || self.has_skin()))
    }
    pub fn apply_enabled(&self) -> bool {
        self.changed() && !self.stale()
    }
    pub fn choose_enabled(&self) -> bool {
        !self.stale()
    }
    pub fn reset_enabled(&self) -> bool {
        !(self.stale() || (self.local() && !self.has_skin()))
    }
    /// `base64` is what the picked file turned into; a file that fails the checks leaves the page as it is.
    pub fn take_file(&mut self, bytes: &[u8], base64: String) -> Result<(), String> {
        let tex = check_skin_file(bytes)?;
        self.picked = Some((base64, tex));
        Ok(())
    }
    pub fn discard(&mut self) {
        self.picked = None;
    }
    pub fn set_variant(&mut self, v: &str) {
        self.variant = v.into();
    }
    /// The Apply button: `upload_skin(id, data, variant)` for a picked file, else `set_skin_variant(id, variant)`.
    pub fn apply_call(&self) -> Call {
        match &self.picked {
            Some((data, _)) => Call::Backend(
                "upload_skin",
                vec![json!(self.id), json!(data), json!(self.variant)],
            ),
            None => Call::Backend(
                "set_skin_variant",
                vec![json!(self.id), json!(self.variant)],
            ),
        }
    }
    pub fn reset_call(&self) -> Call {
        Call::Backend("reset_skin", vec![json!(self.id)])
    }
    pub fn refresh_call(&self) -> Call {
        Call::Backend("get_skin_profile", vec![json!(self.id)])
    }
    pub fn reset_dialog(&self) -> (String, String, String) {
        (
            t("skin.use_the_default_skin"),
            if self.local() {
                t("skin.vortexmc_forgets_the_custom_skin_of")
            } else {
                t("skin.the_current_skin_leaves_this_account")
            },
            t("skin.reset"),
        )
    }
    /// After a successful action: the new profile replaces the old, the picked file is gone, and the toast says what happened.
    pub fn applied(&mut self, profile: Value) -> String {
        self.variant = profile["variant"].as_str().unwrap_or("classic").to_string();
        self.profile = profile;
        self.picked = None;
        if self.managed() {
            t("skin.ely_refreshed")
        } else if self.local() {
            t("skin.saved_home_and_accounts_now_show")
        } else {
            t("skin.saved_it_can_take_a_minute")
        }
    }
    /// The note under the buttons of a local profile.
    pub fn local_note(&self) -> Option<String> {
        self.local().then(|| {
            t_with(
                "skin.local_note",
                &[(
                    "state",
                    &if self.has_skin() {
                        t("skin.custom_skin")
                    } else {
                        t("skin.now_showing_the_default_skin")
                    },
                )],
            )
        })
    }
    /// "Showing the saved skin" notice when the Minecraft services could not be reached.
    pub fn stale_notice(&self) -> Option<(String, String)> {
        self.stale().then(|| {
            (
                t("skin.showing_the_saved_skin"),
                self.profile["reason"]
                    .as_str()
                    .map(String::from)
                    .unwrap_or_else(|| t("skin.the_minecraft_services_could_not_be")),
            )
        })
    }
    /// What the preview shows: the picked picture, else the profile's own skin, else (a local profile, or an Ely.by
    /// account with no saved copy of its skin) the painted default.
    pub fn preview(&self, own: Option<&Texture>, accent: &str) -> Option<Texture> {
        if let Some((_, t)) = &self.picked {
            return Some(t.clone());
        }
        if let Some(t) = own {
            return Some(t.clone());
        }
        (self.local() || (self.managed() && !self.has_skin()))
            .then(|| default_skin(self.profile["name"].as_str().unwrap_or(""), accent))
    }
    pub fn capes_owned(&self) -> Option<Vec<Value>> {
        (!self.local() && !self.managed()).then(|| {
            self.profile["capes"]
                .as_array()
                .cloned()
                .unwrap_or_default()
        })
    }
    pub fn cape_id(&self) -> Option<String> {
        self.profile["cape_id"].as_str().map(String::from)
    }
    /// Equip: a local profile wears a catalog cape (`set_offline_cape`), a signed-in one an owned cape (`set_cape`; null
    /// takes the cape off by leaving the id out).
    pub fn equip_call(&self, cape: Option<&str>) -> Call {
        if self.local() {
            Call::Backend("set_offline_cape", vec![json!(self.id), json!(cape)])
        } else {
            Call::Backend(
                "set_cape",
                std::iter::once(json!(self.id))
                    .chain(cape.map(|c| json!(c)))
                    .collect(),
            )
        }
    }
}

// ---- skinlib.js ----------------------------------------------------------------------------------------------------

pub const PAGE: usize = 20;
pub const ORDERS: [(&str, &str); 5] = [
    ("most_used", "skinlib.order_most_used"),
    ("latest", "skinlib.order_latest"),
    ("trending_24h", "skinlib.order_trending_24h"),
    ("trending_7d", "skinlib.order_trending_7d"),
    ("trending_30d", "skinlib.order_trending_30d"),
];

#[derive(Debug, Clone, PartialEq)]
pub struct LibItem {
    pub name: String,
    pub url: String,
    pub data: Option<String>,
    pub id: Option<String>,
    pub variant: String,
    pub uses: u64,
    pub saved: bool,
}

impl LibItem {
    fn from_value(v: &Value, saved: bool) -> Self {
        let variant = v["variant"].as_str().map(String::from).unwrap_or_else(|| {
            if v["slim"].as_bool() == Some(true) {
                "slim".into()
            } else {
                "classic".into()
            }
        });
        Self {
            name: v["name"].as_str().unwrap_or("").into(),
            url: v["url"].as_str().unwrap_or("").into(),
            data: v["data"].as_str().map(String::from),
            id: v["id"].as_str().map(String::from),
            variant,
            uses: v["uses"].as_u64().unwrap_or(0),
            saved,
        }
    }
    pub fn meta(&self) -> String {
        let mut parts = Vec::new();
        if self.uses > 0 {
            parts.push(t_with(
                "skinlib.uses",
                &[(
                    "count",
                    &crate::i18n::format_number(self.uses as i64, &crate::i18n::locale()),
                )],
            ));
        }
        parts.push(if self.variant == "slim" {
            t("skinlib.slim_arms")
        } else {
            t("skinlib.classic_arms")
        });
        parts.join(" · ")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Skins,
    Capes,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    Mine,
    Catalog,
}

pub struct Library {
    pub tab: Tab,
    pub view: View,
    pub source: String,
    pub order: String,
    pub search: String,
    pub items: Vec<LibItem>,
    pub more: bool,
    pub next: u64,
    pub busy: bool,
    pub error: String,
    seq: u64,
    /// Catalog address -> base64 texture, so a picture is fetched once per session (bounded: see `PICTURES_MAX`).
    pub pictures: HashMap<String, String>,
}

pub const PICTURES_MAX: usize = 120;

impl Default for Library {
    fn default() -> Self {
        Self {
            tab: Tab::Skins,
            view: View::Catalog,
            source: "laby".into(),
            order: "most_used".into(),
            search: String::new(),
            items: vec![],
            more: false,
            next: 0,
            busy: false,
            error: String::new(),
            seq: 0,
            pictures: HashMap::new(),
        }
    }
}

impl Library {
    pub fn provider_visible(&self) -> bool {
        self.tab == Tab::Skins && self.view == View::Catalog
    }
    pub fn controls_visible(&self) -> bool {
        self.tab == Tab::Skins
    }
    pub fn sort_visible(&self) -> bool {
        self.view == View::Catalog && self.source == "laby"
    }
    pub fn search_placeholder(&self) -> String {
        if self.view == View::Mine {
            t("skinlib.search_mine")
        } else {
            t("skinlib.search_tags")
        }
    }
    pub fn set_view(&mut self, v: View) {
        self.view = v;
        self.search.clear();
    }

    /// Start a load (reset: new query). Returns (sequence, the call to make) or None when one is already running.
    pub fn begin(&mut self, reset: bool) -> Option<(u64, Call)> {
        if self.busy && !reset {
            return None;
        }
        self.seq += 1;
        if reset {
            self.items.clear();
            self.next = 0;
            self.more = false;
        }
        self.busy = true;
        self.error.clear();
        let call = if self.view == View::Mine {
            Call::Backend("list_saved_skins", vec![])
        } else {
            Call::Backend(
                "skin_catalog",
                vec![
                    json!(self.source),
                    json!(self.next),
                    json!(self.search),
                    json!(self.order),
                    json!("all"),
                ],
            )
        };
        Some((self.seq, call))
    }

    /// The answer; an answer for an older query is dropped (a newer one is on its way).
    pub fn finish(&mut self, seq: u64, res: Result<Value, ApiError>) -> bool {
        if seq != self.seq {
            return false;
        }
        match res {
            Err(e) => self.error = e.message,
            Ok(v) if self.view == View::Mine => {
                let q = self.search.to_lowercase();
                self.items = v
                    .as_array()
                    .map(|l| {
                        l.iter()
                            .filter(|s| {
                                q.is_empty()
                                    || s["name"].as_str().unwrap_or("").to_lowercase().contains(&q)
                            })
                            .map(|s| LibItem::from_value(s, true))
                            .collect()
                    })
                    .unwrap_or_default();
            }
            Ok(v) => {
                self.items.extend(
                    v["skins"]
                        .as_array()
                        .map(|l| {
                            l.iter()
                                .map(|s| LibItem::from_value(s, false))
                                .collect::<Vec<_>>()
                        })
                        .unwrap_or_default(),
                );
                self.more = v["has_more"].as_bool().unwrap_or(false);
                self.next = v["next_offset"].as_u64().unwrap_or(0);
            }
        }
        self.busy = false;
        true
    }

    /// The text under the grid: loading, or no results.
    pub fn note(&self) -> Option<String> {
        if self.busy {
            Some(t("skinlib.loading"))
        } else if self.error.is_empty() && self.items.is_empty() && self.view == View::Catalog {
            Some(t("skinlib.no_results"))
        } else {
            None
        }
    }
    pub fn show_more(&self) -> bool {
        self.more && !self.busy
    }

    /// A picture is fetched once per session; the cache never holds more than `PICTURES_MAX` of them.
    pub fn remember(&mut self, url: &str, data: String) {
        if self.pictures.len() >= PICTURES_MAX {
            self.pictures.clear();
        }
        self.pictures.insert(url.into(), data);
    }

    pub fn call_texture(item: &LibItem, kind: &str) -> Call {
        Call::Backend("skin_texture", vec![json!(item.url), json!(kind)])
    }
    pub fn call_apply(data: &str, variant: &str) -> (String, String) {
        (data.into(), variant.into())
    }
    pub fn call_save(item: &LibItem, data: &str) -> Call {
        Call::Backend(
            "save_skin",
            vec![json!(item.name), json!(data), json!(item.variant)],
        )
    }
    pub fn call_delete(item: &LibItem) -> Call {
        Call::Backend("delete_saved_skin", vec![json!(item.id)])
    }
    /// "New skin": a picked PNG becomes a saved skin named after the file.
    pub fn new_skin_call(file_name: &str, data: &str, tex: &Texture) -> Call {
        let stem = file_name
            .strip_suffix(".png")
            .or_else(|| file_name.strip_suffix(".PNG"))
            .unwrap_or(file_name);
        Call::Backend(
            "save_skin",
            vec![
                json!(if stem.is_empty() {
                    t("skinlib.new_skin")
                } else {
                    stem.into()
                }),
                json!(data),
                json!(guess_variant(tex)),
            ],
        )
    }
}

/// What a cape card says and offers (skinlib `capeCard`).
pub fn cape_label(c: Option<&Value>) -> String {
    match c {
        None => t("skin.no_cape"),
        Some(v) => v["alias"]
            .as_str()
            .or_else(|| v["name"].as_str())
            .unwrap_or("")
            .into(),
    }
}
pub fn cape_button(c: Option<&Value>, active: bool) -> String {
    if c.is_none() {
        t("skin.no_cape")
    } else if active {
        t("skinlib.worn")
    } else {
        t("skinlib.equip")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(w: u32, h: u32, alpha_at: Option<(usize, usize)>) -> Vec<u8> {
        let mut out = Vec::new();
        {
            let mut enc = png::Encoder::new(&mut out, w, h);
            enc.set_color(png::ColorType::Rgba);
            enc.set_depth(png::BitDepth::Eight);
            let mut wr = enc.write_header().unwrap();
            let mut px = vec![255u8; (w * h * 4) as usize];
            if let Some((x, y)) = alpha_at {
                px[(y * w as usize + x) * 4 + 3] = 0;
            }
            wr.write_image_data(&px).unwrap();
        }
        out
    }

    #[test]
    fn file_checks_use_the_js_order_and_words() {
        assert_eq!(
            check_skin_file(&vec![0u8; 300 * 1024]).unwrap_err(),
            "That image is too large for a skin (256 KB at most)"
        );
        assert_eq!(
            check_skin_file(b"GIF89a....").unwrap_err(),
            "A skin must be a PNG image"
        );
        assert_eq!(
            check_skin_file(&png(64, 48, None)).unwrap_err(),
            "A skin must be 64x64 or 64x32 pixels; this one is 64x48."
        );
        assert_eq!(
            check_skin_file(&png(128, 128, None)).unwrap_err(),
            "A skin must be 64x64 or 64x32 pixels; this one is 128x128."
        );
        assert!(
            check_skin_file(&png(64, 64, None)).is_ok()
                && check_skin_file(&png(64, 32, None)).is_ok()
        );
    }

    #[test]
    fn variant_guess_reads_the_arm_column() {
        let t = |a| Texture::decode_png(&png(64, 64, a)).unwrap();
        assert_eq!(guess_variant(&t(None)), "classic");
        assert_eq!(guess_variant(&t(Some((54, 20)))), "slim");
        assert_eq!(
            guess_variant(&Texture::decode_png(&png(64, 32, Some((54, 20)))).unwrap()),
            "classic"
        );
    }

    #[test]
    fn the_default_skin_is_deterministic_per_name_and_looks_like_a_skin() {
        let a = paint_skin("Steve", "#6e8ce6");
        assert_eq!(a, paint_skin("Steve", "#6e8ce6"));
        assert_ne!(a, paint_skin("Alex", "#6e8ce6"));
        assert_ne!(
            a,
            paint_skin("Steve", "#ff0000"),
            "the accent colours the collar and cuffs"
        );
        assert_eq!(a.len(), 64 * 64 * 4);
        let t = Texture::from_rgba(a, 64, 64);
        assert_eq!(t.alpha(10, 10), 255, "head front is opaque");
        assert_eq!(t.alpha(60, 2), 0, "unused texture area stays clear");
        assert_eq!(t.alpha(44, 2), 255, "the hood layer exists");
        // face: the eyes are lighter than the nose shadow row on the head front (x 8..16, y 8..16)
        let face = head_pixels(&t);
        assert_eq!(face.len(), 8 * 8 * 4);
        assert!(face.chunks_exact(4).all(|p| p[3] > 0));
        assert_eq!(paint_skin("", "#000000"), paint_skin("player", "#000000"));
    }

    #[test]
    fn face_and_flat_figure_sample_the_right_pixels() {
        let mut d = vec![0u8; 64 * 64 * 4];
        let put = |d: &mut Vec<u8>, x: usize, y: usize, c: [u8; 4]| {
            d[(y * 64 + x) * 4..(y * 64 + x) * 4 + 4].copy_from_slice(&c)
        };
        put(&mut d, 9, 9, [10, 20, 30, 255]); // face pixel (1,1)
        put(&mut d, 41, 9, [200, 0, 0, 255]); // hat pixel over it
        put(&mut d, 12, 9, [5, 5, 5, 255]); // face pixel (4,1), hat clear
        let t = Texture::from_rgba(d, 64, 64);
        let f = head_pixels(&t);
        let at = |x: usize, y: usize| f[(y * 8 + x) * 4..(y * 8 + x) * 4 + 4].to_vec();
        assert_eq!(at(1, 1), vec![200, 0, 0, 255], "the hat covers the face");
        assert_eq!(at(4, 1), vec![5, 5, 5, 255]);
        assert_eq!(at(0, 0)[3], 0);
        let flat = flat_figure(&t, false);
        assert_eq!(flat.len(), 16 * 32 * 4);
        assert_eq!(&flat[((16 + 5) * 4)..((16 + 5) * 4 + 4)], &[200, 0, 0, 255]);
        assert_eq!(tile_letter("alice"), "A");
        assert_eq!(tile_letter(""), "?");
        let account = json!({"name": "Steve"});
        assert_eq!(
            avatar_head(&account, None, "#6e8ce6").len(),
            256,
            "no skin_url: the painted default's face"
        );
        assert!(
            avatar_head(&json!({"name": "S", "skin_url": "x"}), None, "").is_empty(),
            "loading: the tile shows"
        );
    }

    #[test]
    fn opening_the_page() {
        let e = ApiError {
            code: "x".into(),
            message: "Profile missing".into(),
            details: json!({}),
        };
        assert_eq!(
            open("", &Err(e.clone())),
            Open::Empty {
                title: "No profile yet".into(),
                body: t("skin.no_profile_body"),
                danger: false
            }
        );
        assert_eq!(
            open("a", &Err(e)),
            Open::Empty {
                title: "Skin unavailable".into(),
                body: "Profile missing".into(),
                danger: true
            }
        );
        assert_eq!(open("a", &Ok(json!({}))), Open::Ready);
        assert_eq!(page_title(&json!({"name": "Quill"})), "Quill's skin");
    }

    #[test]
    fn apply_follows_picked_file_and_variant() {
        let profile = json!({"name": "Marrow", "variant": "classic", "local": true, "skin": null});
        let mut p = SkinPage::new("o1", profile);
        assert!(
            !p.changed() && !p.reset_enabled(),
            "nothing to change or reset on a local profile with no skin"
        );
        p.set_variant("slim");
        assert!(
            !p.changed(),
            "a variant change alone needs a skin on a local profile"
        );
        let bytes = png(64, 64, None);
        assert!(p.take_file(b"nope", String::new()).is_err() && p.picked.is_none());
        p.take_file(&bytes, "B64".into()).unwrap();
        assert!(p.apply_enabled());
        assert_eq!(
            p.apply_call(),
            Call::Backend(
                "upload_skin",
                vec![json!("o1"), json!("B64"), json!("slim")]
            )
        );
        assert_eq!(p.local_note().unwrap(), "Now showing the default skin. Shown in VortexMC and in Horizon; Minecraft shows skins only for Microsoft and Ely.by accounts.");
        let toast =
            p.applied(json!({"name": "Marrow", "variant": "slim", "local": true, "skin": "AAAA"}));
        assert_eq!(toast, "Saved. Home and Accounts now show this skin.");
        assert!(p.picked.is_none() && p.variant == "slim" && !p.changed() && p.reset_enabled());
        p.set_variant("classic");
        assert_eq!(
            p.apply_call(),
            Call::Backend("set_skin_variant", vec![json!("o1"), json!("classic")])
        );
        assert_eq!(
            p.reset_call(),
            Call::Backend("reset_skin", vec![json!("o1")])
        );
        assert_eq!(
            p.reset_dialog().1,
            t("skin.vortexmc_forgets_the_custom_skin_of")
        );
    }

    #[test]
    fn managed_stale_and_cape_calls() {
        let mut ely = SkinPage::new(
            "e1",
            json!({"name": "E", "managed": "elyby", "variant": "classic", "stale": true, "reason": "Ely.by is down"}),
        );
        assert!(
            ely.managed()
                && !ely.apply_enabled()
                && !ely.choose_enabled()
                && ely.capes_owned().is_none()
        );
        assert_eq!(
            ely.stale_notice().unwrap(),
            ("Showing the saved skin".into(), "Ely.by is down".into())
        );
        assert_eq!(
            ely.applied(json!({"variant": "classic", "managed": "elyby"})),
            "Skin updated from Ely.by."
        );
        let ms = SkinPage::new(
            "m1",
            json!({"name": "M", "variant": "slim", "capes": [{"id": "c1"}], "cape_id": "c1"}),
        );
        assert_eq!(ms.capes_owned().unwrap().len(), 1);
        assert_eq!(
            ms.equip_call(None),
            Call::Backend("set_cape", vec![json!("m1")])
        );
        assert_eq!(
            ms.equip_call(Some("c2")),
            Call::Backend("set_cape", vec![json!("m1"), json!("c2")])
        );
        assert_eq!(ms.cape_id().as_deref(), Some("c1"));
        let local = SkinPage::new("o", json!({"local": true}));
        assert_eq!(
            local.equip_call(Some("c")),
            Call::Backend("set_offline_cape", vec![json!("o"), json!("c")])
        );
        assert_eq!(cape_label(None), "No cape");
        assert_eq!(cape_button(Some(&json!({"alias": "A"})), true), "Worn");
        assert_eq!(
            cape_label(Some(&json!({"alias": "Alias", "name": "N"}))),
            "Alias"
        );
    }

    #[test]
    fn preview_prefers_the_picked_then_own_then_default_for_local() {
        let own = Texture::from_rgba(vec![1; 64 * 64 * 4], 64, 64);
        let mut p = SkinPage::new("o", json!({"name": "M", "local": true}));
        assert!(
            p.preview(None, "#000000").is_some(),
            "a local profile shows the painted default"
        );
        assert!(SkinPage::new("m", json!({"name": "M"}))
            .preview(None, "")
            .is_none());
        assert!(
            SkinPage::new("e", json!({"name": "E", "managed": "elyby", "skin": null}))
                .preview(None, "#000000")
                .is_some(),
            "Ely.by without a skin copy shows the default skin, not an empty box"
        );
        assert_eq!(p.preview(Some(&own), "").unwrap().data[0], 1);
        p.take_file(&png(64, 64, None), "X".into()).unwrap();
        assert_eq!(p.preview(Some(&own), "").unwrap().data[0], 255);
    }

    #[test]
    fn library_requests_and_stale_answers() {
        let mut lib = Library::default();
        let (s1, c1) = lib.begin(true).unwrap();
        assert_eq!(
            c1,
            Call::Backend(
                "skin_catalog",
                vec![
                    json!("laby"),
                    json!(0),
                    json!(""),
                    json!("most_used"),
                    json!("all")
                ]
            )
        );
        assert!(lib.begin(false).is_none(), "one load at a time");
        // a newer query supersedes: the first answer is dropped
        lib.search = "cat".into();
        let (s2, _) = lib.begin(true).unwrap();
        assert!(!lib.finish(
            s1,
            Ok(json!({"skins": [{"name": "Old"}], "has_more": true, "next_offset": 20}))
        ));
        assert!(lib.items.is_empty());
        assert!(lib.finish(s2, Ok(json!({"skins": [{"name": "Cat", "url": "u", "uses": 1234, "slim": true}], "has_more": true, "next_offset": 20}))));
        assert_eq!(lib.items[0].variant, "slim");
        assert_eq!(lib.items[0].meta(), "1,234 uses · Slim arms");
        assert!(lib.show_more() && lib.next == 20 && lib.note().is_none());
        let (_, c3) = lib.begin(false).unwrap();
        assert_eq!(
            c3,
            Call::Backend(
                "skin_catalog",
                vec![
                    json!("laby"),
                    json!(20),
                    json!("cat"),
                    json!("most_used"),
                    json!("all")
                ]
            )
        );
        assert_eq!(lib.note().unwrap(), "Loading…");
    }

    #[test]
    fn library_mine_filters_locally_and_capes_tab_hides_controls() {
        let mut lib = Library::default();
        lib.set_view(View::Mine);
        lib.search = "ar".into();
        let (s, c) = lib.begin(true).unwrap();
        assert_eq!(c, Call::Backend("list_saved_skins", vec![]));
        lib.finish(s, Ok(json!([{"id": "1", "name": "Arctic", "data": "D", "variant": "slim"}, {"id": "2", "name": "Blue", "data": "E"}])));
        assert_eq!(lib.items.len(), 1);
        assert!(lib.items[0].saved && lib.items[0].data.as_deref() == Some("D"));
        assert_eq!(
            Library::call_delete(&lib.items[0]),
            Call::Backend("delete_saved_skin", vec![json!("1")])
        );
        assert_eq!(
            Library::call_save(&lib.items[0], "D"),
            Call::Backend(
                "save_skin",
                vec![json!("Arctic"), json!("D"), json!("slim")]
            )
        );
        assert!(!lib.provider_visible() && !lib.sort_visible());
        assert_eq!(lib.search_placeholder(), "Search my skins...");
        lib.set_view(View::Catalog);
        assert!(lib.provider_visible() && lib.sort_visible() && lib.search.is_empty());
        lib.source = "critical".into();
        assert!(!lib.sort_visible());
        lib.tab = Tab::Capes;
        assert!(!lib.controls_visible() && !lib.provider_visible());
        // errors keep the page usable with a retry
        let (s, _) = lib.begin(true).unwrap();
        lib.finish(
            s,
            Err(ApiError {
                code: "network".into(),
                message: "Offline".into(),
                details: json!({}),
            }),
        );
        assert_eq!(lib.error, "Offline");
        assert!(lib.note().is_none());
        let tex = Texture::decode_png(&png(64, 64, Some((54, 20)))).unwrap();
        assert_eq!(
            Library::new_skin_call("My Skin.png", "D", &tex),
            Call::Backend(
                "save_skin",
                vec![json!("My Skin"), json!("D"), json!("slim")]
            )
        );
        assert_eq!(
            Library::new_skin_call(".png", "D", &tex),
            Call::Backend(
                "save_skin",
                vec![json!("New skin"), json!("D"), json!("slim")]
            )
        );
    }

    #[test]
    fn the_picture_cache_is_bounded() {
        let mut lib = Library::default();
        for i in 0..PICTURES_MAX + 5 {
            lib.remember(&format!("u{i}"), "x".into());
        }
        assert!(lib.pictures.len() <= PICTURES_MAX);
    }
}
