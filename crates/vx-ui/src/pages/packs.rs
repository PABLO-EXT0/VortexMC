//! pages/packs.js and packs/{head,row,resource,shader}.js: one instance's resource packs and shader packs, in tabs.
//! `Packs` is a handle (cheap to clone) so an Undo toast can call back into it; the state lives behind a mutex that is
//! never held across a backend call. Everything about a pack came from the pack and is shown as plain text.

use super::content::parse_iso;
use super::port::*;
use crate::bridge::ApiError;
use crate::i18n::{t, t_count, t_with};
use crate::kit::format::{format_bytes, time_ago};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// The bridge's limit for a dropped file; the file picker has none of this.
pub const MAX_DROP: u64 = 128 * 1024 * 1024;
pub const FILTER_FROM: usize = 8;
pub const FILTER_DELAY_MS: u64 = 200;
pub const ROW_PX: f32 = 76.0;
pub const FLIP_MAX: usize = 60;
pub const NAME_MAX: usize = 60;
pub const THUMBS_MAX: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Resource,
    Shader,
}
impl Tab {
    pub fn kind(self) -> &'static str {
        match self {
            Tab::Resource => "resourcepack",
            Tab::Shader => "shader",
        }
    }
}

#[derive(Default)]
struct St {
    view: Option<Value>,
    tab: Option<Tab>,
    updates: HashMap<String, Value>,
    checked: bool,
    busy: bool,
    running: bool,
    offer: Option<Value>,
    asked: bool,
    thumbs: HashMap<String, Option<String>>,
}

pub struct Inner {
    api: Arc<dyn Api>,
    ui: Arc<dyn Ui>,
    tasks: Arc<dyn Tasks>,
    pub instance: Value,
    st: Mutex<St>,
}

#[derive(Clone)]
pub struct Packs(pub Arc<Inner>);

pub enum Mounted {
    Page(Packs),
    /// `instance.instance_not_found` with the API's message and a link back to all instances.
    NotFound {
        title: String,
        body: String,
    },
}

pub struct DroppedFile {
    pub name: String,
    pub size: u64,
    /// Reads the file (the base64 the bridge takes is made here).
    pub read: Box<dyn FnOnce() -> Result<Vec<u8>, String> + Send>,
}

