//! pages/instance/horizon_mods.js and horizon_row.js: the Horizon instance's Mods tab. `.hmod`, `.hnmod`, `.hpack` and
//! `.hshader` files on and off, drop to add, details, remove with Undo, and everything the tab hosts (the build panel, the
//! updates bar, sets, configs, which have their own modules). Everything from a mod file or the index is plain text.

use super::{al, bo, fail, fmt_bytes, st, tc, tr, tw};
use crate::kit::ui::BannerKind;
use crate::pages::port::{Api, Ask, Block, Item, Tasks, ToastKind, Ui};
use crate::pages::snap::{ActSpec, NoticeSpec, RowSpec};
use serde_json::{json, Value};

/// `SECTIONS`: (kind, i18n key).
pub const SECTIONS: [(&str, &str); 4] = [
    ("content", "horizon_native.kind_content"),
    ("native", "horizon_native.kind_native"),
    ("pack", "horizon_native.kind_pack"),
    ("shader", "horizon_native.kind_shader"),
];

/// `MOD_FILE = /\.(hmod|hnmod|hpack|hshader)$/i`.
pub fn is_mod_file(name: &str) -> bool {
    let l = name.to_lowercase();
    [".hmod", ".hnmod", ".hpack", ".hshader"]
        .iter()
        .any(|e| l.ends_with(e))
}

/// Nightly plays unmodified: nothing to manage, so the tab says why and shows the way across.
pub fn nightly_note(instance: &Value) -> (String, String, String) {
    (
        tr("channel.mods_off_title"),
        tr("channel.mods_off_body"),
        super::channel::convert_label(instance),
    )
}

fn signature_badge(m: &Value) -> Option<(String, String)> {
    match st(m, "signature") {
        "minisign" => Some(("ok".into(), tr("horizon_native.sig_minisign"))),
        "registry" => Some((String::new(), tr("horizon_native.sig_registry"))),
        _ if st(m, "kind") == "native" => Some(("warn".into(), tr("horizon_native.sig_unsigned"))),
        _ => None,
    }
}

fn source_label(m: &Value) -> String {
    tr(if st(m, "source") == "registry" {
        "horizon_native.from_registry"
    } else {
        "horizon_native.from_file"
    })
}

/// One mod in the tab (`modRow`).
pub fn row(m: &Value) -> RowSpec {
    let mut r = RowSpec::row(st(m, "file"), st(m, "name"));
    let mut badges: Vec<(String, String)> = signature_badge(m).into_iter().collect();
    let compat = &m["compat"];
    if compat.is_object() && st(compat, "state") != "ok" {
        badges.push((
            match st(compat, "state") {
                "warn" => "warn",
                "bad" => "bad",
                _ => "",
            }
            .into(),
            st(compat, "text").into(),
        ));
    }
    let update = &m["update"];
    let blocked = update.is_object() && !st(update, "blocked").is_empty();
    if update.is_object() {
        badges.push(if blocked {
            ("bad".into(), tr("hmods.update_blocked"))
        } else {
            (
                "accent".into(),
                tw("hmods.update_to", &[("version", st(update, "version"))]),
            )
        });
    }
    if !m["revoked"].is_null() && !st(m, "revoked").is_empty() {
        badges.push(("bad".into(), tr("horizon_native.revoked")));
    }
    let note = [
        st(m, "error"),
        st(m, "revoked"),
        if blocked { st(update, "blocked") } else { "" },
    ]
    .into_iter()
    .find(|x| !x.is_empty())
    .unwrap_or("");
    let hooks_text = if st(m, "kind") == "native" && !st(m, "horizon").is_empty() {
        let commit: String = st(m, "horizon").chars().take(7).collect();
        if m["hooks"].is_null() {
            tw("horizon_native.pin_note", &[("commit", &commit)])
        } else {
            tw(
                "horizon_native.hooks_note",
                &[("commit", &commit), ("hooks", &m["hooks"].to_string())],
            )
        }
    } else {
        String::new()
    };
    let meta = [
        source_label(m),
        st(m, "author").to_string(),
        m["size"]
            .as_f64()
            .filter(|s| *s > 0.0)
            .map(fmt_bytes)
            .unwrap_or_default(),
        hooks_text,
    ]
    .into_iter()
    .filter(|x| !x.is_empty())
    .collect::<Vec<_>>()
    .join(" · ");
    r.sub = meta;
    r.desc = note.to_string();
    r.badges = badges;
    r.thumb = st(m, "icon").to_string();
    if st(m, "kind") == "shader" {
        r.glyph = "sun".into();
    }
    // always set: it shows while the picture loads and when the fetch fails
    r.letter = st(m, "name")
        .chars()
        .next()
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_else(|| "?".into());
    if bo(m, "toggle") {
        r.toggle = if bo(m, "enabled") { "on" } else { "off" }.into();
        r.toggle_label = tw("horizon_native.turn_on", &[("name", st(m, "name"))]);
    }
    let name = st(m, "name");
    if update.is_object() && !blocked {
        r.acts.push(
            ActSpec::new("update", "", "ghost")
                .icon("download")
                .a11y(&tw("hmods.update_named", &[("name", name)])),
        );
    }
    r.acts.push(
        ActSpec::new("details", "", "ghost")
            .icon("info")
            .a11y(&tw("hmods.details_named", &[("name", name)])),
    );
    r.acts.push(
        ActSpec::new("reveal", "", "ghost")
            .icon("folder")
            .a11y(&tw("hmods.reveal_named", &[("name", name)])),
    );
    r.acts.push(
        ActSpec::new("remove", &tr("common.delete"), "ghost")
            .icon("trash-2")
            .a11y(&tw("horizon_native.remove_named", &[("name", name)])),
    );
    r
}

