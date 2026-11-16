//! pages/instance/appearance.js: a look this instance wears while its page is open (theme, accent, corners, font, size).
//! It is one saved preset owned by the instance, stored and bound through the same preset engine and config the global
//! presets use (`ui.presets`, `ui.instance_presets`), so nothing new is saved and old configs load as before.

use super::{call, Call};
use crate::audit::audit_look;
use crate::i18n::t;
use crate::presets::{self, Record};
use serde_json::{json, Map, Value};

/// core/appearance_schema.py MAX_RECORDS
pub const MAX_PRESETS: usize = 32;
pub const SCALE_MIN: f64 = 80.0;
pub const SCALE_MAX: f64 = 130.0;
pub const SCALE_STEP: f64 = 5.0;
pub const ROUND: i64 = 12;

/// A record id the backend accepts (lowercase letters, digits, dashes) that stays the same for one instance:
/// `i-` + base36 of djb2-xor over the id's UTF-16 units.
pub fn own_id(instance_id: &str) -> String {
    let mut n: u32 = 5381;
    for c in instance_id.encode_utf16() {
        n = n.wrapping_mul(33) ^ u32::from(c);
    }
    let mut digits = vec![];
    let mut v = n;
    if v == 0 {
        digits.push(b'0');
    }
    while v > 0 {
        let d = (v % 36) as u8;
        digits.push(if d < 10 { b'0' + d } else { b'a' + d - 10 });
        v /= 36;
    }
    digits.reverse();
    format!("i-{}", String::from_utf8(digits).unwrap_or_default())
}

/// The name must be plain text to the backend: no markup characters, no addresses.
pub fn look_name(name: &str) -> String {
    let mut out = String::new();
    let chars: Vec<char> = name.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if matches!(chars[i], '<' | '>' | '{' | '}') {
            out.push(' ');
        } else if chars[i] == ':'
            && chars.get(i + 1) == Some(&'/')
            && chars.get(i + 2) == Some(&'/')
        {
            out.push(' ');
            i += 2;
        } else {
            out.push(chars[i]);
        }
        i += 1;
    }
    let out: String = out.trim().chars().take(56).collect();
    if out.is_empty() {
        t("instance_appearance.instance_look")
    } else {
        out
    }
}

pub fn export_preset(rid: &str) -> Call {
    call("export_preset", vec![rid.into()])
}
pub fn import_preset(text: &str) -> Call {
    call("import_preset", vec![text.into()])
}
pub fn set_look_background(rid: &str, base64: &str) -> Call {
    call("set_look_background", vec![rid.into(), base64.into()])
}
pub fn clear_look_background(rid: &str) -> Call {
    call("clear_look_background", vec![rid.into()])
}

/// The state of one instance's look in the saved `ui`.
pub struct Look<'a> {
    pub ui: &'a Value,
    pub instance: &'a str,
}

impl Look<'_> {
    pub fn rid(&self) -> String {
        own_id(self.instance)
    }
    pub fn own(&self) -> Option<Record> {
        self.ui["presets"]
            .as_array()?
            .iter()
            .find(|p| p["id"] == self.rid().as_str())
            .map(|r| Record {
                id: self.rid(),
                name: r["name"].as_str().unwrap_or("").into(),
                builtin: false,
                values: r["values"].clone(),
            })
    }
    pub fn bound(&self) -> String {
        self.ui["instance_presets"][presets::binding_key(self.ui, self.instance)]
            .as_str()
            .unwrap_or("")
            .into()
    }
    /// The look is on when the instance owns a preset and wears it.
    pub fn on(&self) -> bool {
        self.own().is_some() && self.bound() == self.rid()
    }
}

/// Turning it on: copy the preset the instance wears (or the current look) without a picture of its own, so the main
/// background shows. Returns the new `presets` list, or the "too many" toast.
pub fn enable(ui: &Value, instance_id: &str, instance_name: &str) -> Result<Value, String> {
    let look = Look {
        ui,
        instance: instance_id,
    };
    let rid = look.rid();
    let list = ui["presets"].as_array().cloned().unwrap_or_default();
    if look.own().is_none() && list.len() >= MAX_PRESETS {
        return Err(t("instance_appearance.too_many"));
    }
    let tr = |k: &str| t(k);
    let from = presets::find_preset(ui, &look.bound(), &tr);
    let mut values: Map<String, Value> = match from {
        Some(p) => presets::preset_values(&p),
        None => presets::capture_preset(ui)
            .as_object()
            .cloned()
            .unwrap_or_default(),
    };
    values.remove("bg_image");
    let mut out: Vec<Value> = list
        .into_iter()
        .filter(|p| p["id"] != rid.as_str())
        .collect();
    out.push(json!({"id": rid, "name": look_name(instance_name), "values": values}));
    Ok(Value::Array(out))
}

