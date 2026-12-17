//! auto_tint.js + hero/accent.js + the accent part of hero/scene.js: the hue of the look follows the skin, the
//! background picture or the instance on screen. It is a session layer over the saved look (`Layers` in presets.rs),
//! so the saved hue comes back when the source goes away. Sources are local images only; decoding is the host's job
//! (`accent_from_pixels` takes RGBA bytes, 32x18 is enough).

use crate::colorcore as cc;
use serde_json::{json, Map, Value};

/// A source with no strength set would otherwise change nothing.
pub const MIN_STRENGTH: f64 = 30.0;
const BUCKETS: usize = 12;

fn round(v: f64) -> f64 {
    (v + 0.5).floor()
}

pub fn rgb_to_hsl([r, g, b]: [f64; 3]) -> (f64, f64, f64) {
    let (r, g, b) = (r / 255.0, g / 255.0, b / 255.0);
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let (l, d) = ((max + min) / 2.0, max - min);
    if d == 0.0 {
        return (0.0, 0.0, l);
    }
    let s = d / (1.0 - (2.0 * l - 1.0).abs());
    let hue = if max == r {
        ((g - b) / d) % 6.0
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    ((hue * 60.0 + 360.0) % 360.0, s, l)
}

pub fn hsl_to_rgb(hue: f64, s: f64, l: f64) -> [f64; 3] {
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let x = c * (1.0 - ((hue / 60.0) % 2.0 - 1.0).abs());
    let m = l - c / 2.0;
    let (r, g, b) = if hue < 60.0 {
        (c, x, 0.0)
    } else if hue < 120.0 {
        (x, c, 0.0)
    } else if hue < 180.0 {
        (0.0, c, x)
    } else if hue < 240.0 {
        (0.0, x, c)
    } else if hue < 300.0 {
        (x, 0.0, c)
    } else {
        (c, 0.0, x)
    };
    [r, g, b].map(|v| round((v + m) * 255.0))
}

/// Whatever colour comes in becomes an accent that reads on the dark scene: coloured, never muddy, never too light.
pub fn normalize_accent(rgb: [f64; 3]) -> String {
    let (hue, s, l) = rgb_to_hsl(rgb);
    cc::rgb_to_hex(hsl_to_rgb(hue, s.clamp(0.5, 0.9), l.clamp(0.58, 0.68)))
}

/// The accent a picture suggests: the most colourful hue family in it, averaged, then made readable. `rgba` is RGBA
/// bytes. None when the picture has no real colour.
pub fn accent_from_pixels(rgba: &[u8]) -> Option<String> {
    let mut sum = [[0.0f64; 4]; BUCKETS];
    let mut seen = 0u64;
    for p in rgba.chunks_exact(4) {
        if p[3] < 128 {
            continue;
        }
        seen += 1;
        let rgb = [p[0] as f64, p[1] as f64, p[2] as f64];
        let (hue, _, l) = rgb_to_hsl(rgb);
        let max = rgb[0].max(rgb[1]).max(rgb[2]) / 255.0;
        let min = rgb[0].min(rgb[1]).min(rgb[2]) / 255.0;
        let sat = if max == 0.0 { 0.0 } else { (max - min) / max };
        if sat < 0.25 || max < 0.2 || l > 0.92 {
            continue;
        }
        let w = sat * max;
        let b = &mut sum[((hue / (360.0 / BUCKETS as f64)).floor() as usize) % BUCKETS];
        b[0] += w;
        for c in 0..3 {
            b[c + 1] += rgb[c] * w;
        }
    }
    if seen == 0 {
        return None;
    }
    let best = sum
        .iter()
        .fold(sum[0], |a, b| if b[0] > a[0] { *b } else { a });
    if best[0] < seen as f64 * 0.02 {
        return None;
    }
    Some(normalize_accent(
        [1, 2, 3].map(|i| round(best[i] / best[0])),
    ))
}

fn hash(text: &str) -> u32 {
    crate::icons::hash(text)
}

fn loader_hue(key: &str) -> f64 {
    match key {
        "vanilla" => 138.0,
        "fabric" => 32.0,
        "quilt" => 285.0,
        "forge" => 14.0,
        "neoforge" => 24.0,
        _ => 204.0, // horizon
    }
}

/// `sceneFor(instance).accent`: the loader's hue, a little different per instance.
pub fn instance_accent(instance: &Value) -> String {
    let loader = instance["loader"].as_str().unwrap_or("");
    let key = if instance["type"] == "horizon" {
        "horizon"
    } else if ["vanilla", "fabric", "quilt", "forge", "neoforge"].contains(&loader) {
        loader
    } else {
        "vanilla"
    };
    let seed_text = instance["id"]
        .as_str()
        .or_else(|| instance["name"].as_str())
        .unwrap_or("");
    let seed = hash(seed_text) as f64;
    let hue = (loader_hue(key) + (seed % 25.0) - 12.0 + 360.0) % 360.0;
    normalize_accent(hsl_to_rgb(hue, 0.7, 0.62))
}

fn hue_of(hex: Option<String>) -> Option<f64> {
    hex.map(|h| round(cc::to_oklch(&h).2))
}

/// What the picture, the skin or the instance gave: `(background accent, skin accent, instance accent)`, each already
/// resolved by the host. `refresh_auto_tint` picks the one `ui.tint_auto` names.
#[derive(Clone, Debug, Default)]
pub struct Sources {
    pub backdrop: Option<String>,
    pub skin: Option<String>,
    pub instance: Option<String>,
}

/// The `auto-tint` layer for `ui`: `Some({tint_hue, tint_strength})` or None when it is off or has no source.
pub fn refresh_auto_tint(ui: &Value, src: &Sources) -> Option<Map<String, Value>> {
    let pick = match ui["tint_auto"].as_str().unwrap_or("off") {
        "backdrop" if ui["bg_image"].as_str().is_some_and(|s| !s.is_empty()) => &src.backdrop,
        "skin" => &src.skin,
        "instance" => &src.instance,
        _ => return None,
    };
    let hue = hue_of(pick.clone())?;
    let strength = ui["tint_strength"]
        .as_f64()
        .unwrap_or(0.0)
        .max(MIN_STRENGTH);
    let mut m = Map::new();
    m.insert("tint_hue".into(), json!(hue as i64));
    m.insert("tint_strength".into(), json!(strength as i64));
    Some(m)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> Value {
        serde_json::from_str(include_str!("../../vx-ui/tests/fixtures/tint_vectors.json")).unwrap()
    }

    #[test]
    fn picture_accents_match_the_js() {
        for s in fixture()["sets"].as_array().unwrap() {
            let data: Vec<u8> = s["data"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_u64().unwrap() as u8)
                .collect();
            let want = s["accent"].as_str().map(String::from);
            assert_eq!(accent_from_pixels(&data), want, "{}", s["name"]);
        }
    }

    #[test]
    fn normalising_and_instance_accents_match_the_js() {
        let f = fixture();
        for n in f["norm"].as_array().unwrap() {
            let rgb = [0, 1, 2].map(|i| n[0][i].as_f64().unwrap());
            assert_eq!(normalize_accent(rgb), n[1].as_str().unwrap());
        }
        for i in f["instances"].as_array().unwrap() {
            assert_eq!(
                instance_accent(&i["i"]),
                i["scene"]["accent"].as_str().unwrap(),
                "{}",
                i["i"]
            );
        }
    }

    #[test]
    fn the_layer_follows_the_chosen_source_only() {
        let src = Sources {
            backdrop: Some("#3ec9c1".into()),
            skin: Some("#ff0000".into()),
            instance: None,
        };
        let off = json!({"tint_auto": "off", "tint_strength": 10});
        assert!(refresh_auto_tint(&off, &src).is_none());
        let skin =
            refresh_auto_tint(&json!({"tint_auto": "skin", "tint_strength": 10}), &src).unwrap();
        assert_eq!(
            (skin["tint_hue"].clone(), skin["tint_strength"].clone()),
            (json!(29), json!(30))
        );
        let strong =
            refresh_auto_tint(&json!({"tint_auto": "skin", "tint_strength": 55}), &src).unwrap();
        assert_eq!(strong["tint_strength"], 55);
        assert!(
            refresh_auto_tint(&json!({"tint_auto": "instance"}), &src).is_none(),
            "no source, no layer"
        );
        assert!(
            refresh_auto_tint(&json!({"tint_auto": "backdrop", "bg_image": ""}), &src).is_none(),
            "no picture chosen"
        );
        assert!(refresh_auto_tint(
            &json!({"tint_auto": "backdrop", "bg_image": "0123456789abcdef.png"}),
            &src
        )
        .is_some());
    }
}