/// `modDetails(mod)`: the details dialog, as plain text blocks.
pub fn details(m: &Value) -> Ask {
    let mut blocks = vec![];
    if !st(m, "description").is_empty() {
        blocks.push(Block::Text {
            text: st(m, "description").into(),
            dim: true,
            warn: false,
        });
    }
    let commit: String = st(m, "horizon").chars().take(7).collect();
    let size = m["size"]
        .as_f64()
        .filter(|s| *s > 0.0)
        .map(fmt_bytes)
        .unwrap_or_default();
    let kv: Vec<(String, String)> = vec![
        (tr("hmods.version"), st(m, "version").into()),
        (tr("hmods.author"), st(m, "author").into()),
        (
            tr("hmods.source"),
            tr(if st(m, "source") == "registry" {
                "horizon_native.from_registry"
            } else {
                "horizon_native.from_file"
            }),
        ),
        (tr("hmods.size"), size),
        (tr("hmods.game"), st(m, "game").into()),
        (tr("hmods.mod_api"), st(m, "api").into()),
        (tr("hmods.side"), st(m, "side").into()),
        (tr("hmods.commit"), commit),
        (tr("hmods.fits"), st(&m["compat"], "text").into()),
        (tr("hmods.file"), st(m, "file").into()),
    ];
    let items: Vec<Item> = kv
        .into_iter()
        .filter(|(_, v)| !v.is_empty())
        .map(|(k, v)| Item {
            title: k,
            sub: v,
            notes: vec![],
            source: String::new(),
            project_id: String::new(),
        })
        .collect();
    blocks.push(Block::List {
        label: String::new(),
        items,
    });
    if !st(m, "sha256").is_empty() {
        blocks.push(Block::Text {
            text: "SHA-256".into(),
            dim: true,
            warn: false,
        });
        blocks.push(Block::Mono {
            text: st(m, "sha256").into(),
        });
    }
    let list = |label: String, key: &str, blocks: &mut Vec<Block>| {
        let a = al(m, key);
        if !a.is_empty() {
            blocks.push(Block::List {
                label,
                items: a
                    .iter()
                    .filter_map(Value::as_str)
                    .map(|t| Item {
                        title: t.into(),
                        sub: String::new(),
                        notes: vec![],
                        source: String::new(),
                        project_id: String::new(),
                    })
                    .collect(),
            });
        }
    };
    list(tr("hmods.may_do"), "permissions", &mut blocks);
    list(tr("hmods.lists_mods"), "requires", &mut blocks);
    Ask {
        title: st(m, "name").to_string(),
        blocks,
        buttons: vec![],
        has_confirm: false,
    }
}

