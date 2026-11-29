//! pages/instance/export.js: turn an instance into a .mrpack or CurseForge zip, with a live preview of what goes in and
//! what is left out.

use super::{b, call, n, s, Call};
use crate::i18n::{t, t_count, t_with};
use crate::kit::format::format_bytes;
use serde_json::{json, Value};

pub const SHOWN: usize = 8;
pub const REFRESH_MS: u64 = 250;
pub const NAME_MAX: usize = 64;
pub const VERSION_MAX: usize = 32;

#[derive(Debug, Clone, PartialEq)]
pub struct Options {
    pub format: String,
    pub name: String,
    pub version: String,
    pub include_other: bool,
    pub include_configs: bool,
}

impl Options {
    pub fn new(instance_name: &str) -> Self {
        Self {
            format: "mrpack".into(),
            name: instance_name.into(),
            version: "1.0.0".into(),
            include_other: false,
            include_configs: true,
        }
    }
    pub fn to_value(&self) -> Value {
        json!({ "format": self.format, "name": self.name.trim(), "version": self.version.trim(), "include_other": self.include_other, "include_configs": self.include_configs })
    }
    /// Export is enabled once a preview arrived and both names are filled.
    pub fn exportable(&self) -> bool {
        !self.name.trim().is_empty() && !self.version.trim().is_empty()
    }
    pub fn clamp(&mut self) {
        self.name = self.name.chars().take(NAME_MAX).collect();
        self.version = self.version.chars().take(VERSION_MAX).collect();
    }
}

pub fn preview_modpack_export(id: &str, o: &Options) -> Call {
    call("preview_modpack_export", vec![id.into(), o.to_value()])
}
pub fn export_modpack(id: &str, o: &Options) -> Call {
    call("export_modpack", vec![id.into(), o.to_value()])
}
/// "Show folder" after an export.
pub fn open_exports() -> Call {
    call("open_folder", vec!["exports".into()])
}

pub fn formats() -> Vec<(&'static str, String)> {
    vec![
        ("mrpack", t("instance_export.modrinth_mrpack")),
        ("curseforge", "CurseForge (.zip)".into()),
    ]
}

pub struct Preview {
    pub summary: String,
    pub disabled: Option<String>,
    pub left_out: Option<LeftOut>,
    pub bundle_warning: Option<String>,
    pub file_note: String,
}

pub struct LeftOut {
    pub title: String,
    pub body: String,
    pub items: Vec<(String, String)>,
    pub more: Option<String>,
}

/// The unit list "12 files by link, 3 bundled, 4 config files (1 MB)": joined with the locale's list separator (the JS used
/// `Intl.ListFormat(..., unit)`: a comma list; narrow enough that ", " is the faithful text).
pub fn preview(p: &Value, o: &Options) -> Preview {
    let mut parts = vec![t_count("export.files_by_link", n(p, "listed") as i64, &[])];
    if n(p, "bundled") > 0.0 {
        parts.push(t_count("export.bundled", n(p, "bundled") as i64, &[]));
    }
    if n(p, "config_files") > 0.0 {
        parts.push(t_count(
            "export.config_files",
            n(p, "config_files") as i64,
            &[("size", &format_bytes(n(p, "config_bytes"), true))],
        ));
    }
    let out = n(p, "left_out_count") as usize;
    Preview {
        summary: parts.join(", "),
        disabled: (n(p, "disabled") > 0.0)
            .then(|| t_count("export.disabled_files", n(p, "disabled") as i64, &[])),
        left_out: (out > 0).then(|| LeftOut {
            title: t_count("export.left_out", out as i64, &[]),
            body: t(if o.format == "mrpack" {
                "instance_export.only_files_modrinth_knows_by_their"
            } else {
                "instance_export.only_files_installed_from_curseforge_are"
            }),
            items: p["left_out"].as_array().map_or(vec![], |a| {
                a.iter()
                    .take(SHOWN)
                    .map(|x| (s(x, "title").into(), s(x, "reason").into()))
                    .collect()
            }),
            more: (out > SHOWN).then(|| {
                t_with(
                    "common.and_value1_more",
                    &[("value1", &(out - SHOWN).to_string())],
                )
            }),
        }),
        bundle_warning: o
            .include_other
            .then(|| t("instance_export.bundled_files_are_copied_into_the")),
        file_note: t_with(
            "instance_export.saved_as_file_name_in_the",
            &[("file_name", s(p, "file_name"))],
        ),
    }
}

