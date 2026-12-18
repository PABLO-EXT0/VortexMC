//! Phase U7: Settings (every section), the Design gallery, the Security centre, Updates, the data folder.
//! Headless view models and bridge-call plans (tests ported from the JS behaviour); the Slint drawing is
//! `ui/settings.slint` and the glue `pages_u7`. A page is a list of `Fld` (the same shape as U5's `IField`); an event on
//! a field answers with `Act`s that the glue runs (commit a look, `set_config`, a bridge call, a dialog, a link).

pub mod datafolder;
pub mod design;
pub mod health;
pub mod lab;
pub mod prismset;
pub mod sections;
pub mod security;
pub mod settings;
pub mod updates;

pub use crate::kit::calls::Call;
use serde_json::{Map, Value};
use std::sync::Arc;

pub(crate) fn call(name: &'static str, args: Vec<Value>) -> Call {
    Call { name, args }
}
pub(crate) fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(Value::as_str).unwrap_or("")
}
pub(crate) fn b(v: &Value, k: &str) -> bool {
    v.get(k).and_then(Value::as_bool).unwrap_or(false)
}
pub(crate) fn n(v: &Value, k: &str) -> f64 {
    v.get(k).and_then(Value::as_f64).unwrap_or(0.0)
}
pub(crate) fn tr(key: &str) -> String {
    crate::i18n::t(key)
}
pub(crate) fn tw(key: &str, vars: &[(&str, &str)]) -> String {
    crate::i18n::t_with(key, vars)
}

/// One row of a sheet: what U5's `IField` draws. `kind`: text | number | switch | choice | slider | button | note | head |
/// banner | swatches | radio. `ids` are the values behind a choice's `options` (labels).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Fld {
    pub key: String,
    pub kind: &'static str,
    pub label: String,
    pub hint: String,
    pub text: String,
    pub placeholder: String,
    pub on: bool,
    pub value: f32,
    pub options: Vec<String>,
    pub ids: Vec<String>,
    pub current: i32,
    pub enabled: bool,
    pub error: String,
    pub danger: bool,
    pub primary: bool,
    pub icon: String,
    pub swatch: Vec<String>,
    /// Per button of an `actions` row: enabled.
    pub flags: Vec<bool>,
    /// Per button of an `actions` row: an icon (the label then only names it for screen readers).
    pub icons: Vec<String>,
    /// Per option of a `cards` row: its description.
    pub descs: Vec<String>,
    pub min: f64,
    pub max: f64,
    pub step: f64,
}