/// The tab's state: the last `horizon_native_view`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Mods {
    pub view: Option<Value>,
    /// Failed load: the message (the page shows an error state with a retry).
    pub error: Option<String>,
    pub seq: u64,
}

impl Mods {
    /// `load()`: stale answers are ignored through the sequence number the caller took (`begin`).
    pub fn begin(&mut self) -> u64 {
        self.seq += 1;
        self.seq
    }
    pub fn load(
        &mut self,
        api: &dyn Api,
        instance_id: &str,
    ) -> Result<(), crate::bridge::ApiError> {
        let mine = self.begin();
        let r = api.call("horizon_native_view", vec![json!(instance_id)]);
        if mine != self.seq {
            return Ok(()); // a newer load started
        }
        match r {
            Ok(v) => {
                self.view = Some(v);
                self.error = None;
                Ok(())
            }
            Err(e) => {
                self.error = Some(e.message.clone());
                Err(e)
            }
        }
    }

    /// The banner for Java jars found here, and the sections (or the empty state).
    pub fn notices(&self) -> Vec<NoticeSpec> {
        let Some(v) = &self.view else { return vec![] };
        let java: Vec<&str> = al(v, "java_mods")
            .iter()
            .filter_map(Value::as_str)
            .collect();
        if java.is_empty() {
            return vec![];
        }
        vec![NoticeSpec {
            kind: "warning".into(),
            title: tc("horizon_native.java_found", java.len() as i64, &[]),
            body: java.join(", "),
            ..NoticeSpec::default()
        }]
    }

    pub fn rows(&self) -> Vec<RowSpec> {
        let Some(v) = &self.view else { return vec![] };
        let mods = al(v, "mods");
        if mods.is_empty() {
            // no button of its own: the header's Add mods is the one way in
            let mut r = RowSpec::row("empty", &tr("horizon_native.empty_title"));
            r.sub = tr("horizon_native.empty_body");
            return vec![r];
        }
        let mut out = vec![];
        for (kind, label) in SECTIONS {
            let mine: Vec<&Value> = mods.iter().filter(|m| st(m, "kind") == kind).collect();
            if !mine.is_empty() {
                out.push(RowSpec::header(&tr(label)));
                out.extend(mine.into_iter().map(row));
            }
        }
        out
    }

    pub fn find(&self, file: &str) -> Option<Value> {
        al(self.view.as_ref()?, "mods")
            .iter()
            .find(|m| st(m, "file") == file)
            .cloned()
    }
}

/// The toggle: `horizon_native_toggle`; on failure the toast and the page reloads from the backend (the caller always
/// reloads). Returns whether the call worked.
pub fn toggle(api: &dyn Api, ui: &dyn Ui, instance_id: &str, file: &str, on: bool) -> bool {
    match api.call(
        "horizon_native_toggle",
        vec![json!(instance_id), json!(file), json!(on)],
    ) {
        Ok(_) => true,
        Err(e) => {
            ui.toast(ToastKind::Error, &e.message);
            false
        }
    }
}

/// Delete: to the trash with an Undo (`restore_trash`). `reload` runs after the undo.
pub fn remove(
    api: std::sync::Arc<dyn Api>,
    ui: &dyn Ui,
    instance_id: &str,
    m: &Value,
    reload: std::sync::Arc<dyn Fn() + Send + Sync>,
) -> bool {
    match api.call(
        "horizon_native_remove",
        vec![json!(instance_id), json!(st(m, "file"))],
    ) {
        Ok(item) => {
            let (api2, id) = (api.clone(), item["id"].clone());
            ui.toast_action(
                ToastKind::Success,
                &tw("horizon_native.removed", &[("name", st(m, "name"))]),
                &tr("common.undo"),
                Box::new(move || {
                    if api2.call("restore_trash", vec![id]).is_ok() {
                        reload();
                    }
                }),
            );
            true
        }
        Err(e) => {
            ui.toast(ToastKind::Error, &e.message);
            false
        }
    }
}