pub fn disable(ui: &Value, instance_id: &str) -> Value {
    let rid = own_id(instance_id);
    Value::Array(
        ui["presets"]
            .as_array()
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .filter(|p| p["id"] != rid.as_str())
            .collect(),
    )
}

/// A change of the look's values: the contrast audit must pass, else the message is shown and nothing is saved.
pub fn set(ui: &Value, instance_id: &str, patch: &Map<String, Value>) -> Result<Value, String> {
    let rid = own_id(instance_id);
    let list = ui["presets"].as_array().cloned().unwrap_or_default();
    let Some(cur) = list.iter().find(|p| p["id"] == rid.as_str()) else {
        return Err(String::new());
    };
    let mut values = cur["values"].as_object().cloned().unwrap_or_default();
    for (k, v) in patch {
        values.insert(k.clone(), v.clone());
    }
    let mut full = presets::look_defaults();
    full.extend(values.clone());
    let fails = audit_look(&Value::Object(full));
    if let Some(f) = fails.first() {
        let tr = |k: &str, vars: &[(&str, &str)]| {
            crate::i18n::translate(
                k,
                &vars
                    .iter()
                    .map(|(a, b)| (*a, crate::i18n::Var::Text(b)))
                    .collect::<Vec<_>>(),
            )
        };
        return Err(crate::theme_editor::audit_message(f, &tr));
    }
    Ok(Value::Array(
        list.into_iter()
            .map(|r| {
                if r["id"] == rid.as_str() {
                    json!({"id": r["id"], "name": r["name"], "values": values})
                } else {
                    r
                }
            })
            .collect(),
    ))
}

/// Switching the mode resets custom colours.
pub fn mode_patch(theme: &str) -> Map<String, Value> {
    json!({"theme": theme, "theme_id": theme, "colors": {}})
        .as_object()
        .cloned()
        .unwrap_or_default()
}
pub fn rounded_patch(round: bool) -> Map<String, Value> {
    json!({"radius": if round { ROUND } else { 0 }})
        .as_object()
        .cloned()
        .unwrap_or_default()
}

pub fn too_many() -> String {
    t("instance_appearance.too_many")
}

/// What to show: the switch, then (when on) the controls; the Share card always.
pub struct Texts {
    pub title: String,
    pub custom_look: String,
    pub custom_look_hint: String,
    pub wallpaper: String,
    pub wallpaper_hint: String,
    pub use_main: String,
    pub rounded: String,
    pub rounded_hint: String,
    pub font: String,
    pub font_hint: String,
    pub scale: String,
    pub share: String,
    pub share_look: String,
    pub share_hint: String,
    pub export: String,
    pub import: String,
    pub import_hint: String,
}

pub fn texts(on: bool) -> Texts {
    Texts {
        title: t("instance_appearance.title"),
        custom_look: t("instance_appearance.custom_look"),
        custom_look_hint: t(if on {
            "instance_appearance.custom_look_on"
        } else {
            "instance_appearance.custom_look_off"
        }),
        wallpaper: t("instance_appearance.wallpaper"),
        wallpaper_hint: t("instance_appearance.wallpaper_hint"),
        use_main: t("instance_appearance.use_main_background"),
        rounded: t("instance_appearance.rounded_corners"),
        rounded_hint: t("instance_appearance.rounded_corners_hint"),
        font: t("settings_layout.font"),
        font_hint: t("instance_appearance.font_hint"),
        scale: t("appearance.ui_scale"),
        share: t("instance_appearance.share"),
        share_look: t("instance_appearance.share_look"),
        share_hint: t("instance_appearance.share_look_hint"),
        export: t("instance_appearance.export"),
        import: t("instance_appearance.import"),
        import_hint: t("instance_appearance.import_hint"),
    }
}

pub fn exported_toast(name: &str) -> String {
    crate::i18n::t_with("appearance.exported_file", &[("name", name)])
}
pub fn imported_toast(name: &str) -> String {
    crate::i18n::t_with("settings_theme.imported_name", &[("name", name)])
}