impl Fld {
    fn new(kind: &'static str, key: &str, label: &str) -> Self {
        Fld {
            kind,
            key: key.into(),
            label: label.into(),
            enabled: true,
            ..Default::default()
        }
    }
    /// A card title.
    pub fn head(label: &str) -> Self {
        Self::new("head", "", label)
    }
    /// A fact: a quiet name and its value in the mono face.
    pub fn kv(key: &str, label: &str, value: &str) -> Self {
        let mut f = Self::new("kv", key, label);
        f.text = value.into();
        f
    }
    /// A design token: its name, the value, a colour chip when the value starts with a hex colour.
    pub fn token(key: &str, group: &str, name: &str, value: &str) -> Self {
        let mut f = Self::new("token", key, name);
        f.hint = group.into();
        f.text = value.into();
        let first = value.split_whitespace().next().unwrap_or("");
        if first.starts_with('#') && (first.len() == 7 || first.len() == 9) {
            f.swatch = vec![first.into()];
        } else if let Some(c) = mix_colour(value) {
            f.swatch = vec![c];
        }
        f
    }
    /// Prism's multi-column list at the full width of the sheet: `cols` are (header, width in px; the first column stretches),
    /// every row has an id, `cur` the id of the cursor row, `height` the list's height in px.
    pub fn grid(
        key: &str,
        label: &str,
        cols: &[(&str, u32)],
        rows: Vec<(String, Vec<String>)>,
        cur: &str,
        height: u32,
    ) -> Self {
        let mut f = Self::new("grid", key, label);
        f.descs = cols.iter().map(|c| c.0.to_string()).collect();
        f.icons = cols.iter().map(|c| c.1.to_string()).collect();
        f.current = rows
            .iter()
            .position(|r| r.0 == cur)
            .map_or(-1, |i| i as i32);
        f.value = height as f32;
        for (id, cells) in rows {
            f.ids.push(id);
            f.options.extend(cells);
        }
        f
    }
    pub fn note(label: &str) -> Self {
        Self::new("note", "", label)
    }
    pub fn banner(kind: &str, title: &str, body: &str) -> Self {
        let mut f = Self::new("banner", "", title);
        f.hint = kind.into();
        f.text = body.into();
        f
    }
    pub fn switch(key: &str, label: &str, hint: &str, on: bool, enabled: bool) -> Self {
        let mut f = Self::new("switch", key, label);
        f.hint = hint.into();
        f.on = on;
        f.enabled = enabled;
        f
    }
    pub fn choice(key: &str, label: &str, hint: &str, opts: &[(&str, String)], cur: &str) -> Self {
        let mut f = Self::new("choice", key, label);
        f.hint = hint.into();
        f.ids = opts.iter().map(|o| o.0.to_string()).collect();
        f.options = opts.iter().map(|o| o.1.clone()).collect();
        f.current = f.ids.iter().position(|i| i == cur).map_or(-1, |i| i as i32);
        f
    }
    /// The JS `select`: a closed face, its options hang under it.
    pub fn select(key: &str, label: &str, hint: &str, opts: &[(&str, String)], cur: &str) -> Self {
        let mut f = Self::choice(key, label, hint, opts, cur);
        f.kind = "select";
        f
    }
    pub fn slider(
        key: &str,
        label: &str,
        hint: &str,
        range: (f64, f64, f64),
        value: f64,
        shown: &str,
        enabled: bool,
    ) -> Self {
        let mut f = Self::new("slider", key, label);
        f.hint = hint.into();
        f.min = range.0;
        f.max = range.1;
        f.step = range.2;
        f.value =
            ((value.clamp(range.0, range.1) - range.0) / (range.1 - range.0).max(1e-9)) as f32;
        f.text = shown.into();
        f.enabled = enabled;
        f
    }
    pub fn button(key: &str, label: &str, icon: &str) -> Self {
        let mut f = Self::new("button", key, label);
        f.icon = icon.into();
        f
    }
    pub fn text(key: &str, label: &str, hint: &str, text: &str, placeholder: &str) -> Self {
        let mut f = Self::new("text", key, label);
        f.hint = hint.into();
        f.text = text.into();
        f.placeholder = placeholder.into();
        f
    }
    pub fn swatches(key: &str, label: &str, colors: &[&str], cur: &str) -> Self {
        let mut f = Self::new("swatches", key, label);
        f.options = colors.iter().map(|c| c.to_string()).collect();
        f.swatch = f.options.clone();
        f.current = colors
            .iter()
            .position(|c| *c == cur)
            .map_or(-1, |i| i as i32);
        f
    }
    /// A row with a title, a sub line and buttons: (id, label, enabled).
    pub fn actions(key: &str, title: &str, sub: &str, acts: &[(&str, String, bool)]) -> Self {
        let mut f = Self::new("actions", key, title);
        f.hint = sub.into();
        f.ids = acts.iter().map(|a| a.0.to_string()).collect();
        f.options = acts.iter().map(|a| a.1.clone()).collect();
        f.flags = acts.iter().map(|a| a.2).collect();
        f.icons = acts.iter().map(|a| icon_for(a.0).to_string()).collect();
        f
    }
    pub fn with_enabled(mut self, on: bool) -> Self {
        self.enabled = on;
        self
    }
    pub fn primary(mut self) -> Self {
        self.primary = true;
        self
    }
    pub fn danger(mut self) -> Self {
        self.danger = true;
        self
    }
    pub fn hint(mut self, h: &str) -> Self {
        self.hint = h.into();
        self
    }

    /// The slider value an event fraction stands for: `min..max` in `step`s.
    pub fn slide_value(&self, frac: f64) -> f64 {
        let raw = self.min + frac.clamp(0.0, 1.0) * (self.max - self.min);
        let step = if self.step > 0.0 { self.step } else { 1.0 };
        ((raw - self.min) / step).round() * step + self.min
    }
}

/// What happened on a field.
#[derive(Clone, Debug, PartialEq)]
pub enum Ev {
    Toggle(bool),
    /// The id behind the chosen option / pressed button of an `actions` row.
    Choose(String),
    Slide(f64),
    Text(String),
    Press,
}

pub type OkFn = Arc<dyn Fn(&str) -> Vec<Act> + Send + Sync>;

/// A dialog the page asks for: a confirmation, or a name box (`input` is the starting text).
#[derive(Clone)]
pub struct DialogSpec {
    pub title: String,
    pub body: String,
    pub confirm: String,
    pub danger: bool,
    pub input: Option<String>,
    pub ok: OkFn,
}