pub fn reveal(api: &dyn Api, ui: &dyn Ui, instance_id: &str, file: &str) {
    if let Err(e) = api.call("horizon_reveal_mod", vec![json!(instance_id), json!(file)]) {
        fail(ui, &e);
    }
}

/// What `added(info)` decided.
#[derive(Debug, PartialEq)]
pub enum Added {
    /// The dialog was cancelled (`null`).
    Nothing,
    /// A pack: its review goes through `pack::run_pack_review`.
    Review(Value),
    /// A mod was added (toasted); reload the tab and the sets.
    Mod,
}

pub fn added(ui: &dyn Ui, info: &Value) -> Added {
    if info.is_null() {
        return Added::Nothing;
    }
    if !info["review"].is_null() {
        return Added::Review(info["review"].clone());
    }
    ui.toast(
        ToastKind::Success,
        &tw("horizon_native.added", &[("id", st(info, "id"))]),
    );
    Added::Mod
}

/// "Add file" / "Add folder": the backend opens its own picker and answers with what it added.
pub fn add_from_picker(api: &dyn Api, ui: &dyn Ui, instance_id: &str, call: &str) -> Added {
    match api.call(call, vec![json!(instance_id)]) {
        Ok(info) => added(ui, &info),
        Err(e) => {
            fail(ui, &e);
            Added::Nothing
        }
    }
}

/// A dropped file: (name, base64 of its bytes). `.jar` is a Java mod; anything not a Horizon mod file is refused with its name.
pub fn add_dropped(
    api: &dyn Api,
    ui: &dyn Ui,
    instance_id: &str,
    name: &str,
    base64: &str,
) -> Added {
    if name.to_lowercase().ends_with(".jar") {
        ui.toast(
            ToastKind::Error,
            &tw("hmods.java_dropped", &[("name", name)]),
        );
        return Added::Nothing;
    }
    if !is_mod_file(name) {
        ui.toast(
            ToastKind::Error,
            &tw("horizon_native.wrong_file", &[("name", name)]),
        );
        return Added::Nothing;
    }
    match api.call(
        "horizon_native_add_dropped",
        vec![json!(instance_id), json!(name), json!(base64)],
    ) {
        Ok(info) => added(ui, &info),
        Err(e) => {
            fail(ui, &e);
            Added::Nothing
        }
    }
}

/// The tab's header buttons: browse, add file, add folder, export. (`browse` links to Discover for this instance.)
pub fn header_acts() -> Vec<ActSpec> {
    vec![
        // one clear primary button; its menu holds Browse Horizon mods, Add file and Add folder (`add_menu`)
        ActSpec::new("add", &tr("instance_mods.add_mods"), "primary").icon("plus"),
        ActSpec::new("export", &tr("hmods.export_pack"), "secondary").icon("package"),
    ]
}

/// The VortexMC layout: with mods listed Add mods is not primary, so Rebuild is the page's one primary button.
pub fn quiet_acts(acts: Vec<ActSpec>, empty: bool) -> Vec<ActSpec> {
    acts.into_iter()
        .map(|mut a| {
            if a.id == "add" && !empty {
                a.kind = "secondary".into();
            }
            a
        })
        .collect()
}

/// The Add mods button's menu: (id, label) of the toolbar actions it stands for.
pub fn add_menu() -> Vec<(String, String)> {
    vec![
        ("browse".into(), tr("horizon_native.browse")),
        ("add-file".into(), tr("horizon_native.add_file")),
        ("add-folder".into(), tr("horizon_native.add_folder")),
    ]
}

pub fn browse_hash(instance_id: &str) -> String {
    format!(
        "#/discover?instance={}",
        crate::pages::discover::enc(instance_id)
    )
}

pub fn _tasks_marker(_: &dyn Tasks) -> BannerKind {
    BannerKind::Info
}

#[cfg(test)]
mod tests {
    use super::super::fx::{native_view, row as fxrow};
    use super::*;
    use crate::pages::port::testkit::*;
    use std::sync::Arc;