pub struct Texts {
    pub title: String,
    pub cancel: String,
    pub export: String,
    pub name: String,
    pub version: String,
    pub format: String,
    pub configs: String,
    pub other: String,
}

pub fn texts(instance_name: &str) -> Texts {
    Texts {
        title: t_with("instance_export.export_name", &[("name", instance_name)]),
        cancel: t("common.cancel"),
        export: t("common.export"),
        name: t("instance_export.pack_name"),
        version: t("common.version"),
        format: t("instance_export.format"),
        configs: t("instance_export.include_config_files"),
        other: t("instance_export.bundle_files_that_cannot_be_listed"),
    }
}

pub fn started_toast() -> String {
    t("instance_export.exporting_the_modpack")
}
pub fn done_toast() -> (String, String) {
    (
        t("instance_export.modpack_exported"),
        t("instance_export.show_folder"),
    )
}
pub fn failed_toast() -> String {
    t("instance_export.the_export_failed")
}

/// A preview that answers an older request is dropped.
pub struct Token(u64);
impl Token {
    pub fn new() -> Self {
        Token(0)
    }
    pub fn bump(&mut self) -> u64 {
        self.0 += 1;
        self.0
    }
    pub fn is_current(&self, t: u64) -> bool {
        self.0 == t
    }
}
impl Default for Token {
    fn default() -> Self {
        Self::new()
    }
}

pub fn disabled_flag(p: &Value) -> bool {
    b(p, "disabled_any")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::u5::testing::{js, js_calls};

    #[test]
    fn options_trimmed_and_limited() {
        let mut o = Options::new("  My Pack ");
        assert_eq!(o.to_value()["name"], "My Pack");
        assert_eq!(o.to_value()["format"], "mrpack");
        assert!(o.exportable());
        o.version = "  ".into();
        assert!(!o.exportable());
        o.name = "x".repeat(100);
        o.clamp();
        assert_eq!(o.name.len(), NAME_MAX);
        let src = js("pages/instance/export.js");
        assert!(
            src.contains(&format!("SHOWN = {SHOWN}")) && src.contains("setTimeout(refresh, 250)")
        );
        assert!(
            src.contains("input('name', t('instance_export.pack_name'), 64)")
                && src.contains("32)")
        );
    }

    #[test]
    fn preview_lines() {
        crate::i18n::set_locale("en");
        let o = Options::new("P");
        let p = json!({"listed": 12, "bundled": 2, "config_files": 4, "config_bytes": 2048, "disabled": 1, "file_name": "P-1.0.0.mrpack",
            "left_out_count": 10, "left_out": (0..10).map(|i| json!({"title": format!("M{i}"), "reason": "r"})).collect::<Vec<_>>()});
        let v = preview(&p, &o);
        assert_eq!(v.summary.matches(", ").count(), 2);
        assert!(v.summary.contains("12") && v.disabled.is_some());
        let lo = v.left_out.unwrap();
        assert_eq!(lo.items.len(), SHOWN);
        assert!(lo.more.unwrap().contains('2'));
        assert!(v.bundle_warning.is_none() && v.file_note.contains("P-1.0.0.mrpack"));
        let mut cf = Options::new("P");
        cf.format = "curseforge".into();
        cf.include_other = true;
        let v = preview(
            &json!({"listed": 1, "left_out_count": 1, "left_out": [], "file_name": "f"}),
            &cf,
        );
        assert_ne!(
            v.left_out.unwrap().body,
            t("instance_export.only_files_modrinth_knows_by_their")
        );
        assert!(v.bundle_warning.is_some());
        assert!(preview(&json!({"listed": 1, "file_name": "f"}), &o)
            .left_out
            .is_none());
    }

    #[test]
    fn calls_and_tokens() {
        let o = Options::new("P");
        assert_eq!(preview_modpack_export("i", &o).args[0], json!("i"));
        assert_eq!(export_modpack("i", &o).args.len(), 2);
        assert_eq!(open_exports().args, vec![json!("exports")]);
        for c in ["preview_modpack_export", "export_modpack", "open_folder"] {
            assert!(js_calls("pages/instance/export.js", c), "{c}");
        }
        let mut t = Token::new();
        let a = t.bump();
        let b = t.bump();
        assert!(!t.is_current(a) && t.is_current(b));
        crate::i18n::set_locale("en");
        assert_eq!(formats().len(), 2);
        assert!(
            texts("X").title.contains('X')
                && !started_toast().is_empty()
                && !done_toast().0.is_empty()
                && !failed_toast().is_empty()
        );
        assert!(!disabled_flag(&json!({})));
    }
}