impl std::fmt::Debug for DialogSpec {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Dialog({})", self.title)
    }
}
impl PartialEq for DialogSpec {
    fn eq(&self, o: &Self) -> bool {
        self.title == o.title
            && self.body == o.body
            && self.confirm == o.confirm
            && self.input == o.input
    }
}

/// What a field event asks the glue to do.
#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    /// `commit({..})` of theme.js: the look now, one `set_config({ui})` shortly after.
    Ui(Map<String, Value>),
    /// `api.set_config(patch).then(adopt)`; `refresh` reloads the page's own data afterwards.
    Config(Value, bool),
    /// A bridge call whose answer the page shows or ignores (errors become a toast).
    Run(Call),
    /// Run a call, then say `Done` (a toast, a redraw).
    RunThen(Call, Done),
    Go(String),
    Dialog(DialogSpec),
    Toast(&'static str, String),
    /// The section's own loaded data is stale: fetch it again.
    Reload,
    /// The storage page's refresh button: measure the disk again instead of reading the cached report.
    RefreshUsage,
    /// Redraw the sheet from what it already has.
    Redraw,
    /// Read the file at this path, then `settings::file_loaded`.
    File(settings::FileKind, String),
    /// Choose the file in the system dialog (background or theme), then as `File`; closing it does nothing.
    Pick(settings::FileKind),
    ThemeName(String),
    /// Crit's Main installation: this instance becomes the current one.
    Main(String),
    /// `export_theme`: shows the saved path under the button.
    ExportTheme(Call),
    /// Picking a layout saves its look, then the window is rebuilt (the JS reloaded the page).
    PickLayout(Value),
    SetDraft(settings::Draft),
    DropDraft,
    ApplyDraft(Call),
    /// A custom-skin call that must not lose the source the person just chose (`keepSource`).
    KeepSource(Call),
    Sound(&'static str, f64),
    JavaMajor(u32),
    JavaPick(String),
    Onboarding,
    LabLook(String),
    LabPage(String),
    /// Open the theme editor on a saved theme (`Some(id)`) or on the current look.
    Editor(Option<String>),
    /// Show a look on the whole window without saving it (the gallery, Theme Lab); leaving the page puts the saved one back.
    Preview(Map<String, Value>),
    /// `preview_diagnostics`: the answer opens the preview dialog.
    PreviewDiagnostics,
    UpdateCheck,
    UpdateInstall,
    /// A data-folder call: its answer is the new view of the panel.
    Folder(Call),
    ShowLog,
    /// `import_preset` / `import_theme`: adopt the answer, toast the text.
    ImportThen(Call, String),
}

#[derive(Clone, Debug)]
pub enum Done {
    Reload,
    /// An instance setting was saved: keep it in the rail's copy of the instance, then redraw.
    Instance(String, Value),
    Toast(String),
    Nothing,
    /// `adopt` the answer as the new config.
    Adopt,
    /// A toast worded from the answer (kind, text), then reload the page's data.
    Say(fn(&Value) -> (&'static str, String)),
}

/// Buttons of an `actions` row that are drawn as an icon (the JS drew them as icon buttons with an aria-label).
pub fn icon_for(id: &str) -> &'static str {
    match id {
        "up" => "chevron-up",
        "down" => "chevron-down",
        "rename" => "pencil",
        "dup" => "copy",
        "export" => "download",
        "delete" => "trash-2",
        _ => "",
    }
}

impl PartialEq for Done {
    fn eq(&self, o: &Self) -> bool {
        std::mem::discriminant(self) == std::mem::discriminant(o)
            && match (self, o) {
                (Done::Toast(a), Done::Toast(b)) => a == b,
                _ => true,
            }
    }
}

pub fn patch(pairs: &[(&str, Value)]) -> Map<String, Value> {
    pairs
        .iter()
        .map(|(k, v)| (k.to_string(), v.clone()))
        .collect()
}

/// The keys of `after` that differ from `before`: what a preset-engine edit changed, as a commit patch.
pub fn diff(before: &Value, after: &Value) -> Map<String, Value> {
    let empty = Map::new();
    let (a, b) = (
        before.as_object().unwrap_or(&empty),
        after.as_object().unwrap_or(&empty),
    );
    b.iter()
        .filter(|(k, v)| a.get(*k) != Some(*v))
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect()
}

/// `color-mix(in srgb, #aaa 90%, #bbb)` (or `white`/`black`) as a plain hex colour; a straight sRGB mix stands in for the
/// browser's own space, which is close enough for a swatch.
fn mix_colour(v: &str) -> Option<String> {
    let inner = v.trim().strip_prefix("color-mix(")?.strip_suffix(')')?;
    let mut parts = inner.split(',').skip(1);
    let rgb = |t: &str| -> Option<(f64, f64)> {
        let mut it = t.split_whitespace();
        let c = it.next()?;
        let pct = it
            .next()
            .and_then(|p| p.trim_end_matches('%').parse::<f64>().ok());
        let v = match c {
            "white" => 0xffffff,
            "black" => 0,
            h if h.starts_with('#') && h.len() == 7 => u32::from_str_radix(&h[1..], 16).ok()?,
            _ => return None,
        };
        Some((f64::from(v), pct.unwrap_or(f64::NAN)))
    };
    let (a, pa) = rgb(parts.next()?)?;
    let (b, pb) = rgb(parts.next()?)?;
    let w = match (pa.is_nan(), pb.is_nan()) {
        (false, _) => pa / 100.0,
        (true, false) => 1.0 - pb / 100.0,
        _ => 0.5,
    };
    let ch = |sh: u32| {
        let (x, y) = (
            f64::from((a as u32 >> sh) & 255),
            f64::from((b as u32 >> sh) & 255),
        );
        (x * w + y * (1.0 - w)).round() as u32
    };
    Some(format!("#{:02x}{:02x}{:02x}", ch(16), ch(8), ch(0)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn slider_maps_a_fraction_to_steps() {
        let f = Fld::slider(
            "max_mb",
            "x",
            "",
            (256.0, 20480.0, 256.0),
            1024.0,
            "1024 MB",
            true,
        );
        assert!((f.value - 0.038).abs() < 0.001);
        assert_eq!(f.slide_value(0.0), 256.0);
        assert_eq!(f.slide_value(1.0), 20480.0);
        assert_eq!(f.slide_value(0.5) % 256.0, 0.0);
        let g = Fld::slider("blur", "x", "", (0.0, 30.0, 1.0), 12.0, "12 px", true);
        assert_eq!(g.slide_value(0.5), 15.0);
    }

    #[test]
    fn choice_finds_its_current_option() {
        let f = Fld::choice("k", "l", "", &[("a", "A".into()), ("b", "B".into())], "b");
        assert_eq!(f.current, 1);
        assert_eq!(
            Fld::choice("k", "l", "", &[("a", "A".into())], "zz").current,
            -1
        );
    }

    /// Every i18n key a U7 module names exists in the dictionary (or as a plural form of it).
    #[test]
    fn every_key_used_by_u7_exists() {
        crate::i18n::set_locale("en");
        const NS: [&str; 34] = [
            "settings",
            "settings_java",
            "settings_hero",
            "settings_launcher",
            "settings_layout",
            "settings_skin",
            "settings_theme",
            "settings_updates",
            "settings_setup",
            "settings_storage",
            "settings_background",
            "appearance",
            "presets",
            "security",
            "security_data",
            "security_audit",
            "storage",
            "storage_usage",
            "world_trash",
            "design",
            "design_foundations",
            "design_motion",
            "gx",
            "gx_alive",
            "gx_acct",
            "gx_sys",
            "lab",
            "common",
            "datafolder",
            "alive",
            "skin",
            "dropzone",
            "home_side",
            "home_launch",
        ];
        let mut missing = vec![];
        for d in ["src/u7", "src/pages_u7"] {
            for e in
                std::fs::read_dir(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(d)).unwrap()
            {
                let path = e.unwrap().path();
                let text = std::fs::read_to_string(&path).unwrap();
                let body = text.split("#[cfg(test)]").next().unwrap();
                for piece in body.split('"').skip(1).step_by(2) {
                    let Some((ns, rest)) = piece.split_once('.') else {
                        continue;
                    };
                    if !NS.contains(&ns)
                        || rest.is_empty()
                        || rest.contains(|c: char| {
                            !(c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
                        })
                    {
                        continue;
                    }
                    let ok = crate::i18n::has_key(piece)
                        || crate::i18n::has_key(&format!("{piece}.other"))
                        || crate::i18n::has_key(&format!("{piece}.one"));
                    if !ok {
                        missing.push(format!("{}: {piece}", path.display()));
                    }
                }
            }
        }
        assert!(missing.is_empty(), "missing keys: {missing:#?}");
    }

    #[test]
    fn diff_lists_changed_keys_only() {
        let d = diff(&json!({"a": 1, "b": 2}), &json!({"a": 1, "b": 3, "c": 4}));
        assert_eq!(d.len(), 2);
        assert_eq!(d["b"], json!(3));
    }
}