    #[test]
    fn mod_files_are_recognised_by_extension_case_insensitively() {
        for n in ["a.hmod", "B.HNMOD", "c.hpack", "d.hshader"] {
            assert!(is_mod_file(n), "{n}");
        }
        for n in ["a.jar", "a.zip", "hmod", "a.hmod.txt"] {
            assert!(!is_mod_file(n), "{n}");
        }
    }

    #[test]
    fn the_tab_groups_mods_by_kind_in_the_js_order() {
        crate::i18n::set_locale("en");
        let m = Mods {
            view: Some(native_view(json!({"state": "not_built"}))),
            ..Mods::default()
        };
        let rows = m.rows();
        let headers: Vec<&str> = rows
            .iter()
            .filter(|r| r.kind == "header")
            .map(|r| r.title.as_str())
            .collect();
        assert_eq!(headers, ["Content mod", "Native mod", "Shader pack"]);
        assert_eq!(rows[0].title, "Content mod");
        assert_eq!(rows[1].title, "Glow Blocks");
        let none = Mods {
            view: Some(json!({"mods": [], "java_mods": []})),
            ..Mods::default()
        };
        let e = none.rows();
        assert_eq!(e[0].title, "No Horizon mods yet");
        assert!(
            e[0].acts.is_empty(),
            "Add mods in the header is the one way in"
        );
        assert!(e[0].sub.contains(".hnmod"));
        // every way in is behind that one button, a local file included (no drag and drop needed)
        assert_eq!(
            add_menu().iter().map(|o| o.0.as_str()).collect::<Vec<_>>(),
            ["browse", "add-file", "add-folder"]
        );
        let java = Mods {
            view: Some(json!({"mods": [], "java_mods": ["sodium-0.6.jar", "lithium.jar"]})),
            ..Mods::default()
        };
        assert_eq!(java.notices()[0].title, "2 Java mods here will not run");
        assert_eq!(java.notices()[0].body, "sodium-0.6.jar, lithium.jar");
        assert_eq!(
            Mods {
                view: Some(json!({"mods": [], "java_mods": ["a.jar"]})),
                ..Mods::default()
            }
            .notices()[0]
                .title,
            "1 Java mod here will not run"
        );
    }

    #[test]
    fn a_row_shows_signature_compat_update_revoked_and_the_pin() {
        crate::i18n::set_locale("en");
        let lumen = row(&fxrow(
            "native",
            "lumen_hud",
            "lumen_hud",
            json!({"signature": "minisign"}),
        ));
        assert_eq!(
            lumen.badges,
            vec![("ok".to_string(), "Minisign verified".to_string())]
        );
        assert_eq!(
            lumen.sub,
            "Horizon registry · Someone · 4 kB · Made for commit a1b2c3d"
        );
        assert_eq!(
            (lumen.toggle.as_str(), lumen.toggle_label.as_str()),
            ("on", "Turn on lumen_hud")
        );
        let pocket = row(&fxrow(
            "native",
            "pocket_map",
            "pocket_map",
            json!({"source": "local", "signature": "unsigned", "error": "Could not read the manifest"}),
        ));
        assert_eq!(
            pocket.badges,
            vec![("warn".to_string(), "Unsigned".to_string())]
        );
        assert!(pocket.sub.starts_with("Added by you"));
        assert_eq!(pocket.desc, "Could not read the manifest");
        let hooks = row(&fxrow(
            "native",
            "fast_climb",
            "fast_climb",
            json!({"hooks": 2, "enabled": false}),
        ));
        assert!(hooks.sub.ends_with("Hook points 2 or newer"));
        assert_eq!(hooks.toggle, "off");
        let glow = row(&fxrow(
            "content",
            "glow_blocks",
            "Glow Blocks",
            json!({"signature": "unsigned",
            "update": {"version": "0.4.0", "blocked": null}, "compat": {"state": "warn", "text": "Made for 26.2"}, "revoked": "Taken down for malware"}),
        ));
        assert_eq!(
            glow.badges,
            vec![
                ("warn".to_string(), "Made for 26.2".to_string()),
                ("accent".to_string(), "Update to 0.4.0".to_string()),
                ("bad".to_string(), "Taken down".to_string())
            ]
        );
        assert_eq!(glow.desc, "Taken down for malware");
        assert_eq!(
            glow.acts.iter().map(|a| a.id.as_str()).collect::<Vec<_>>(),
            ["update", "details", "reveal", "remove"]
        );
        assert_eq!(glow.acts[0].a11y, "Update Glow Blocks");
        assert_eq!(glow.acts[3].a11y, "Delete Glow Blocks");
        let blocked = row(&fxrow(
            "content",
            "x",
            "X",
            json!({"signature": "unsigned", "update": {"version": "2", "blocked": "Signature mismatch"}}),
        ));
        assert_eq!(
            blocked.badges,
            vec![("bad".to_string(), "Update refused".to_string())]
        );
        assert_eq!(blocked.desc, "Signature mismatch");
        assert!(
            !blocked.acts.iter().any(|a| a.id == "update"),
            "a refused update cannot be applied"
        );
        let dusk = row(&fxrow(
            "shader",
            "dusk",
            "Dusk",
            json!({"toggle": false, "enabled": false}),
        ));
        assert_eq!(dusk.toggle, "", "shader packs have no switch");
        assert_eq!(
            dusk.badges,
            vec![(String::new(), "Registry-reviewed".to_string())]
        );
    }