pub fn base64(data: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for c in data.chunks(3) {
        let n = (c[0] as u32) << 16
            | (*c.get(1).unwrap_or(&0) as u32) << 8
            | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            if i <= c.len() {
                out.push(A[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

impl Packs {
    pub fn mount(
        api: Arc<dyn Api>,
        ui: Arc<dyn Ui>,
        tasks: Arc<dyn Tasks>,
        instance_id: &str,
        tab: Option<&str>,
    ) -> Mounted {
        let instance = match api.call("get_instance", vec![json!(instance_id)]) {
            Ok(i) => i,
            Err(e) => {
                return Mounted::NotFound {
                    title: t("instance.instance_not_found"),
                    body: e.message,
                }
            }
        };
        let st = St {
            tab: Some(if tab == Some("shader") {
                Tab::Shader
            } else {
                Tab::Resource
            }),
            ..St::default()
        };
        Mounted::Page(Packs(Arc::new(Inner {
            api,
            ui,
            tasks,
            instance,
            st: Mutex::new(st),
        })))
    }

    fn id(&self) -> Value {
        self.0.instance["id"].clone()
    }
    fn st(&self) -> std::sync::MutexGuard<'_, St> {
        self.0.st.lock().unwrap()
    }
    pub fn title(&self) -> String {
        t_with("packs.page_title", &[("name", s(&self.0.instance, "name"))])
    }
    pub fn tab(&self) -> Tab {
        self.st().tab.unwrap_or(Tab::Resource)
    }
    pub fn set_tab(&self, tab: Tab) {
        self.st().tab = Some(tab);
    }
    pub fn view(&self) -> Option<Value> {
        self.st().view.clone()
    }
    pub fn busy(&self) -> bool {
        self.st().busy
    }
    /// The game is running (`isActive(gameState)`): editing waits until it stops.
    pub fn set_running(&self, on: bool) {
        self.st().running = on;
    }
    pub fn can_edit(&self) -> bool {
        let s = self.st();
        !s.busy && !s.running
    }
    pub fn stop_game_note(&self) -> Option<String> {
        self.st().running.then(|| t("packs.stop_game"))
    }
    fn fail(&self, e: &ApiError) {
        self.0.ui.toast(ToastKind::Error, &e.message);
    }

    // ---- loading ----

    /// `packs_view`; then, once, the update check.
    pub fn load(&self) -> Result<(), ApiError> {
        let view = self.0.api.call("packs_view", vec![self.id()])?;
        let first = {
            let mut s = self.st();
            s.view = Some(view);
            !s.checked
        };
        if first {
            self.check_updates();
        }
        Ok(())
    }

    fn check_updates(&self) {
        let tracked = {
            let mut s = self.st();
            s.checked = true;
            let v = s.view.clone().unwrap_or(Value::Null);
            ["resource", "shader"]
                .iter()
                .any(|k| arr(&v, k).iter().any(|p| p["tracked"] == json!(true)))
        };
        if !tracked {
            return;
        }
        // an update check that fails only costs the button
        if let Ok(res) = self.0.api.call("check_pack_updates", vec![self.id()]) {
            let map: HashMap<String, Value> = arr(&res, "updates")
                .iter()
                .map(|u| (s(u, "path").to_string(), u.clone()))
                .collect();
            self.st().updates = map;
            if let Some(f) = arr(&res, "failed").first() {
                self.0.ui.toast(
                    ToastKind::Error,
                    &t_count(
                        "packs.check_failed",
                        arr(&res, "failed").len() as i64,
                        &[("message", s(f, "message"))],
                    ),
                );
            }
        }
    }

    fn reload(&self) {
        if let Err(e) = self.load() {
            self.fail(&e);
        }
    }

    fn act(&self, f: impl FnOnce() -> Result<(), ApiError>) {
        self.st().busy = true;
        if let Err(e) = f() {
            self.fail(&e);
        }
        self.st().busy = false;
        self.reload();
    }

    fn forget_updates(&self) {
        let mut s = self.st();
        s.updates.clear();
        s.checked = false;
    }

    /// Run a background task the page waits for; `done` hears its result on success.
    fn task(
        &self,
        start: impl FnOnce() -> Result<Value, ApiError>,
        done: impl FnOnce(Option<Value>),
    ) {
        self.st().busy = true;
        match start() {
            Ok(t_) => {
                let w = self.0.tasks.wait(s(&t_, "id"));
                if w.state == "error" {
                    self.0.ui.toast(
                        ToastKind::Error,
                        &w.error
                            .filter(|e| !e.is_empty())
                            .unwrap_or_else(|| t("common.that_did_not_work")),
                    );
                }
                if w.state == "done" {
                    self.forget_updates();
                    done(w.result);
                }
            }
            Err(e) => self.fail(&e),
        }
        self.st().busy = false;
        self.reload();
    }

    fn undo_toast(&self, message: &str, change: &str) {
        let (me, id) = (self.clone(), change.to_string());
        self.0.ui.toast_action(
            ToastKind::Success,
            message,
            &t("common.undo"),
            Box::new(move || me.undo(&id)),
        );
    }

    // ---- actions (the JS `actions` object) ----

    pub fn undo(&self, id: &str) {
        self.act(|| {
            self.0
                .api
                .call("undo_pack_change", vec![self.id(), json!(id)])?;
            self.forget_updates();
            self.0
                .ui
                .toast(ToastKind::Info, &t("instance_mods.change_undone"));
            Ok(())
        });
    }
    pub fn toggle(&self, pack_id: &str, on: bool) {
        self.act(|| {
            self.0
                .api
                .call(
                    "set_pack_enabled",
                    vec![self.id(), json!(pack_id), json!(on)],
                )
                .map(|_| ())
        });
    }
    pub fn remove(&self, pack: &Value) {
        self.act(|| {
            let id = self
                .0
                .api
                .call("remove_pack", vec![self.id(), json!(s(pack, "id"))])?;
            self.undo_toast(
                &t_with("packs.removed", &[("title", s(pack, "title"))]),
                id.as_str().unwrap_or(""),
            );
            Ok(())
        });
    }
    pub fn update(&self, pack: &Value) {
        let title = s(pack, "title").to_string();
        self.task(
            || {
                self.0
                    .api
                    .call("update_packs", vec![self.id(), json!([s(pack, "id")])])
            },
            |r| {
                if let Some(c) = r.as_ref().and_then(|r| r["change_id"].as_str()) {
                    self.undo_toast(&t_with("packs.updated", &[("title", &title)]), c);
                }
            },
        );
    }
    pub fn update_all(&self) {
        self.task(
            || self.0.api.call("update_packs", vec![self.id(), json!([])]),
            |r| {
                let Some(r) = r else { return };
                if let Some(c) = r["change_id"].as_str() {
                    self.undo_toast(
                        &t_count("packs.updated_all", r["updated"].as_i64().unwrap_or(0), &[]),
                        c,
                    );
                }
                if let Some(first) = arr(&r, "skipped").first() {
                    self.0.ui.toast(
                        ToastKind::Error,
                        &t_count(
                            "packs.skipped",
                            arr(&r, "skipped").len() as i64,
                            &[("message", s(first, "reason"))],
                        ),
                    );
                }
            },
        );
    }
    /// The versions drawer's Switch: `switch_pack_version(instance, pack, version, force)`.
    pub fn switch_version(&self, pack: &Value, version: &Value) {
        let title = s(pack, "title").to_string();
        let number = if s(version, "number").is_empty() {
            s(version, "name")
        } else {
            s(version, "number")
        }
        .to_string();
        self.task(
            || {
                self.0.api.call(
                    "switch_pack_version",
                    vec![
                        self.id(),
                        json!(s(pack, "id")),
                        json!(s(version, "id")),
                        json!(version["compatible"] != json!(true)),
                    ],
                )
            },
            |r| {
                if let Some(c) = r.as_ref().and_then(|r| r["change_id"].as_str()) {
                    self.undo_toast(
                        &t_with(
                            "instance_mods.title_is_now_number",
                            &[("title", &title), ("number", &number)],
                        ),
                        c,
                    );
                }
            },
        );
    }
    /// A new order is shown at once; a refusal puts the real list back.
    pub fn reorder(&self, ids: &[String], moved_title: &str, position: usize) {
        {
            let mut s_ = self.st();
            if let Some(v) = s_.view.as_mut() {
                let by: HashMap<String, Value> = arr(v, "resource")
                    .iter()
                    .map(|r| (s(r, "id").to_string(), r.clone()))
                    .collect();
                let rest: Vec<Value> = arr(v, "resource")
                    .iter()
                    .filter(|r| r["enabled"] != json!(true))
                    .cloned()
                    .collect();
                let head: Vec<Value> = ids.iter().filter_map(|i| by.get(i).cloned()).collect();
                v["resource"] = Value::Array(head.into_iter().chain(rest).collect());
            }
        }
        self.0.ui.announce(&t_count(
            "packs.moved",
            ids.len() as i64,
            &[("title", moved_title), ("position", &position.to_string())],
        ));
        if let Err(e) = self
            .0
            .api
            .call("reorder_packs", vec![self.id(), json!(ids)])
        {
            self.fail(&e);
            self.reload();
        }
    }
    pub fn set_active(&self, pack_id: &str) {
        self.act(|| {
            self.0
                .api
                .call("set_active_shader", vec![self.id(), json!(pack_id)])
                .map(|_| ())
        });
    }
    pub fn install_engine(&self) {
        self.task(
            || self.0.api.call("install_shader_engine", vec![self.id()]),
            |_| {
                self.0
                    .ui
                    .toast(ToastKind::Success, &t("packs.engine_added"))
            },
        );
    }
    pub fn preset_save(&self, name: &str) {
        self.act(|| {
            self.0
                .api
                .call("save_shader_preset", vec![self.id(), json!(name)])
                .map(|_| ())
        });
    }
    pub fn preset_apply(&self, preset: &Value) {
        self.act(|| {
            self.0.api.call(
                "apply_shader_preset",
                vec![self.id(), json!(s(preset, "id"))],
            )?;
            let me = self.clone();
            self.0.ui.toast_action(
                ToastKind::Success,
                &t_with("packs.preset_applied", &[("name", s(preset, "name"))]),
                &t("common.undo"),
                Box::new(move || me.preset_restore()),
            );
            Ok(())
        });
    }
    pub fn preset_restore(&self) {
        self.act(|| {
            self.0
                .api
                .call("restore_shader_preset", vec![self.id()])
                .map(|_| ())
        });
    }
    pub fn preset_remove(&self, preset: &Value) {
        self.act(|| {
            self.0
                .api
                .call(
                    "delete_shader_preset",
                    vec![self.id(), json!(s(preset, "id"))],
                )
                .map(|_| ())
        });
    }

    // ---- adding files ----

    fn added(&self, info: &Value, kind: &str) {
        if info.is_null() {
            return;
        }
        let engine = {
            let s_ = self.st();
            s_.view
                .as_ref()
                .is_some_and(|v| !s(&v["engine"], "engine").is_empty())
        };
        let msg = t_with("packs.added", &[("title", s(info, "title"))]);
        if engine || kind != "shader" {
            let (me, id) = (self.clone(), s(info, "id").to_string());
            let (label, run): (String, Box<dyn FnOnce() + Send>) = if kind == "shader" {
                (t("packs.use"), Box::new(move || me.set_active(&id)))
            } else {
                (t("packs.turn_on"), Box::new(move || me.toggle(&id, true)))
            };
            self.0
                .ui
                .toast_action(ToastKind::Success, &msg, &label, run);
        } else {
            self.0.ui.toast(ToastKind::Success, &msg);
        }
    }

    /// "Add a file": the native picker is the backend's.
    pub fn add_file(&self) {
        let kind = self.tab().kind();
        self.act(|| {
            let info = self
                .0
                .api
                .call("add_pack_file", vec![self.id(), json!(kind)])?;
            self.added(&info, kind);
            Ok(())
        });
    }

    /// Files dropped on the page (only when editing is possible).
    pub fn take_files(&self, files: Vec<DroppedFile>) {
        if !self.can_edit() {
            return;
        }
        let kind = self.tab().kind();
        for f in files {
            if f.size > MAX_DROP {
                self.0.ui.toast(
                    ToastKind::Error,
                    &t_with("packs.drop_too_large", &[("name", &f.name)]),
                );
                continue;
            }
            let res = (f.read)()
                .map_err(|_| ApiError {
                    code: "error".into(),
                    message: t("horizon_native.read_failed"),
                    details: json!({}),
                })
                .and_then(|bytes| {
                    self.0.api.call(
                        "add_pack_dropped",
                        vec![self.id(), json!(kind), json!(f.name), json!(base64(&bytes))],
                    )
                });
            match res {
                Ok(info) => self.added(&info, kind),
                Err(e) => self.fail(&e),
            }
        }
        self.reload();
    }

    // ---- the shader engine offer (asked once) ----

    pub fn ensure_offer(&self) -> Option<Value> {
        let (ask, iris) = {
            let mut s_ = self.st();
            let Some(v) = s_.view.clone() else {
                return None;
            };
            let missing = s(&v["engine"], "state") != "ready";
            let iris = s(&v["engine"], "offer") == "iris";
            if missing && !s_.asked {
                s_.asked = true;
                (true, iris)
            } else {
                (false, iris)
            }
        };
        if ask {
            let r = self.0.api.call("shader_engine_offer", vec![self.id()]);
            let mut s_ = self.st();
            match r {
                Ok(o) => s_.offer = Some(o),
                Err(_) if iris => s_.offer = Some(json!({"available": true, "version": ""})),
                Err(_) => {}
            }
        }
        self.st().offer.clone()
    }

    // ---- thumbnails: `pack_thumbnail` returns a data URL or null; kept for this page's life, bounded ----

    pub fn thumbnail(&self, pack: &Value) -> Option<String> {
        if !matches!(&pack["icon"], Value::Bool(true) | Value::String(_))
            || pack["icon"] == json!("")
        {
            return None;
        }
        let key = format!(
            "{}|{}|{}",
            s(&self.0.instance, "id"),
            s(pack, "id"),
            pack["size"]
        );
        if let Some(c) = self.st().thumbs.get(&key) {
            return c.clone();
        }
        let url = self
            .0
            .api
            .call("pack_thumbnail", vec![self.id(), json!(s(pack, "id"))])
            .ok()
            .and_then(|v| v.as_str().map(String::from));
        let mut s_ = self.st();
        if s_.thumbs.len() >= THUMBS_MAX {
            s_.thumbs.clear(); // bounded: a page with thousands of packs re-asks the backend, which has them on disk
        }
        s_.thumbs.insert(key, url.clone());
        url
    }

    /// Leaving the page frees its pictures.
    pub fn leave(&self) {
        self.st().thumbs.clear();
    }

    // ---- view models ----

    pub fn update_for(&self, pack_id: &str) -> Option<Value> {
        self.st().updates.get(pack_id).cloned()
    }

    pub fn head(&self, title: String, count: String, tab: Tab) -> Head {
        let s_ = self.st();
        let v = s_.view.clone().unwrap_or(Value::Null);
        let mine = s_
            .updates
            .values()
            .filter(|u| s(u, "kind") == tab.kind())
            .count();
        let last = arr(&v, "history").first().map(|l| {
            (
                format!(
                    "{} · {}",
                    s(l, "label"),
                    time_ago(l["time"].as_i64().unwrap_or(0), now(), 0)
                ),
                s(l, "id").to_string(),
            )
        });
        Head {
            title,
            count,
            update_all: (mine > 0).then(|| {
                t_count(
                    "instance_mods.update_all_pending",
                    mine as i64,
                    &[("pending", &mine.to_string())],
                )
            }),
            last,
            browse: format!(
                "#/discover?instance={}&kind={}",
                super::discover::enc(s(&self.0.instance, "id")),
                tab.kind()
            ),
        }
    }

    /// Resource tab: (on list, available list) and the count line.
    pub fn resource_view(&self, filter: &str) -> ResourceView {
        let v = self.view().unwrap_or(Value::Null);
        let all = arr(&v, "resource");
        let on: Vec<Value> = all
            .iter()
            .filter(|p| p["enabled"] == json!(true))
            .cloned()
            .collect();
        let off_all: Vec<Value> = all
            .iter()
            .filter(|p| p["enabled"] != json!(true))
            .cloned()
            .collect();
        let q = filter.trim().to_lowercase();
        let off: Vec<Value> = off_all
            .iter()
            .filter(|p| {
                q.is_empty()
                    || format!("{} {} {}", s(p, "title"), s(p, "file"), s(p, "description"))
                        .to_lowercase()
                        .contains(&q)
            })
            .cloned()
            .collect();
        ResourceView {
            count: if all.is_empty() {
                t("packs.none_yet")
            } else {
                t_count(
                    "packs.count_on",
                    all.len() as i64,
                    &[("on", &on.len().to_string())],
                )
            },
            empty: all.is_empty(),
            show_filter: off_all.len() > FILTER_FROM,
            no_match: !off_all.is_empty() && off.is_empty(),
            on,
            off,
        }
    }

    /// Where a pack lands when moved to index `to` of the on list (arrows, Alt+Up/Down, a drop). None: nothing to do.
    pub fn move_order(&self, pack_id: &str, to: isize) -> Option<(Vec<String>, String, usize)> {
        if !self.can_edit() {
            return None;
        }
        let v = self.view()?;
        let on: Vec<&Value> = arr(&v, "resource")
            .iter()
            .filter(|p| p["enabled"] == json!(true))
            .collect();
        let from = on.iter().position(|p| s(p, "id") == pack_id)?;
        if to < 0 || to as usize >= on.len() || to as usize == from {
            return None;
        }
        let mut ids: Vec<String> = on.iter().map(|p| s(p, "id").to_string()).collect();
        let x = ids.remove(from);
        ids.insert(to as usize, x);
        Some((ids, s(on[from], "title").to_string(), to as usize + 1))
    }

    /// Shader tab: the active pack first, the engine banner, presets.
    pub fn shader_view(&self) -> ShaderView {
        let v = self.view().unwrap_or(Value::Null);
        let horizon = s(&v, "type") == "horizon";
        let missing = s(&v["engine"], "state") != "ready";
        let active = arr(&v, "shader")
            .iter()
            .find(|p| p["active"] == json!(true))
            .cloned();
        let mut sorted: Vec<Value> = arr(&v, "shader").to_vec();
        sorted.sort_by_key(|p| std::cmp::Reverse(p["active"] == json!(true)));
        let engine = &v["engine"];
        let offer = self.st().offer.clone();
        let edit = self.can_edit();
        let banner = missing.then(|| {
            let back = Action::OpenInstance(format!(
                "#/instance?id={}",
                super::discover::enc(s(&self.0.instance, "id"))
            ));
            if s(engine, "state") == "off" {
                let name = if s(engine, "engine") == "iris" {
                    t("packs.iris")
                } else {
                    t("packs.optifine")
                };
                EngineBanner {
                    title: t_with("packs.engine_off_title", &[("name", &name)]),
                    body: t("packs.engine_off_body"),
                    actions: vec![back],
                }
            } else if s(engine, "offer") == "loader" {
                EngineBanner {
                    title: t("packs.no_engine_title"),
                    body: t("packs.need_loader_body"),
                    actions: vec![back],
                }
            } else if s(engine, "offer") == "optifine" {
                EngineBanner {
                    title: t("packs.no_engine_title"),
                    body: t("packs.need_optifine_body"),
                    actions: vec![Action::OpenPage(
                        offer
                            .as_ref()
                            .map_or(String::new(), |o| s(o, "optifine_url").into()),
                    )],
                }
            } else {
                let none = offer
                    .as_ref()
                    .is_some_and(|o| o["available"] != json!(true));
                EngineBanner {
                    title: t("packs.no_engine_title"),
                    body: if none {
                        s(offer.as_ref().unwrap(), "reason").into()
                    } else {
                        t("packs.need_iris_body")
                    },
                    actions: if none {
                        vec![]
                    } else {
                        vec![Action::InstallIris {
                            label: match offer
                                .as_ref()
                                .map(|o| s(o, "version"))
                                .filter(|x| !x.is_empty())
                            {
                                Some(ver) => {
                                    t_with("packs.install_iris_version", &[("version", ver)])
                                }
                                None => t("packs.install_iris"),
                            },
                            busy: offer.is_none(),
                            disabled: offer.is_none() || !edit,
                        }]
                    },
                }
            }
        });
        ShaderView {
            count: match &active {
                Some(a) => t_with("packs.active_is", &[("title", s(a, "title"))]),
                None if !arr(&v, "shader").is_empty() => t("packs.no_active"),
                None => t("packs.none_yet"),
            },
            engine_banner: banner,
            elsewhere: (!s(&v, "active").is_empty() && v["active_listed"] != json!(true))
                .then(|| t_with("packs.active_elsewhere", &[("pack", s(&v, "active"))])),
            horizon_note: horizon.then(|| t("packs.horizon_shader_note")),
            active,
            empty: arr(&v, "shader").is_empty(),
            empty_body: if horizon {
                t("packs.empty_shader_horizon")
            } else {
                t("packs.empty_shader_body")
            },
            drop_hint: if horizon {
                t("packs.drop_hint_hshader")
            } else {
                t("packs.drop_hint")
            },
            rows: sorted,
            engine_ok: !s(engine, "engine").is_empty(),
            horizon,
            presets: (!arr(&v, "shader").is_empty() && !missing).then(|| PresetsView {
                list: arr(&v, "presets").to_vec(),
                previous: v
                    .get("previous")
                    .and_then(Value::as_str)
                    .filter(|p| !p.is_empty())
                    .map(|p| {
                        if p == "off" {
                            t("packs.previous_off")
                        } else {
                            t_with("packs.previous", &[("pack", p)])
                        }
                    }),
                hint: if s(&v, "active").is_empty() {
                    t("packs.pick_first")
                } else {
                    t_with("packs.saves_active", &[("pack", s(&v, "active"))])
                },
                can_save: edit && !s(&v, "active").is_empty(),
            }),
        }
    }

    /// Save-preset name: trimmed, empty means nothing happens (Enter or the button).
    pub fn save_preset_named(&self, raw: &str) -> bool {
        let name: String = raw.trim().chars().take(NAME_MAX).collect();
        if name.is_empty() {
            return false;
        }
        self.preset_save(&name);
        true
    }
}

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

#[derive(Debug, Clone, PartialEq)]
pub struct Head {
    pub title: String,
    pub count: String,
    pub update_all: Option<String>,
    /// (label · time ago, change id) of the last undoable change.
    pub last: Option<(String, String)>,
    pub browse: String,
}

pub struct ResourceView {
    pub count: String,
    pub empty: bool,
    pub show_filter: bool,
    pub no_match: bool,
    pub on: Vec<Value>,
    pub off: Vec<Value>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    OpenInstance(String),
    OpenPage(String),
    InstallIris {
        label: String,
        busy: bool,
        disabled: bool,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct EngineBanner {
    pub title: String,
    pub body: String,
    pub actions: Vec<Action>,
}

pub struct PresetsView {
    pub list: Vec<Value>,
    pub previous: Option<String>,
    pub hint: String,
    pub can_save: bool,
}

pub struct ShaderView {
    pub count: String,
    pub engine_banner: Option<EngineBanner>,
    pub elsewhere: Option<String>,
    pub horizon_note: Option<String>,
    pub active: Option<Value>,
    pub empty: bool,
    pub empty_body: String,
    pub drop_hint: String,
    pub rows: Vec<Value>,
    pub engine_ok: bool,
    pub horizon: bool,
    pub presets: Option<PresetsView>,
}

// ---- row.js ----

#[derive(Debug, Clone, PartialEq)]
pub struct Badge {
    pub text: String,
    /// "", "warn", "bad"
    pub kind: &'static str,
    pub tip: String,
}

/// The line under a pack: "version · size · Folder".
pub fn pack_sub(p: &Value) -> String {
    [
        s(p, "version").to_string(),
        p.get("size")
            .and_then(Value::as_f64)
            .filter(|n| *n > 0.0)
            .map_or(String::new(), |n| format_bytes(n, true)),
        if p["folder"] == json!(true) {
            t("packs.folder")
        } else {
            String::new()
        },
    ]
    .into_iter()
    .filter(|x| !x.is_empty())
    .collect::<Vec<_>>()
    .join(" · ")
}

pub fn compat_badge(p: &Value, view: &Value) -> Option<Badge> {
    let key = match s(p, "compat") {
        "old" => "packs.compat_old",
        "new" => "packs.compat_new",
        _ => return None,
    };
    Some(Badge {
        text: t(key),
        kind: "warn",
        tip: t_with(
            "packs.compat_detail",
            &[
                (
                    "formats",
                    &p["formats"].to_string().trim_matches('"').to_string(),
                ),
                (
                    "format",
                    &view["format"]
                        .as_i64()
                        .map_or(String::new(), |f| f.to_string()),
                ),
                ("version", s(view, "mc_version")),
            ],
        ),
    })
}

/// The badges after the title: damaged or compatibility, source (unless it came by hand), provenance.
pub fn pack_badges(p: &Value, view: &Value) -> Vec<Badge> {
    let mut out = vec![];
    if !s(p, "problem").is_empty() {
        out.push(Badge {
            text: t("instance_mods_row.damaged"),
            kind: "bad",
            tip: s(p, "problem").into(),
        });
    } else if let Some(b) = compat_badge(p, view) {
        out.push(b);
    }
    if s(&p["prov"], "state") != "manual" {
        out.push(Badge {
            text: source_text(s(p, "source")),
            kind: "",
            tip: String::new(),
        });
    }
    if let Some(b) = provenance(&p["prov"]) {
        out.push(b);
    }
    out
}

fn source_text(src: &str) -> String {
    match src {
        "modrinth" => t("common.modrinth"),
        "curseforge" => t("common.curseforge"),
        "registry" => t("packs.source_registry"),
        "manual" => t("instance_mods_row.added_by_hand"),
        o => o.into(),
    }
}

/// instance/mods_row.js `provenanceBadge(prov, {quiet: true})`: a good result is only a mark.
pub fn provenance(prov: &Value) -> Option<Badge> {
    let (label, kind) = match s(prov, "state") {
        "verified" => (t("instance_mods_row.hash_verified"), "ok"),
        "modified" => (t("instance_mods_row.modified_since_install"), "warn"),
        "unverified" => (t("instance_mods_row.no_hash_to_check"), ""),
        "manual" => (
            t("instance_mods_row.not_from_modrinth_or_curseforge"),
            "warn",
        ),
        _ => return None,
    };
    Some(Badge {
        text: label,
        kind: if kind == "ok" { "" } else { kind },
        tip: s(prov, "reason").into(),
    })
}

/// Whether the pack can change version: tracked, from a site, and the page offers the drawer.
pub fn can_switch(p: &Value, has_drawer: bool) -> bool {
    p["tracked"] == json!(true)
        && has_drawer
        && ["modrinth", "curseforge"].contains(&s(p, "source"))
}

#[allow(dead_code)]
fn _iso(s_: &str) -> Option<i64> {
    parse_iso(s_)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pages::port::testkit::*;

    struct H {
        api: Arc<FakeApi>,
        ui: Arc<FakeUi>,
        tasks: Arc<FakeTasks>,
        p: Packs,
    }

    fn pack(id: &str, enabled: bool, extra: Value) -> Value {
        let mut p = json!({"id":id,"title":format!("Pack {id}"),"enabled":enabled,"file":format!("{id}.zip"),"description":"","version":"1.0","size":2048,"tracked":false,"source":"manual","prov":{"state":"manual"},"compat":"","icon":false,"active":false});
        for (k, v) in extra.as_object().unwrap() {
            p[k] = v.clone();
        }
        p
    }
    fn view(resource: Vec<Value>, shader: Vec<Value>, extra: Value) -> Value {
        let mut v = json!({"resource":resource,"shader":shader,"history":[],"presets":[],"previous":"","active":"","active_listed":true,"type":"java","mc_version":"1.21.1","format":34,"loader":"fabric",
            "engine":{"state":"ready","engine":"iris","offer":""}});
        for (k, x) in extra.as_object().unwrap() {
            v[k] = x.clone();
        }
        v
    }
    fn page(v: Value) -> H {
        crate::i18n::set_locale("en");
        let (api, ui, tasks) = (
            Arc::new(FakeApi::new()),
            Arc::new(FakeUi::default()),
            Arc::new(FakeTasks::done()),
        );
        api.ok(
            "get_instance",
            json!({"id":"i1","name":"Alpha","mc_version":"1.21.1"}),
        );
        api.ok("packs_view", v);
        api.ok("check_pack_updates", json!({"updates":[],"failed":[]}));
        let Mounted::Page(p) = Packs::mount(api.clone(), ui.clone(), tasks.clone(), "i1", None)
        else {
            panic!()
        };
        p.load().unwrap();
        H { api, ui, tasks, p }
    }

    #[test]
    fn missing_instance_shows_the_not_found_state() {
        let api = Arc::new(FakeApi::new());
        api.on("get_instance", Err(err("not_found", "No such instance.")));
        let m = Packs::mount(
            api,
            Arc::new(FakeUi::default()),
            Arc::new(FakeTasks::done()),
            "x",
            Some("shader"),
        );
        assert!(matches!(m, Mounted::NotFound { body, .. } if body == "No such instance."));
    }

    #[test]
    fn update_check_marks_rows_and_reports_failures() {
        crate::i18n::set_locale("en");
        let (api, ui, tasks) = (
            Arc::new(FakeApi::new()),
            Arc::new(FakeUi::default()),
            Arc::new(FakeTasks::done()),
        );
        api.ok("get_instance", json!({"id":"i1","name":"Alpha"}));
        api.ok(
            "packs_view",
            view(
                vec![pack("a", true, json!({"tracked":true}))],
                vec![],
                json!({}),
            ),
        );
        api.ok("check_pack_updates", json!({"updates":[{"path":"a","kind":"resourcepack","version":"2.0"}],"failed":[{"message":"x"},{"message":"y"}]}));
        let Mounted::Page(p) = Packs::mount(api.clone(), ui.clone(), tasks, "i1", Some("shader"))
        else {
            panic!()
        };
        assert_eq!(p.tab(), Tab::Shader);
        p.load().unwrap();
        p.load().unwrap();
        assert_eq!(api.calls("check_pack_updates").len(), 1);
        assert_eq!(p.update_for("a").unwrap()["version"], "2.0");
        assert!(ui.toast_texts()[0].contains('x'));
        assert!(p
            .head("T".into(), "C".into(), Tab::Resource)
            .update_all
            .is_some());
        assert!(p
            .head("T".into(), "C".into(), Tab::Shader)
            .update_all
            .is_none());
    }

    #[test]
    fn remove_offers_undo_and_undo_calls_the_backend() {
        let h = page(view(vec![pack("a", true, json!({}))], vec![], json!({})));
        h.api.ok("remove_pack", json!("chg1"));
        h.api.ok("undo_pack_change", json!(true));
        h.p.remove(&pack("a", true, json!({})));
        assert_eq!(h.api.calls("remove_pack")[0], vec![json!("i1"), json!("a")]);
        let (label, run) = h.ui.actions.lock().unwrap().pop().unwrap();
        assert_eq!(label, "Undo");
        run();
        assert_eq!(
            h.api.calls("undo_pack_change")[0],
            vec![json!("i1"), json!("chg1")]
        );
        assert!(h
            .ui
            .toast_texts()
            .iter()
            .any(|x| x == &t("instance_mods.change_undone")));
        assert_eq!(
            h.api.calls("packs_view").len(),
            3,
            "each action reloads the view"
        );
    }

    #[test]
    fn a_failed_action_toasts_and_reloads() {
        let h = page(view(vec![pack("a", false, json!({}))], vec![], json!({})));
        h.api
            .on("set_pack_enabled", Err(err("busy", "The game is running.")));
        h.p.toggle("a", true);
        assert_eq!(h.ui.toast_texts(), ["The game is running."]);
        assert!(!h.p.busy());
        assert_eq!(
            h.api.calls("set_pack_enabled")[0],
            vec![json!("i1"), json!("a"), json!(true)]
        );
    }

    #[test]
    fn reorder_is_shown_at_once_and_a_refusal_reloads() {
        let h = page(view(
            vec![
                pack("a", true, json!({})),
                pack("b", true, json!({})),
                pack("c", false, json!({})),
            ],
            vec![],
            json!({}),
        ));
        let (ids, title, pos) = h.p.move_order("b", 0).unwrap();
        assert_eq!(
            (ids.clone(), title.as_str(), pos),
            (vec!["b".to_string(), "a".to_string()], "Pack b", 1)
        );
        assert!(
            h.p.move_order("a", -1).is_none()
                && h.p.move_order("a", 2).is_none()
                && h.p.move_order("zz", 0).is_none()
        );
        h.api.on("reorder_packs", Err(err("busy", "no")));
        h.p.reorder(&ids, "Pack b", 1);
        assert_eq!(
            h.api.calls("reorder_packs")[0],
            vec![json!("i1"), json!(["b", "a"])]
        );
        assert_eq!(h.ui.toast_texts(), ["no"]);
        assert_eq!(h.api.calls("packs_view").len(), 2);
        h.p.set_running(true);
        assert!(
            h.p.move_order("a", 1).is_none(),
            "no editing while the game runs"
        );
        assert!(h.p.stop_game_note().is_some());
    }

    #[test]
    fn resource_view_splits_on_off_and_filters_the_available_list() {
        let mut list = vec![pack("a", true, json!({}))];
        for i in 0..9 {
            list.push(pack(
                &format!("o{i}"),
                false,
                json!({"description": if i == 3 { "Sunny" } else { "" }}),
            ));
        }
        let h = page(view(list, vec![], json!({})));
        let v = h.p.resource_view("");
        assert_eq!((v.on.len(), v.off.len(), v.show_filter), (1, 9, true));
        assert!(v.count.contains("10") && v.count.contains('1'));
        let v = h.p.resource_view(" sunny ");
        assert_eq!(v.off.len(), 1);
        assert!(h.p.resource_view("zzz").no_match);
    }

    #[test]
    fn switching_versions_forces_an_incompatible_one_and_offers_undo() {
        let h = page(view(
            vec![pack("a", true, json!({"tracked":true}))],
            vec![],
            json!({}),
        ));
        h.api.ok("switch_pack_version", json!({"id":"t1"}));
        h.tasks
            .set("t1", "done", None, Some(json!({"change_id":"c9"})));
        h.p.switch_version(
            &pack("a", true, json!({})),
            &json!({"id":"v2","number":"2.0","compatible":false}),
        );
        assert_eq!(
            h.api.calls("switch_pack_version")[0],
            vec![json!("i1"), json!("a"), json!("v2"), json!(true)]
        );
        assert!(h.ui.toast_texts()[0].contains("2.0"));
        assert_eq!(h.ui.actions.lock().unwrap().len(), 1);
    }

    #[test]
    fn update_all_reports_skipped() {
        let h = page(view(
            vec![pack("a", true, json!({"tracked":true}))],
            vec![],
            json!({}),
        ));
        h.api.ok("update_packs", json!({"id":"t1"}));
        h.tasks.set(
            "t1",
            "done",
            None,
            Some(json!({"change_id":"c1","updated":2,"skipped":[{"reason":"incompatible"}]})),
        );
        h.p.update_all();
        assert_eq!(h.api.calls("update_packs")[0], vec![json!("i1"), json!([])]);
        let toasts = h.ui.toast_texts();
        assert!(
            toasts[0].contains('2') && toasts[1].contains("incompatible"),
            "{toasts:?}"
        );
    }

    #[test]
    fn engine_banner_and_offer_are_asked_once() {
        let h = page(view(
            vec![],
            vec![pack("s", false, json!({}))],
            json!({"engine":{"state":"missing","engine":"","offer":"iris"}}),
        ));
        h.api.on("shader_engine_offer", Err(err("network", "x")));
        let o = h.p.ensure_offer().unwrap();
        assert_eq!(o["available"], true);
        h.p.ensure_offer();
        assert_eq!(h.api.calls("shader_engine_offer").len(), 1, "asked once");
        let b = h.p.shader_view().engine_banner.unwrap();
        assert!(matches!(
            &b.actions[0],
            Action::InstallIris {
                busy: false,
                disabled: false,
                ..
            }
        ));
        let h = page(view(
            vec![],
            vec![],
            json!({"engine":{"state":"missing","engine":"","offer":"optifine"}}),
        ));
        h.api.ok(
            "shader_engine_offer",
            json!({"available":true,"optifine_url":"https://optifine.net"}),
        );
        h.p.ensure_offer();
        assert_eq!(
            h.p.shader_view().engine_banner.unwrap().actions,
            vec![Action::OpenPage("https://optifine.net".into())]
        );
        let h = page(view(
            vec![],
            vec![],
            json!({"engine":{"state":"off","engine":"optifine","offer":""}}),
        ));
        assert!(
            matches!(&h.p.shader_view().engine_banner.unwrap().actions[0], Action::OpenInstance(u) if u == "#/instance?id=i1")
        );
    }

    #[test]
    fn shader_rows_active_first_presets_and_adding_files() {
        let h = page(view(
            vec![],
            vec![
                pack("a", false, json!({})),
                pack("b", false, json!({"active":true})),
            ],
            json!({"active":"b.zip","presets":[{"id":"p1","name":"Night","pack":"b","time":0}],"previous":"off"}),
        ));
        let v = h.p.shader_view();
        assert_eq!(v.rows[0]["id"], "b");
        assert_eq!(v.active.unwrap()["id"], "b");
        let pr = v.presets.unwrap();
        assert!(pr.can_save && pr.previous.is_some());
        h.api.ok("save_shader_preset", json!(true));
        assert!(!h.p.save_preset_named("   "));
        assert!(h.p.save_preset_named(&format!("  {}  ", "n".repeat(80))));
        assert_eq!(
            s(&json!(h.api.calls("save_shader_preset")[0][1]), "").len(),
            0
        );
        assert_eq!(
            h.api.calls("save_shader_preset")[0][1]
                .as_str()
                .unwrap()
                .len(),
            NAME_MAX
        );
        h.api
            .ok("add_pack_file", json!({"id":"n.zip","title":"New"}));
        h.p.set_tab(Tab::Shader);
        h.p.add_file();
        assert_eq!(
            h.api.calls("add_pack_file")[0],
            vec![json!("i1"), json!("shader")]
        );
        assert_eq!(h.ui.actions.lock().unwrap()[0].0, "Use");
    }

    #[test]
    fn dropped_files_respect_the_bridge_limit_and_send_base64() {
        let h = page(view(vec![pack("a", true, json!({}))], vec![], json!({})));
        h.api
            .ok("add_pack_dropped", json!({"id":"n.zip","title":"New"}));
        let big = DroppedFile {
            name: "big.zip".into(),
            size: MAX_DROP + 1,
            read: Box::new(|| panic!("never read")),
        };
        let ok = DroppedFile {
            name: "a.zip".into(),
            size: 3,
            read: Box::new(|| Ok(b"Man".to_vec())),
        };
        let bad = DroppedFile {
            name: "b.zip".into(),
            size: 3,
            read: Box::new(|| Err("io".into())),
        };
        h.p.take_files(vec![big, ok, bad]);
        let c = h.api.calls("add_pack_dropped");
        assert_eq!(c.len(), 1);
        assert_eq!(
            c[0],
            vec![
                json!("i1"),
                json!("resourcepack"),
                json!("a.zip"),
                json!("TWFu")
            ]
        );
        let toasts = h.ui.toast_texts();
        assert!(
            toasts[0].contains("big.zip")
                && toasts.iter().any(|x| x == &t("horizon_native.read_failed"))
        );
        h.p.set_running(true);
        h.p.take_files(vec![DroppedFile {
            name: "x".into(),
            size: 1,
            read: Box::new(|| panic!("never read")),
        }]);
    }

    #[test]
    fn base64_matches_the_standard() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
    }

    #[test]
    fn thumbnails_are_asked_once_and_bounded() {
        let h = page(view(vec![], vec![], json!({})));
        h.api
            .ok("pack_thumbnail", json!("data:image/png;base64,AA"));
        let p = pack("a", true, json!({"icon":true}));
        assert_eq!(
            h.p.thumbnail(&p).as_deref(),
            Some("data:image/png;base64,AA")
        );
        h.p.thumbnail(&p);
        assert_eq!(h.api.calls("pack_thumbnail").len(), 1);
        assert!(
            h.p.thumbnail(&pack("b", true, json!({}))).is_none(),
            "no icon, no call"
        );
        for i in 0..THUMBS_MAX + 5 {
            h.p.thumbnail(&pack(&format!("x{i}"), true, json!({"icon":true})));
        }
        assert!(h.p.st().thumbs.len() <= THUMBS_MAX);
        h.p.leave();
        assert!(h.p.st().thumbs.is_empty());
    }

    #[test]
    fn badges_follow_the_rules() {
        crate::i18n::set_locale("en");
        let v = json!({"format":34,"mc_version":"1.21.1"});
        let bad = pack("a", true, json!({"problem":"zip is damaged"}));
        let b = pack_badges(&bad, &v);
        assert_eq!(b[0].kind, "bad");
        let old = pack(
            "a",
            true,
            json!({"compat":"old","formats":"15","source":"modrinth","prov":{"state":"verified","reason":"ok"}}),
        );
        let b = pack_badges(&old, &v);
        assert_eq!(
            b.iter().map(|x| x.kind).collect::<Vec<_>>(),
            ["warn", "", ""]
        );
        assert!(b[0].tip.contains("1.21.1"));
        assert_eq!(
            pack_badges(&pack("a", true, json!({})), &v).len(),
            1 /* provenance only: manual hides the source badge */
        );
        assert!(can_switch(
            &pack("a", true, json!({"tracked":true,"source":"modrinth"})),
            true
        ));
        assert!(!can_switch(
            &pack("a", true, json!({"tracked":true,"source":"registry"})),
            true
        ));
        assert_eq!(
            pack_sub(&pack("a", true, json!({"folder":true}))),
            "1.0 · 2 kB · Folder"
        );
    }
}