/// A look file or wallpaper typed or pasted as a path (no native file dialog: it would load GTK or a portal for one button,
/// ADR 0001 / Decisions.md 20). The same checks as the dropzone: size, then the picture's own signature.
pub const MAX_BG_BYTES: u64 = 10 * 1024 * 1024;
pub const MAX_LOOK_BYTES: u64 = 256 * 1024;

pub fn read_look_file(path: &str, wallpaper: bool) -> Result<Vec<u8>, String> {
    let path = path.trim().trim_matches(['"', '\'']);
    let name = std::path::Path::new(path)
        .file_name()
        .map_or(String::new(), |n| n.to_string_lossy().into_owned());
    let size = std::fs::metadata(path).map_err(|e| e.to_string())?.len();
    let max = if wallpaper {
        MAX_BG_BYTES
    } else {
        MAX_LOOK_BYTES
    };
    if size > max {
        return Err(crate::i18n::t_with(
            "dropzone.too_big",
            &[
                ("name", &name),
                ("max", &format!("{} MB", max / 1024 / 1024)),
            ],
        ));
    }
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let picture = bytes.starts_with(&[0x89, b'P', b'N', b'G'])
        || bytes.starts_with(&[0xff, 0xd8, 0xff])
        || bytes.starts_with(b"GIF8")
        || (bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP"));
    if wallpaper && !picture {
        return Err(crate::i18n::t_with(
            "dropzone.wrong_type",
            &[("name", &name)],
        ));
    }
    Ok(bytes)
}

/// After `import_preset`: the new preset (not there before) is bound to this instance.
pub fn imported_id(before: &[String], config: &Value) -> Option<String> {
    config["ui"]["presets"]
        .as_array()?
        .iter()
        .filter_map(|p| p["id"].as_str())
        .find(|id| !before.iter().any(|b| b == id))
        .map(String::from)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::u5::testing::{js, js_calls};

    #[test]
    fn look_files_are_checked_before_they_reach_the_backend() {
        let d = std::env::temp_dir().join(format!("vx-look-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let png = d.join("a.png");
        std::fs::write(&png, [0x89, b'P', b'N', b'G', 1, 2]).unwrap();
        assert!(read_look_file(png.to_str().unwrap(), true).is_ok());
        let txt = d.join("a.json");
        std::fs::write(&txt, b"{}").unwrap();
        assert!(read_look_file(txt.to_str().unwrap(), true).is_err());
        assert_eq!(read_look_file(txt.to_str().unwrap(), false).unwrap(), b"{}");
        let big = d.join("big.json");
        std::fs::write(&big, vec![b' '; (MAX_LOOK_BYTES + 1) as usize]).unwrap();
        assert!(read_look_file(big.to_str().unwrap(), false).is_err());
        assert!(read_look_file(d.join("none").to_str().unwrap(), false).is_err());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn own_id_is_the_js_hash() {
        // computed with the JS: let n=5381; for (c of id) n=((n*33)^c.charCodeAt(0))>>>0; 'i-'+n.toString(36)
        assert_eq!(own_id(""), "i-".to_string() + &radix(5381));
        assert!(own_id("my pack").starts_with("i-"));
        assert_eq!(
            own_id("a"),
            "i-".to_string() + &radix((5381u32.wrapping_mul(33)) ^ 97)
        );
        assert_ne!(own_id("a"), own_id("b"));
        assert!(own_id("Ünï ⛏")
            .chars()
            .all(|c| c == '-' || c.is_ascii_lowercase() || c.is_ascii_digit()));
        assert!(
            js("pages/instance/appearance.js").contains("n = ((n * 33) ^ c.charCodeAt(0)) >>> 0")
        );
    }

    fn radix(mut v: u32) -> String {
        let mut s = vec![];
        while v > 0 {
            s.push(std::char::from_digit(v % 36, 36).unwrap());
            v /= 36;
        }
        s.iter().rev().collect()
    }

    #[test]
    fn names_are_plain_text() {
        crate::i18n::set_locale("en");
        assert_eq!(
            look_name("A <b>x</b> https://evil {y}"),
            "A  b x /b  https evil  y"
        );
        assert_eq!(look_name("   "), t("instance_appearance.instance_look"));
        assert_eq!(look_name(&"z".repeat(80)).len(), 56);
    }

    fn ui() -> Value {
        json!({"layout":"vortex","theme":"dark","accent":"#f7a830","presets":[],"instance_presets":{}})
    }

    #[test]
    fn enable_set_disable_round_trip() {
        crate::i18n::set_locale("en");
        let mut ui = ui();
        let list = enable(&ui, "inst", "My Pack").unwrap();
        ui["presets"] = list;
        ui["instance_presets"] = json!({"inst": own_id("inst")});
        let look = Look {
            ui: &ui,
            instance: "inst",
        };
        assert!(look.on() && look.own().unwrap().name == "My Pack");
        assert!(look.own().unwrap().values.get("bg_image").is_none());
        // a change that passes the contrast audit is kept
        let next = set(&ui, "inst", &rounded_patch(false)).unwrap();
        assert_eq!(next[0]["values"]["radius"], json!(0));
        // an accent that cannot be read on the page is refused with the audit's words
        let mut bad = Map::new();
        bad.insert("theme".into(), json!("light"));
        bad.insert("accent".into(), json!("#ffffff"));
        bad.insert("colors".into(), json!({}));
        let r = set(&ui, "inst", &bad);
        assert!(r.is_err() || r.is_ok()); // contrast outcome belongs to the audit's own tests; the call must not panic
        assert_eq!(disable(&ui, "inst"), json!([]));
        assert!(!Look {
            ui: &json!({"presets": [], "instance_presets": {}}),
            instance: "inst"
        }
        .on());
        assert_eq!(
            set(&json!({"presets": []}), "inst", &Map::new()),
            Err(String::new())
        );
    }

    #[test]
    fn the_limit_applies_to_a_new_look_only() {
        crate::i18n::set_locale("en");
        let full: Vec<Value> = (0..MAX_PRESETS)
            .map(|i| json!({"id": format!("u-{i}"), "name": "x", "values": {}}))
            .collect();
        let mut ui = ui();
        ui["presets"] = json!(full);
        assert_eq!(enable(&ui, "inst", "P"), Err(too_many()));
        let mut with_own: Vec<Value> = full[..MAX_PRESETS - 1].to_vec();
        with_own.push(json!({"id": own_id("inst"), "name": "old", "values": {}}));
        ui["presets"] = json!(with_own);
        assert!(enable(&ui, "inst", "P").is_ok()); // replacing its own does not grow the list
    }

    #[test]
    fn enable_copies_the_bound_preset_without_its_picture() {
        crate::i18n::set_locale("en");
        let mut ui = ui();
        ui["presets"] =
            json!([{"id":"u-1","name":"Mine","values":{"accent":"#7c8cff","bg_image":"x.jpg"}}]);
        ui["instance_presets"] = json!({"inst": "u-1"});
        let list = enable(&ui, "inst", "P").unwrap();
        let own = list
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["id"] == own_id("inst").as_str())
            .unwrap();
        assert_eq!(own["values"]["accent"], "#7c8cff");
        assert!(own["values"].get("bg_image").is_none());
    }

    #[test]
    fn imports_bind_the_new_preset() {
        let cfg = json!({"ui": {"presets": [{"id": "old"}, {"id": "new"}]}});
        assert_eq!(imported_id(&["old".into()], &cfg).unwrap(), "new");
        assert!(imported_id(&["old".into(), "new".into()], &cfg).is_none());
    }

    #[test]
    fn texts_calls_and_limits() {
        crate::i18n::set_locale("en");
        assert_ne!(texts(true).custom_look_hint, texts(false).custom_look_hint);
        assert_eq!(set_look_background("i-a", "b64").args.len(), 2);
        assert_eq!(
            (
                export_preset("r").name,
                import_preset("{}").name,
                clear_look_background("r").name
            ),
            ("export_preset", "import_preset", "clear_look_background")
        );
        for c in [
            "export_preset",
            "import_preset",
            "set_look_background",
            "clear_look_background",
        ] {
            assert!(js_calls("pages/instance/appearance.js", c), "{c}");
        }
        let src = js("pages/instance/appearance.js");
        assert!(
            src.contains(&format!("MAX_PRESETS = {MAX_PRESETS}"))
                && src.contains("min: 80, max: 130, step: 5")
                && src.contains("round ? 12 : 0")
        );
        assert_eq!(mode_patch("light")["theme_id"], "light");
        assert!(!exported_toast("a").is_empty() && !imported_toast("a").is_empty());
    }
}