    #[test]
    fn details_show_everything_as_text_and_the_hash() {
        crate::i18n::set_locale("en");
        let m = fxrow(
            "native",
            "lumen_hud",
            "lumen_hud",
            json!({"permissions": ["Compiled into the game."], "requires": ["core 1.0"], "api": "1", "mixins": ""}),
        );
        let a = details(&m);
        assert_eq!((a.title.as_str(), a.has_confirm), ("lumen_hud", false));
        assert!(
            matches!(&a.blocks[0], Block::Text { text, .. } if text == "An invented mod for trying the screens.")
        );
        let Block::List { items, .. } = &a.blocks[1] else {
            panic!()
        };
        let keys: Vec<&str> = items.iter().map(|i| i.title.as_str()).collect();
        assert_eq!(
            keys,
            [
                "Version",
                "Author",
                "Source",
                "Size",
                "Game version",
                "Mod API",
                "Runs on",
                "Horizon commit",
                "Compatibility",
                "File"
            ]
        );
        assert_eq!(items[7].sub, "a1b2c3d");
        assert!(a
            .blocks
            .iter()
            .any(|b| matches!(b, Block::Mono { text } if text.len() == 64)));
        assert!(a.blocks.iter().any(|b| matches!(b, Block::List { label, items } if label == "What it may do" && items[0].title == "Compiled into the game.")));
        assert!(a
            .blocks
            .iter()
            .any(|b| matches!(b, Block::List { label, .. } if label == "Mods it needs")));
    }

    #[test]
    fn toggle_remove_and_undo_use_the_backend_names() {
        crate::i18n::set_locale("en");
        let api = Arc::new(FakeApi::new());
        api.ok("horizon_native_toggle", json!(true));
        api.ok("horizon_native_remove", json!({"id": "trash-1"}));
        api.ok("restore_trash", json!(true));
        let ui = FakeUi::default();
        assert!(toggle(
            api.as_ref(),
            &ui,
            "i1",
            "horizon-native-mods/a.hnmod",
            false
        ));
        assert_eq!(
            api.calls("horizon_native_toggle"),
            vec![vec![
                json!("i1"),
                json!("horizon-native-mods/a.hnmod"),
                json!(false)
            ]]
        );
        let n = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let n2 = n.clone();
        assert!(remove(
            api.clone(),
            &ui,
            "i1",
            &json!({"file": "horizon-native-mods/a.hnmod", "name": "A"}),
            Arc::new(move || {
                n2.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            })
        ));
        assert_eq!(ui.toast_texts(), ["Moved A to the trash"]);
        let (label, undo) = ui.actions.lock().unwrap().remove(0);
        assert_eq!(label, "Undo");
        undo();
        assert_eq!(api.calls("restore_trash"), vec![vec![json!("trash-1")]]);
        assert_eq!(n.load(std::sync::atomic::Ordering::SeqCst), 1);
        api.set("horizon_native_toggle", Err(err("x", "locked")));
        assert!(!toggle(api.as_ref(), &ui, "i1", "f", true));
        assert_eq!(ui.toast_texts().last().unwrap(), "locked");
    }

