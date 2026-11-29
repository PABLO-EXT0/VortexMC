//! components/packreview.js: the import review for a modpack, an instance zip or another launcher's folder. What it is,
//! what it will download and unpack, the launch arguments and programs it carries, and what must be confirmed first.
//! The confirmations are a gate: `ReviewForm::confirm` answers None until every one of them is ticked, so no view can
//! install past a skipped file, a program or a missing Minecraft version. Every string from the pack is plain text.

use super::port::{arr, s, Block};
use crate::i18n::{t, t_count, t_with};
use crate::kit::format::format_bytes;
use crate::kit::ui::BannerKind;
use serde_json::{json, Value};
use std::collections::BTreeSet;

pub const SHOWN: usize = 8;
pub const OPTIONAL_SHOWN: usize = 60;

pub fn source_name(source: &str) -> String {
    match source {
        "modrinth" => t("common.modrinth"),
        "curseforge" => t("common.curseforge"),
        "file" => t("packreview.a_file_on_this_computer"),
        "horizon" => t("common.horizon"),
        "launcher" => t("packreview.another_launcher"),
        other => other.into(),
    }
}

fn more(total: usize, shown: usize) -> Option<String> {
    (total > shown).then(|| {
        t_with(
            "common.and_value1_more",
            &[("value1", &(total - shown).to_string())],
        )
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct Skipped {
    pub title: String,
    pub reason: String,
    pub page: Option<String>,
    /// The project's picture link, empty when the site gave none.
    pub icon: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Section {
    pub banner: Block,
    pub rows: Vec<String>,
    pub more: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ReviewView {
    pub title: String,
    pub confirm_label: String,
    /// Name, value rows in reading order.
    pub kv: Vec<(String, String)>,
    pub summary: String,
    /// Loader / note problems, a banner each.
    pub notes: Vec<Block>,
    pub jars: Option<Block>,
    pub server_only: Option<String>,
    pub skipped: Option<(Section, Vec<Skipped>)>,
    pub programs: Option<Section>,
    pub args_heading: String,
    /// "It does not change how the game starts" when the pack carries nothing.
    pub args_none: Option<String>,
    pub args: Vec<Block>,
    pub optional: Option<(String, String, Vec<(String, String)>, Option<String>)>,
    pub needs_version: Option<(String, String, String)>,
    pub name_label: Option<String>,
    pub ok_skipped: Option<String>,
    pub ok_programs: Option<String>,
    pub use_args: Option<String>,
}

pub struct ReviewForm {
    r: Value,
    pub name: String,
    pub version: String,
    optional: BTreeSet<String>,
    ok_skipped: bool,
    ok_programs: bool,
    use_args: bool,
}

impl ReviewForm {
    pub fn new(r: &Value) -> Self {
        Self {
            name: s(r, "name").into(),
            version: String::new(),
            optional: BTreeSet::new(),
            ok_skipped: arr(r, "skipped").is_empty(),
            ok_programs: r["program_count"].as_i64().unwrap_or(0) == 0,
            use_args: false,
            r: r.clone(),
        }
    }
    pub fn is_instance(&self) -> bool {
        s(&self.r, "kind") == "instance"
    }
    fn fixed_name(&self) -> bool {
        self.r["fixed_name"].as_bool() == Some(true)
    }
    pub fn set_name(&mut self, v: &str) {
        self.name = v.into();
    }
    pub fn set_version(&mut self, v: &str) {
        self.version = v.into();
    }
    pub fn set_optional(&mut self, path: &str, on: bool) {
        if on {
            self.optional.insert(path.into());
        } else {
            self.optional.remove(path);
        }
    }
    pub fn set_ok_skipped(&mut self, on: bool) {
        self.ok_skipped = on;
    }
    pub fn set_ok_programs(&mut self, on: bool) {
        self.ok_programs = on;
    }
    pub fn set_use_args(&mut self, on: bool) {
        self.use_args = on;
    }

    /// The state of the tick box `id`, for drawing it.
    pub fn checked(&self, id: &str) -> bool {
        match id {
            "ok_skipped" => self.ok_skipped,
            "ok_programs" => self.ok_programs,
            "use_args" => self.use_args,
            _ => id
                .strip_prefix("opt:")
                .is_some_and(|p| self.optional.contains(p)),
        }
    }

    /// Whether the Install/Import button may be pressed.
    pub fn valid(&self) -> bool {
        (self.fixed_name() || !self.name.trim().is_empty())
            && self.ok_skipped
            && self.ok_programs
            && (self.r["needs_version"].as_bool() != Some(true) || !self.version.trim().is_empty())
    }

    /// The install options (`install_modpack` / `install_instance_import` second argument).
    pub fn answer(&self) -> Value {
        json!({"name": self.name.trim(), "optional": self.optional.iter().collect::<Vec<_>>(),
            "accept_skipped": !arr(&self.r, "skipped").is_empty(), "accept_programs": self.r["program_count"].as_i64().unwrap_or(0) > 0,
            "use_args": self.use_args, "mc_version": self.version.trim()})
    }

    /// What a view that skipped the checkboxes would send (tests of the second gate).
    #[cfg(test)]
    pub fn answer_unconfirmed(&self) -> Value {
        let mut a = self.answer();
        a["accept_skipped"] = json!(false);
        a["accept_programs"] = json!(false);
        a
    }

    /// The answer, only when the gate is open.
    pub fn confirm(&self) -> Option<Value> {
        self.valid().then(|| self.answer())
    }

    pub fn view(&self) -> ReviewView {
        let r = &self.r;
        let inst = self.is_instance();
        let folder = s(r, "format") == "launcher";
        let what = if folder {
            t("packreview.folder")
        } else if inst {
            "zip".into()
        } else {
            "pack".into()
        };
        let overrides = &r["overrides"];
        let files = |n: i64| t_count("common.files", n, &[]);
        let src = if s(r, "source_name").is_empty() {
            source_name(s(r, "source"))
        } else {
            format!("{}: {}", source_name(s(r, "source")), s(r, "source_name"))
        };
        let hosts: Vec<&str> = arr(r, "hosts").iter().filter_map(Value::as_str).collect();
        let contacts = if hosts.is_empty() {
            if folder {
                t("packreview.nothing_unless_lookup")
            } else if inst {
                t("packreview.nothing_everything_is_inside_the_file")
            } else {
                t("packreview.no_download_sites")
            }
        } else {
            hosts.join(", ")
        };
        let n = |k: &str| r.get(k).and_then(Value::as_i64).unwrap_or(0);
        let bytes = |k: &str| r.get(k).and_then(Value::as_f64).unwrap_or(0.0);
        let mut kv: Vec<(String, String)> = vec![];
        kv.push((
            if inst {
                t("common.instance")
            } else {
                t("packreview.pack")
            },
            if s(r, "version").is_empty() {
                s(r, "name").into()
            } else {
                format!("{} {}", s(r, "name"), s(r, "version"))
            },
        ));
        if !s(r, "author").is_empty() {
            kv.push((t("packreview.author"), s(r, "author").into()));
        }
        kv.push((t("packreview.from"), src));
        if !s(r, "source_path").is_empty() {
            kv.push((t("packreview.folder_path"), s(r, "source_path").into()));
        }
        kv.push((
            t("common.minecraft"),
            if s(r, "mc_version").is_empty() {
                t("packreview.not_stated")
            } else {
                s(r, "mc_version").into()
            },
        ));
        kv.push((
            t("packreview.loader"),
            if s(r, "loader").is_empty() {
                t("packreview.none_vanilla")
            } else {
                format!("{} {}", s(r, "loader_label"), s(r, "loader_version"))
            },
        ));
        if !folder {
            kv.push((
                t("common.downloads"),
                if n("files") > 0 {
                    [
                        files(n("files")),
                        if bytes("download_bytes") > 0.0 {
                            format_bytes(bytes("download_bytes"), true)
                        } else {
                            String::new()
                        },
                    ]
                    .into_iter()
                    .filter(|x| !x.is_empty())
                    .collect::<Vec<_>>()
                    .join(" · ")
                } else {
                    t("packreview.none")
                },
            ));
        }
        kv.push((
            if folder {
                t("packreview.in_the_folder")
            } else {
                t("packreview.in_the_file")
            },
            format!(
                "{} · {}",
                files(overrides["files"].as_i64().unwrap_or(0)),
                format_bytes(overrides["bytes"].as_f64().unwrap_or(0.0), true)
            ),
        ));
        if !folder {
            kv.push((
                t("packreview.total"),
                t_with(
                    "packreview.total_unpacked",
                    &[
                        ("files", &files(n("total_files"))),
                        ("size", &format_bytes(bytes("total_bytes"), true)),
                    ],
                ),
            ));
        }
        kv.push((t("packreview.contacts"), contacts));

        let notes = arr(r, "problems")
            .iter()
            .filter(|p| ["loader", "note"].contains(&s(p, "code")))
            .map(|p| Block::Banner {
                kind: if s(p, "level") == "warning" {
                    BannerKind::Warning
                } else {
                    BannerKind::Info
                },
                title: None,
                body: s(p, "message").into(),
            })
            .collect();
        let jar_n = overrides["jars"].as_i64().unwrap_or(0);
        let jars = (jar_n > 0).then(|| Block::Banner {
            kind: BannerKind::Info,
            title: Some(t_count(
                "packreview.mods_inside_pack",
                jar_n,
                &[("what", &what)],
            )),
            body: t("packreview.they_are_not_downloaded_from_modrinth"),
        });
        let skipped_all = arr(r, "skipped");
        let skipped = (!skipped_all.is_empty()).then(|| {
            (
                Section {
                    banner: Block::Banner {
                        kind: BannerKind::Warning,
                        title: Some(t_count(
                            "packreview.cannot_install",
                            skipped_all.len() as i64,
                            &[],
                        )),
                        body: t("packreview.they_are_left_out_download_them"),
                    },
                    rows: vec![],
                    more: more(skipped_all.len(), SHOWN),
                },
                skipped_all
                    .iter()
                    .take(SHOWN)
                    .map(|x| Skipped {
                        title: s(x, "title").into(),
                        reason: s(x, "reason").into(),
                        page: Some(s(x, "page").to_string()).filter(|p| !p.is_empty()),
                        icon: s(x, "icon").into(),
                    })
                    .collect(),
            )
        });
        let pc = n("program_count") as usize;
        let programs = (pc > 0).then(|| {
            let list: Vec<String> = arr(r, "programs")
                .iter()
                .filter_map(|p| p.as_str().map(String::from))
                .collect();
            Section {
                banner: Block::Banner {
                    kind: BannerKind::Danger,
                    title: Some(t_with(
                        "packreview.this_what_contains_programs_or_scripts",
                        &[("what", &what)],
                    )),
                    body: t("packreview.they_would_be_copied_next_to"),
                },
                more: more(pc, list.len()),
                rows: list,
            }
        });
        let jvm = s(r, "jvm_args");
        let cmds = arr(r, "launch_commands");
        let args_none =
            (jvm.is_empty() && cmds.is_empty()).then(|| t("packreview.it_does_not_change_how_the"));
        let mut args = vec![];
        if !jvm.is_empty() {
            let risky = arr(r, "args").iter().any(|a| s(a, "level") == "red");
            let lines: Vec<String> = arr(r, "args")
                .iter()
                .map(|a| format!("{} {}", s(a, "arg"), s(a, "reason")))
                .collect();
            args.push(Block::Banner {
                kind: if risky {
                    BannerKind::Danger
                } else {
                    BannerKind::Warning
                },
                title: Some(t("packreview.it_carries_its_own_jvm_arguments")),
                body: std::iter::once(jvm.to_string())
                    .chain(lines)
                    .collect::<Vec<_>>()
                    .join("\n"),
            });
        }
        if !cmds.is_empty() {
            args.push(Block::Banner {
                kind: BannerKind::Info,
                title: Some(t("packreview.commands_before_or_after_the_game")),
                body: cmds
                    .iter()
                    .map(|c| format!("{}: {}", s(c, "name"), s(c, "value")))
                    .collect::<Vec<_>>()
                    .join(" · "),
            });
        }
        let opt = arr(r, "optional");
        let optional = (!opt.is_empty()).then(|| {
            (
                t("packreview.optional_files"),
                t("packreview.the_pack_marks_these_as_optional"),
                opt.iter()
                    .take(OPTIONAL_SHOWN)
                    .map(|o| {
                        let size = o.get("size").and_then(Value::as_f64).unwrap_or(0.0);
                        (
                            s(o, "path").to_string(),
                            if size > 0.0 {
                                format!("{} ({})", s(o, "title"), format_bytes(size, true))
                            } else {
                                s(o, "title").into()
                            },
                        )
                    })
                    .collect(),
                more(opt.len(), OPTIONAL_SHOWN),
            )
        });
        ReviewView {
            title: format!(
                "{} {}",
                if inst {
                    t("packreview.import")
                } else {
                    t("common.install")
                },
                s(r, "name")
            ),
            confirm_label: if inst {
                t("packreview.import")
            } else {
                t("common.install")
            },
            kv,
            summary: s(r, "summary").into(),
            notes,
            jars,
            server_only: (n("server_only") > 0)
                .then(|| t_count("packreview.server_only", n("server_only"), &[])),
            skipped,
            programs,
            args_heading: t("packreview.launch_arguments"),
            args_none,
            args,
            optional,
            needs_version: (r["needs_version"].as_bool() == Some(true)).then(|| {
                (
                    t("common.minecraft_version"),
                    t("packreview.for_example_1_21_1"),
                    t("packreview.the_file_does_not_say_which"),
                )
            }),
            name_label: (!self.fixed_name()).then(|| t("common.instance_name")),
            ok_skipped: (!skipped_all.is_empty())
                .then(|| t_count("packreview.install_without", skipped_all.len() as i64, &[])),
            ok_programs: (pc > 0)
                .then(|| t_with("packreview.i_trust_this_what_and_want", &[("what", &what)])),
            use_args: (!jvm.is_empty()).then(|| t("packreview.use_these_jvm_arguments_for_the")),
        }
    }
}

#[cfg(test)]
pub fn sample(extra: Value) -> Value {
    let mut r = json!({"handle":"h1","format":"mrpack","name":"Quiet Adventure","version":"1.2.0","summary":"An invented pack.","author":"Mock Author",
        "mc_version":"1.21.1","loader":"fabric","loader_label":"Fabric","loader_version":"0.16.9","source":"file","source_name":"q.mrpack",
        "files":42,"download_bytes":58_000_000,"hosts":["cdn.modrinth.com"],
        "optional":[{"path":"mods/lumen.jar","title":"Lumen","size":310_000},{"path":"resourcepacks/soft.zip","title":"Soft","size":0}],
        "kind":"modpack","args":[],"jvm_args":"","launch_commands":[],"needs_version":false,"total_files":60,"total_bytes":58_096_000,
        "skipped":[],"server_only":2,"overrides":{"files":18,"bytes":96_000,"jars":0},"programs":[],"program_count":0,"problems":[]});
    for (k, v) in extra.as_object().unwrap() {
        r[k] = v.clone();
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_clean_pack_is_valid_at_once_and_answers_exactly() {
        crate::i18n::set_locale("en");
        let mut f = ReviewForm::new(&sample(json!({})));
        assert!(f.valid());
        f.set_optional("mods/lumen.jar", true);
        f.set_name("  My Pack ");
        assert_eq!(
            f.confirm().unwrap(),
            json!({"name":"My Pack","optional":["mods/lumen.jar"],"accept_skipped":false,"accept_programs":false,"use_args":false,"mc_version":""})
        );
        f.set_name("   ");
        assert!(f.confirm().is_none(), "an empty name blocks");
    }

    #[test]
    fn unsafe_archives_need_every_confirmation() {
        crate::i18n::set_locale("en");
        let r = sample(
            json!({"skipped":[{"title":"Closed","reason":"manual","page":"https://x"}],
            "program_count":3,"programs":["a.sh","b.bat"],"needs_version":true}),
        );
        let mut f = ReviewForm::new(&r);
        assert!(f.confirm().is_none());
        f.set_ok_skipped(true);
        assert!(!f.valid(), "programs still unconfirmed");
        f.set_ok_programs(true);
        assert!(!f.valid(), "the Minecraft version is still missing");
        f.set_version(" 1.21.1 ");
        let a = f.confirm().unwrap();
        assert_eq!(
            (
                a["accept_skipped"].clone(),
                a["accept_programs"].clone(),
                a["mc_version"].clone()
            ),
            (json!(true), json!(true), json!("1.21.1"))
        );
        f.set_ok_programs(false);
        assert!(f.confirm().is_none(), "un-ticking closes the gate again");
        let v = f.view();
        assert!(v.ok_skipped.is_some() && v.ok_programs.is_some() && v.needs_version.is_some());
        let p = v.programs.unwrap();
        assert_eq!(p.rows.len(), 2);
        assert_eq!(p.more.unwrap(), "and 1 more");
        assert!(matches!(
            p.banner,
            Block::Banner {
                kind: BannerKind::Danger,
                ..
            }
        ));
        assert_eq!(v.skipped.unwrap().1[0].page.as_deref(), Some("https://x"));
    }

    #[test]
    fn fixed_names_and_risky_arguments() {
        crate::i18n::set_locale("en");
        let r = sample(
            json!({"kind":"instance","format":"launcher","fixed_name":true,"name":"","jvm_args":"-javaagent:a.jar",
            "args":[{"arg":"-javaagent:a.jar","level":"red","reason":"loads an agent"}],"launch_commands":[{"name":"Pre","value":"run.sh"}]}),
        );
        let mut f = ReviewForm::new(&r);
        assert!(f.valid(), "a fixed name needs no input");
        let v = f.view();
        assert!(v.name_label.is_none() && v.use_args.is_some());
        assert!(matches!(
            &v.args[0],
            Block::Banner {
                kind: BannerKind::Danger,
                ..
            }
        ));
        assert_eq!(
            f.answer()["use_args"],
            false,
            "JVM arguments are applied only when the box is ticked"
        );
        f.set_use_args(true);
        assert_eq!(f.answer()["use_args"], true);
        assert!(v.title.starts_with(&t("packreview.import")));
        // the folder variant has no downloads/total rows
        let labels: Vec<_> = v.kv.iter().map(|k| k.0.clone()).collect();
        assert!(
            !labels.contains(&t("common.downloads")) && !labels.contains(&t("packreview.total"))
        );
    }

    #[test]
    fn rows_match_the_javascript() {
        crate::i18n::set_locale("en");
        let v = ReviewForm::new(&sample(json!({}))).view();
        assert_eq!(
            v.kv[0],
            ("Pack".to_string(), "Quiet Adventure 1.2.0".to_string())
        );
        assert!(v
            .kv
            .iter()
            .any(|(k, val)| k == "Contacts" && val == "cdn.modrinth.com"));
        assert_eq!(
            v.args_none.as_deref(),
            Some(t("packreview.it_does_not_change_how_the").as_str())
        );
        let (_, _, opts, _) = v.optional.unwrap();
        assert_eq!(
            opts[0].1,
            format!("Lumen ({})", format_bytes(310_000.0, true))
        );
        assert_eq!(opts[1].1, "Soft");
        assert_eq!(v.server_only.unwrap(), "2 server-only files are skipped.");
    }
}