    #[test]
    fn adding_a_file_a_folder_or_a_drop_follows_the_js() {
        crate::i18n::set_locale("en");
        let api = FakeApi::new();
        api.ok("horizon_native_add_file", json!(null));
        api.ok(
            "horizon_native_add_folder",
            json!({"id": "lumen_hud", "kind": "native", "version": "1.0.0"}),
        );
        api.ok(
            "horizon_native_add_dropped",
            json!({"review": {"handle": "h"}}),
        );
        let ui = FakeUi::default();
        assert_eq!(
            add_from_picker(&api, &ui, "i1", "horizon_native_add_file"),
            Added::Nothing
        );
        assert_eq!(
            add_from_picker(&api, &ui, "i1", "horizon_native_add_folder"),
            Added::Mod
        );
        assert_eq!(ui.toast_texts(), ["Added lumen_hud"]);
        assert_eq!(
            add_dropped(&api, &ui, "i1", "starter.hpack", "QUJD"),
            Added::Review(json!({"handle": "h"}))
        );
        assert_eq!(
            api.calls("horizon_native_add_dropped"),
            vec![vec![json!("i1"), json!("starter.hpack"), json!("QUJD")]]
        );
        assert_eq!(
            add_dropped(&api, &ui, "i1", "sodium.JAR", "x"),
            Added::Nothing
        );
        assert!(ui
            .toast_texts()
            .last()
            .unwrap()
            .starts_with("sodium.JAR is a Java mod, and Java mods do not run on Horizon."));
        assert_eq!(
            add_dropped(&api, &ui, "i1", "notes.txt", "x"),
            Added::Nothing
        );
        assert_eq!(
            ui.toast_texts().last().unwrap(),
            "notes.txt is not a Horizon mod file"
        );
        assert_eq!(
            api.calls("horizon_native_add_dropped").len(),
            1,
            "refused files are never sent to the backend"
        );
        assert_eq!(browse_hash("a b"), "#/discover?instance=a%20b");
        assert_eq!(
            header_acts()
                .iter()
                .map(|a| a.label.as_str())
                .collect::<Vec<_>>(),
            ["Add mods", "Export as .hpack"]
        );
    }

    #[test]
    fn a_stale_load_never_replaces_a_newer_one() {
        let api = FakeApi::new();
        api.ok(
            "horizon_native_view",
            native_view(json!({"state": "not_built"})),
        );
        let mut m = Mods::default();
        m.load(&api, "i1").unwrap();
        assert!(m.view.is_some() && m.find("horizon-native-mods/lumen_hud.hnmod").is_some());
        api.set("horizon_native_view", Err(err("x", "boom")));
        assert!(m.load(&api, "i1").is_err());
        assert_eq!(m.error.as_deref(), Some("boom"));
        let (a, b) = (m.begin(), m.begin());
        assert!(b > a);
    }

    #[test]
    fn nightly_instances_get_the_unmodified_note_and_the_way_across() {
        crate::i18n::set_locale("en");
        let (t, body, action) = nightly_note(&json!({"horizon_channel": "nightly"}));
        assert_eq!(t, "Nightly instances play unmodified Horizon");
        assert!(body.starts_with("Mods need a Native instance"));
        assert_eq!(action, "Convert to a new Native instance");
    }

    #[test]
    fn in_the_vortex_layout_add_mods_is_not_primary() {
        crate::i18n::set_locale("en");
        let a = quiet_acts(header_acts(), false);
        assert_eq!(
            a.iter()
                .map(|a| (a.id.as_str(), a.kind.as_str(), a.icon.as_str()))
                .collect::<Vec<_>>(),
            [
                ("add", "secondary", "plus"),
                ("export", "secondary", "package")
            ]
        );
        assert_eq!(quiet_acts(header_acts(), true)[0].kind, "primary");
    }
}
