//! The tabs of the Instance page: Content (mods), Worlds (+ backups + servers), Screenshots, Console, Health (+ repair),
//! Settings (+ performance), Appearance. Each tab loads the first time it opens and keeps its state while hidden.

use super::{act, field, model, ss, Ctl, FieldEv};
use crate::i18n::t;
use crate::layout_calls::Kind as PackKind;
use crate::models::{equal, put, sync};
use crate::shell::ui::{IAside, IBadge, IData, IFilter, IGroup, ILine, IRow, IShot, IShotRow};
use crate::u5::{
    self, backups, console, health, issues, modpack, mods, pics, repair, screenshots, servers,
    settings, worlds,
};
use serde_json::{json, Value};
use slint::{ComponentHandle, Image, ModelRc, Rgba8Pixel, SharedPixelBuffer};
use std::collections::BTreeMap;

fn image_of(d: &pics::Decoded) -> Image {
    Image::from_rgba8(SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(
        &d.rgba, d.w, d.h,
    ))
}

fn row() -> IRow {
    IRow {
        toggle: -1,
        pick: -1,
        signal: -1,
        progress: -1.0,
        ..Default::default()
    }
}

/// A sheet's fields as cards: a `cardbreak` field starts the next card; headings inside a card are its sections.
fn groups(fields: Vec<crate::shell::ui::IField>, break_every_head: bool) -> Vec<IGroup> {
    let mut out: Vec<IGroup> = vec![];
    let mut cur: Vec<crate::shell::ui::IField> = vec![];
    for f in fields {
        let kind = f.kind.to_string();
        if kind == "cardbreak" || (break_every_head && kind == "head" && !cur.is_empty()) {
            if !cur.is_empty() {
                out.push(IGroup {
                    title: ss(""),
                    fields: model(std::mem::take(&mut cur)),
                });
            }
            if kind == "cardbreak" {
                continue;
            }
        }
        cur.push(f);
    }
    if !cur.is_empty() {
        out.push(IGroup {
            title: ss(""),
            fields: model(cur),
        });
    }
    out
}

/// Prism's group box takes its title from the group's first heading.
pub(super) fn prism_titles(g: &mut [IGroup]) {
    for gr in g {
        use slint::Model;
        let fl: Vec<_> = gr.fields.iter().collect();
        if fl.first().is_some_and(|x| x.kind == "head") {
            gr.title = fl[0].label.clone();
            gr.fields = model(fl[1..].to_vec());
        }
    }
}

fn badge(kind: &str, text: &str) -> IBadge {
    IBadge {
        kind: ss(kind),
        text: ss(text),
    }
}

/// The viewer's picture: at most this wide, decoded once per image and dropped when the viewer closes.
const VIEWER_SIDE: u32 = 1600;

// ---- worker threads that decode pictures at display size (two at a time) ----

enum Kind {
    Icon,
    Viewer,
    Shot { upload: Option<(String, String)> },
}
struct Job {
    kind: Kind,
    key: String,
    path: std::path::PathBuf,
    token: u64,
}
static JOBS: std::sync::Mutex<std::collections::VecDeque<Job>> =
    std::sync::Mutex::new(std::collections::VecDeque::new());
static RUNNING: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

fn queue(job: Job) {
    JOBS.lock().unwrap().push_back(job);
    use std::sync::atomic::Ordering::SeqCst;
    if RUNNING.fetch_add(1, SeqCst) >= screenshots::THUMBS_AT_ONCE {
        RUNNING.fetch_sub(1, SeqCst);
        return;
    }
    let _ = std::thread::Builder::new()
        .name("vx-pics".into())
        .spawn(|| {
            loop {
                let Some(job) = JOBS.lock().unwrap().pop_front() else {
                    break;
                };
                let (dec, thumb) = match &job.kind {
                    Kind::Icon => (pics::mod_icon(&job.path), None),
                    Kind::Viewer => (pics::decode_file(&job.path, VIEWER_SIDE), None),
                    Kind::Shot { upload } => {
                        let bytes = std::fs::metadata(&job.path)
                            .ok()
                            .filter(|m| m.len() <= pics::MAX_FILE)
                            .and_then(|_| std::fs::read(&job.path).ok());
                        let dec = bytes
                            .as_ref()
                            .and_then(|b| pics::decode_bytes(b, pics::TILE_SIDE));
                        let thumb = upload.as_ref().zip(bytes.as_ref()).and_then(|(u, b)| {
                            pics::jpeg_thumb_base64(b, pics::TILE_SIDE, screenshots::THUMB_QUALITY)
                                .map(|t| (u.clone(), t))
                        });
                        (dec, thumb)
                    }
                };
                let (which, key, token) = (
                    match job.kind {
                        Kind::Icon => 0u8,
                        Kind::Shot { .. } => 1,
                        Kind::Viewer => 2,
                    },
                    job.key.clone(),
                    job.token,
                );
                let _ = slint::invoke_from_event_loop(move || {
                    super::with_ctl(|c| c.pic_ready(which, &key, dec, thumb, token));
                });
            }
            RUNNING.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
        });
}

// A picture is made anew on every draw: for the same row it counts as unchanged (its other fields change with the file).
fn mod_rows(old: ModelRc<IRow>, new: Vec<IRow>) -> ModelRc<IRow> {
    sync(
        old,
        new,
        |a, b| {
            equal(&a.badges, &b.badges, |x, y| x == y)
                && equal(&a.acts, &b.acts, |x, y| x == y)
                && equal(&a.acts_sub, &b.acts_sub, |x, y| x == y)
                && IRow {
                    badges: a.badges.clone(),
                    acts: a.acts.clone(),
                    acts_sub: a.acts_sub.clone(),
                    pic: a.pic.clone(),
                    ..b.clone()
                } == *a
        },
        |a, b| a.key == b.key,
    )
}

fn shot_rows(old: ModelRc<IShotRow>, new: Vec<IShotRow>) -> ModelRc<IShotRow> {
    sync(
        old,
        new,
        |a, b| {
            equal(&a.tiles, &b.tiles, |x, y| {
                IShot {
                    pic: x.pic.clone(),
                    ..y.clone()
                } == *x
            }) && IShotRow {
                tiles: a.tiles.clone(),
                ..b.clone()
            } == *a
        },
        |a, b| a.key == b.key && a.y == b.y,
    )
}

impl Ctl {
    pub(super) fn page_id(&self) -> String {
        self.page.as_ref().map(|p| p.id.clone()).unwrap_or_default()
    }

    pub fn pic_ready(
        &mut self,
        which: u8,
        key: &str,
        dec: Option<pics::Decoded>,
        thumb: Option<((String, String), String)>,
        token: u64,
    ) {
        if token != self.token {
            return;
        }
        if let Some(((inst, shot), b64)) = thumb {
            self.fire(screenshots::put_screenshot_thumb(&inst, &shot, &b64));
        }
        if which == 2 {
            if let (Some(w), Some(d)) = (self.ui(), dec.as_ref()) {
                let g = w.global::<IData>();
                g.set_dialog_pic(image_of(d));
                g.set_dialog_has_pic(true);
            }
            return;
        }
        if let Some(p) = self.page.as_mut() {
            if which == 0 {
                p.mod_pics.put(key, dec);
            } else {
                p.tiles.put(key, dec);
            }
        }
        self.render_instance();
    }

    pub fn load_tab(&mut self, tab: &str) {
        match tab {
            "overview" => self.load_overview(),
            "mods" => {
                if let Some(p) = self.page.as_mut() {
                    p.prism.sel = None;
                }
                self.load_mods();
                self.load_modpack();
            }
            "worlds" => {
                if let Some(p) = self.page.as_mut() {
                    p.prism.sel = None;
                }
                self.load_worlds()
            }
            "screenshots" => self.load_shots(),
            "console" => self.start_console(),
            "health" => {
                self.load_health(true);
                self.load_verify();
            }
            "settings" | "performance" => self.load_perf(),
            "version" | "resourcepacks" | "shaderpacks" | "notes" => self.load_prism_tab(tab),
            "servers" => {
                if let Some(p) = self.page.as_mut() {
                    p.prism.sel = None;
                }
                self.load_worlds()
            }
            "modpack" => {
                self.load_mods();
                self.load_modpack();
            }
            _ => {}
        }
    }

    pub fn refresh_tab(&mut self, tab: &str) {
        match tab {
            "overview" => self.load_overview(),
            "console" => self.render_console(),
            _ => {}
        }
    }

    // ================================================================ Content (mods)

    fn load_mods(&mut self) {
        let id = self.page_id();
        self.run(mods::list_mods(&id), |c, r| {
            if let Some(p) = c.page.as_mut() {
                match r {
                    Ok(v) => p.mods.data = Some(v),
                    Err(e) => return c.toast_error(&e.message),
                }
                p.mods.busy = false;
            }
            c.render_instance();
            // updates are looked up on their own; installing is still the person's choice
            if c.page.as_ref().is_some_and(|p| p.mods.should_check()) {
                c.check_updates(true);
            }
        });
    }

    fn check_updates(&mut self, silent: bool) {
        let Some(p) = self.page.as_mut() else { return };
        if p.mods.checking || !p.mods.tracked_any() {
            p.mods.checked = true;
            return;
        }
        p.mods.checking = true;
        let id = p.id.clone();
        self.run(mods::check_mod_updates(&id), move |c, r| {
            if let Some(p) = c.page.as_mut() {
                p.mods.checking = false;
                match &r {
                    Ok(res) => {
                        p.mods.set_updates(res);
                        let failed = res["failed"].as_array().cloned().unwrap_or_default();
                        let checked = res["checked"].as_u64().unwrap_or(0) as usize;
                        let any = !p.mods.updates.is_empty();
                        if !failed.is_empty() {
                            let m = mods::check_failed_toast(
                                failed.len(),
                                failed[0]["message"].as_str().unwrap_or(""),
                            );
                            c.toast_error(&m);
                        } else if !silent && !any {
                            c.toast_ok(&mods::up_to_date_toast(checked));
                        }
                    }
                    Err(e) => {
                        p.mods.checked = true;
                        if !silent {
                            c.toast_error(&e.message);
                        }
                    }
                }
            }
            c.render_instance();
        });
        self.render_instance();
    }

    fn undo_toast(&mut self, message: &str, change: &str) {
        let (id, ch) = (self.page_id(), change.to_string());
        self.toast(
            "success",
            message,
            Some((
                t("common.undo"),
                Box::new(move |c: &mut Ctl| {
                    c.run_global(mods::undo_mod_change(&id, &ch), |c, r| match r {
                        Ok(_) => {
                            c.toast_info(&mods::undone_toast());
                            if let Some(p) = c.page.as_mut() {
                                p.mods.reset_updates();
                            }
                            c.load_mods();
                        }
                        Err(e) => c.toast_error(&e.message),
                    });
                }),
            )),
        );
    }

    /// An action on the mods: busy while it runs, the list reloaded after.
    fn mods_act(&mut self, call: u5::Call, after: impl FnOnce(&mut Ctl, Value) + 'static) {
        if let Some(p) = self.page.as_mut() {
            p.mods.busy = true;
        }
        self.render_instance();
        self.run(call, move |c, r| {
            match r {
                Ok(v) => after(c, v),
                Err(e) => c.toast_error(&e.message),
            }
            if let Some(p) = c.page.as_mut() {
                p.mods.busy = false;
            }
            c.load_mods();
        });
    }

    /// A task that changes mods: progress is on the page, the list reloads when it is done.
    pub(super) fn mods_task(&mut self, task: &str, done: impl FnOnce(&mut Ctl) + 'static) {
        if let Some(p) = self.page.as_mut() {
            p.mods.busy = true;
        }
        self.wait(task, move |c, w| {
            if w.state == "error" {
                c.toast_error(&w.error.unwrap_or_else(|| t("common.that_did_not_work")));
            }
            let ok = w.state == "done";
            if let Some(p) = c.page.as_mut() {
                p.mods.busy = false;
                if ok {
                    p.mods.reset_updates();
                }
            }
            c.load_mods();
            if ok {
                done(c);
            }
        });
        self.render_instance();
    }

    fn mod_update(&mut self, paths: Vec<String>, title: Option<String>) {
        let id = self.page_id();
        let refs: Vec<&str> = paths.iter().map(String::as_str).collect();
        let call = mods::update_mods(&id, &refs);
        self.run(call, move |c, r| match r {
            Ok(task) => {
                if let Some(t) = &title {
                    c.toast_info(&mods::updating_toast(t));
                }
                let tid = task["id"].as_str().unwrap_or("").to_string();
                c.mods_task(&tid, move |c| {
                    if let Some((cid, label)) =
                        c.page.as_ref().and_then(|p| u5::mods::undo_offer(&p.mods))
                    {
                        let msg = title.map_or(label, |t| mods::updated_toast(&t));
                        c.undo_toast(&msg, &cid);
                    }
                });
            }
            Err(e) => c.toast_error(&e.message),
        });
    }

    fn mod_action(&mut self, key: &str, action: &str) {
        let id = self.page_id();
        let Some(m) = self
            .page
            .as_ref()
            .and_then(|p| p.mods.mods().iter().find(|m| m["path"] == key).cloned())
        else {
            return;
        };
        let title = m["title"].as_str().unwrap_or("").to_string();
        match action {
            "remove" => self.mods_act(mods::remove_mod(&id, key), move |c, change| {
                if let Some(ch) = change.as_str() {
                    c.undo_toast(&mods::removed_toast(&title), ch);
                }
            }),
            "update" => self.mod_update(vec![key.into()], Some(title)),
            "open" => {
                let url = project_url(&m);
                if !url.is_empty() {
                    self.run(
                        crate::u5::call("open_content_page", vec![json!(url)]),
                        |c, r| {
                            if let Err(e) = r {
                                c.toast_error(&e.message);
                            }
                        },
                    );
                }
            }
            "versions" => self.versions_open(&m),
            _ => {}
        }
    }

    fn load_modpack(&mut self) {
        if self.page.as_ref().is_some_and(|p| p.horizon) {
            return;
        }
        let id = self.page_id();
        self.run(modpack::get_modpack_info(&id), |c, r| {
            if let Some(p) = c.page.as_mut() {
                p.modpack = r.ok().filter(|v| !v.is_null());
            }
            let need = c.page.as_ref().is_some_and(|p| {
                modpack::should_check(p.modpack.as_ref(), p.modpack_update.as_ref())
            });
            if need {
                c.check_modpack(true);
            }
            c.render_instance();
        });
    }

    fn check_modpack(&mut self, silent: bool) {
        let id = self.page_id();
        if let Some(p) = self.page.as_mut() {
            p.modpack_checking = true;
        }
        self.run(modpack::check_modpack_update(&id), move |c, r| {
            if let Some(p) = c.page.as_mut() {
                p.modpack_checking = false;
                if let Ok(u) = r {
                    if !silent && u["available"] != true {
                        c.toast_ok(&modpack::up_to_date_toast());
                    }
                    if let Some(p) = c.page.as_mut() {
                        p.modpack_update = Some(u);
                    }
                } else if let Err(e) = r {
                    if !silent {
                        c.toast_error(&e.message);
                    }
                }
            }
            c.render_instance();
        });
    }

    pub(super) fn pick_loader_dialog(&mut self) {
        let Some(p) = &self.page else { return };
        let picker = std::rc::Rc::new(std::cell::RefCell::new((
            u5::loader::Picker::new(&p.instance),
            Vec::<Value>::new(),
        )));
        let (id, mc) = (
            p.id.clone(),
            p.instance["mc_version"].as_str().unwrap_or("").to_string(),
        );
        let (title, body, apply, cancel, _) = u5::loader::drawer();
        self.loader_draw(&picker);
        let (pa, pf) = (picker.clone(), picker.clone());
        let (idc, mc2) = (id.clone(), mc.clone());
        self.open_dialog(
            &title,
            "drawer",
            &body,
            vec![],
            vec![
                act("cancel", "", &cancel, true, false),
                act("apply", "primary", &apply, false, false),
            ],
            move |c, b| {
                if b == "apply" {
                    let call = pa.borrow().0.apply_call(&idc);
                    c.dialog_status(None, "");
                    let idc = idc.clone();
                    c.run(call, move |c, r| match r {
                        Ok(task) => {
                            let tid = task["id"].as_str().unwrap_or("").to_string();
                            c.wait(&tid, move |c, w| {
                                if w.state == "done" {
                                    c.toast_ok(&u5::loader::updated_toast());
                                    c.dialog_close();
                                    c.reload_loader(&idc);
                                } else if w.state == "error" {
                                    c.toast_error(&w.error.unwrap_or_else(|| {
                                        t("instance_loader.the_loader_could_not_be_installed")
                                    }));
                                }
                            });
                        }
                        Err(e) => c.toast_error(&e.message),
                    });
                } else {
                    c.dialog_close();
                }
            },
            Some(Box::new(move |c, key, ev| {
                match (key, ev) {
                    ("loader", FieldEv::Choose(i)) => {
                        let l = crate::kit::play::LOADER_OPTIONS
                            .get(i as usize)
                            .map_or("", |o| o.0);
                        pf.borrow_mut().0.choose(l);
                        if !l.is_empty() {
                            let pf2 = pf.clone();
                            let call = crate::kit::calls::list_loader_versions(l, &mc2);
                            c.run(call, move |c, r| {
                                if let Ok(v) = r {
                                    let builds = v.as_array().cloned().unwrap_or_else(|| {
                                        v["builds"].as_array().cloned().unwrap_or_default()
                                    });
                                    let cur = pf2.borrow().0.current_for_list().to_string();
                                    let pick = crate::kit::play::pick_build(&builds, &cur)
                                        .and_then(|b| b["version"].as_str())
                                        .unwrap_or("")
                                        .to_string();
                                    let mut s = pf2.borrow_mut();
                                    s.0.build = pick;
                                    s.1 = builds;
                                }
                                c.loader_draw(&pf2);
                            });
                        }
                    }
                    ("build", FieldEv::Edit(v)) => pf.borrow_mut().0.build = v,
                    _ => {}
                }
                c.loader_draw(&pf);
            })),
        );
    }

    fn loader_draw(
        &mut self,
        p: &std::rc::Rc<std::cell::RefCell<(u5::loader::Picker, Vec<Value>)>>,
    ) {
        let running = self.page.as_ref().is_some_and(|pg| self.running(&pg.id));
        let s = p.borrow();
        let mut l = field("choice", "loader", &t("common.mod_loader"));
        l.options = model(
            crate::kit::play::LOADER_OPTIONS
                .iter()
                .map(|o| ss(&t(o.1)))
                .collect(),
        );
        l.current = crate::kit::play::LOADER_OPTIONS
            .iter()
            .position(|o| o.0 == s.0.loader)
            .unwrap_or(0) as i32;
        let mut fields = vec![l];
        if s.0.builds_visible() {
            let mut b = field("text", "build", &t("common.version"));
            b.text = ss(&s.0.build);
            fields.push(b);
        }
        let note = s.0.note(running);
        if !note.is_empty() {
            fields.push(field("note", "", &note));
        }
        let (_, _, apply, cancel, _) = u5::loader::drawer();
        let dis = s.0.apply_disabled(running);
        drop(s);
        self.dialog_fields(fields);
        self.dialog_buttons(vec![
            act("cancel", "", &cancel, true, false),
            act("apply", "primary", &apply, !dis, false),
        ]);
    }

    fn reload_loader(&mut self, id: &str) {
        self.run(u5::loader::get_instance(id), |c, r| {
            if let (Ok(v), Some(p)) = (r, c.page.as_mut()) {
                p.instance = v;
                p.mods.data = None;
            }
            c.load_mods();
            c.render_instance();
        });
    }

    pub fn render_mods(&mut self) {
        let Some(w) = self.ui() else { return };
        let running = self.page.as_ref().is_some_and(|p| self.running(&p.id));
        let Some(p) = self.page.as_mut() else { return };
        let d = w.global::<IData>();
        let crit_view = (crate::layout_crit::on() || crate::skin::leather_on())
            && crate::layout_leather::addons_view("instance");
        if p.horizon && !crit_view {
            d.set_mods_title(ss(&t("common.mods")));
            d.set_mods_sub(ss(&t("hmods.project")));
            d.set_mod_rows(mod_rows(d.get_mod_rows(), vec![]));
            return;
        }
        if !crit_view {
            p.prism.addons_tab = 0;
        } else if p.prism.view.is_none() && !p.prism.packs_tried {
            // both pack lists come in one call: the tab counts need them before a pack tab is opened
            p.prism.packs_tried = true;
            let id = p.id.clone();
            self.run(PackKind::Resource.list(&id), |c, r| {
                if let (Ok(v), Some(p)) = (r, c.page.as_mut()) {
                    p.prism.view = Some(v);
                }
                c.render_mods();
            });
            return self.render_mods();
        }
        w.global::<crate::shell::ui::LeatherData>()
            .set_addons_tab(i32::from(p.prism.addons_tab));
        if p.horizon && p.prism.addons_tab == 0 {
            // a Horizon instance keeps its mods in the dialog too (horizon_native_view)
            if p.prism.hz.is_none() && !p.prism.hz_tried {
                p.prism.hz_tried = true;
                self.crit_load_horizon();
            }
            return self.render_crit_horizon(running);
        }
        let counts = {
            let n = |k: &str| {
                p.prism
                    .view
                    .as_ref()
                    .and_then(|v| v[k].as_array())
                    .map_or(String::new(), |a| a.len().to_string())
            };
            [p.mods.mods().len().to_string(), n("resource"), n("shader")]
        };
        w.global::<crate::shell::ui::LeatherData>()
            .set_addons_counts(model(counts.iter().map(|c| ss(c)).collect()));
        if p.prism.addons_tab > 0 {
            return self.render_crit_packs(running);
        }
        let loader = p.instance["loader"].as_str().unwrap_or("").to_string();
        let hd = mods::head(&p.mods, running);
        d.set_mods_title(ss(&hd.title));
        d.set_mods_sub(ss(&hd.sub));
        d.set_mods_banner(ss(hd.running_banner.as_deref().unwrap_or("")));
        d.set_mods_update_all(ss(hd.update_all.as_deref().unwrap_or("")));
        d.set_mods_check(ss(&hd.check_label));
        d.set_mods_add_more(ss(""));
        d.set_mods_check_enabled(hd.check_enabled);
        d.set_mods_add(ss(&hd.add_label));
        d.set_mods_busy(p.mods.busy || running);
        d.set_mods_last(ss(&mods::last_line(
            &p.mods,
            super::now_s() as i64,
            super::offset(),
        )
        .unwrap_or_default()));
        d.set_mods_last_undo(ss(&t("common.undo")));
        d.set_mods_filter_visible(p.mods.filter_visible());
        d.set_mods_filter_label(ss(&t("instance_mods.filter_mods")));
        let chips = p.mods.chips();
        d.set_mod_chips(put(
            d.get_mod_chips(),
            chips
                .iter()
                .map(|c| IFilter {
                    id: ss(c.0.id()),
                    label: ss(&c.1),
                    on: c.2,
                })
                .collect(),
        ));
        let (et, eb) = mods::empty_list();
        let (nt, nb) = mods::no_match();
        let rows: Vec<Value> = p.mods.rows().into_iter().cloned().collect();
        if crit_view && !p.mods.filter.trim().is_empty() {
            // the header counts what the list shows
            d.set_mods_sub(ss(&crate::i18n::t_count(
                "common.mods",
                rows.len() as i64,
                &[],
            )));
        }
        if p.mods.data.is_some() && p.mods.mods().is_empty() {
            d.set_mods_empty_title(ss(&et));
            d.set_mods_empty_body(ss(&eb));
        } else {
            d.set_mods_empty_title(ss(&nt));
            d.set_mods_empty_body(ss(&nb));
        }
        // the window: only rows near the view are widgets (the 300-mod budget). mods.css: in a list of 600 px or less the
        // marks and the update button go under the name, which makes that row taller.
        let n = rows.len();
        let pad = f64::from(w.global::<crate::shell::ui::Skin>().get_page_pad());
        // the grouped page runs the window's width on the top bar's 24 px line; the others cap at 1100
        let panel = if p.grouped {
            f64::from(self.width) - 48.0
        } else {
            f64::from(self.width).min(1100.0) - pad * 2.0
        };
        let inner = if panel >= 820.0 {
            panel - 312.0 - 16.0
        } else {
            panel
        } - 32.0;
        let wrapped = inner <= 600.0 && !crate::skin::prism_on(); // Prism: one 25 px table row
        let busy = p.mods.busy || running;
        let crit = (crate::layout_crit::on() || crate::skin::leather_on())
            && crate::layout_leather::addons_view("instance");
        let all: Vec<mods::Row> = rows
            .iter()
            .map(|m| mods::row(m, p.mods.updates.get(m["path"].as_str().unwrap_or(""))))
            .collect();
        let second = |r: &mods::Row| {
            wrapped
                && (r.damaged.is_some()
                    || r.problem.is_some()
                    || r.dependency.is_some()
                    || r.prov.is_some()
                    || r.update.is_some())
        };
        let mut ys = Vec::with_capacity(n);
        let mut total = 0.0f32;
        for r in &all {
            ys.push(total);
            total += if second(r) {
                mods::ROW_PX_WRAPPED
            } else if crate::skin::prism_on() {
                25.0
            } else {
                mods::ROW_PX
            };
        }
        let top = p.mods_scroll - 600.0;
        let bottom = p.mods_scroll + p.mods_view + 600.0;
        let first = ys
            .partition_point(|y| *y + mods::ROW_PX_WRAPPED < top)
            .min(n);
        let last = ys.partition_point(|y| *y <= bottom).min(n);
        let mut out = vec![];
        let mut want = vec![];
        for i in first..last {
            let (m, r) = (&rows[i], &all[i]);
            let mut ir = row();
            ir.key = ss(&r.path);
            ir.title = ss(&r.title);
            ir.sub = ss(&r.sub);
            ir.toggle = i32::from(r.enabled);
            ir.dim = !r.enabled;
            ir.icon = ss("puzzle");
            ir.y = ys[i];
            ir.wrap = second(r);
            ir.h = if ir.wrap {
                mods::ROW_PX_WRAPPED
            } else if crate::skin::prism_on() {
                25.0
            } else {
                mods::ROW_PX
            };
            if let Some(Some(dec)) = p.mod_pics.peek(&r.path) {
                ir.pic = image_of(dec);
                ir.has_pic = true;
            } else if p.mod_pics.peek(&r.path).is_none() && !p.asked.contains(&r.path) {
                want.push(r.path.clone());
            }
            let mut badges = vec![];
            if let Some(dm) = &r.damaged {
                badges.push(badge("bad", dm));
            } else if let Some((label, ..)) = &r.problem {
                badges.push(badge(
                    health::sev(m["level"].as_str().unwrap_or("")).map_or("", |s| s.1),
                    label,
                ));
            }
            if let Some(dep) = &r.dependency {
                badges.push(badge("", dep));
            }
            if let Some(pv) = &r.prov {
                badges.push(badge(pv.kind, if pv.quiet { "✓" } else { &pv.label }));
            }
            ir.badges = model(badges);
            let mut acts = vec![];
            let mut sub_acts = vec![];
            if let Some(u) = &r.update {
                let a = act("update", "refresh-cw", u, !busy, false);
                if ir.wrap {
                    sub_acts.push(a)
                } else {
                    acts.push(a)
                }
            }
            if r.can_versions {
                acts.push(act("versions", "layers", "", !busy, false));
            }
            acts.push(act("remove", "trash-2", "", !busy, false));
            ir.acts = model(acts);
            ir.acts_sub = model(sub_acts);
            // Crit's View addons (ViewAddonbutton.png): name and version, the file, then "open the page" and "change version"
            if crit {
                let url = project_url(m);
                ir.toggle = -1;
                ir.dim = false;
                ir.sub = ss(m["file"].as_str().unwrap_or(""));
                ir.extra = ss(m["version"].as_str().unwrap_or(""));
                let mut a = vec![];
                if let Some(u) = &r.update {
                    a.push(act("update", "refresh-cw", u, !busy, false));
                }
                if !url.is_empty() {
                    a.push(act("open", "external-link", "", true, false));
                }
                if r.can_versions {
                    a.push(act("versions", "arrow-up-down", "", !busy, false));
                }
                ir.acts = model(a);
                ir.acts_sub = model(vec![]);
            }
            out.push(ir);
        }
        d.set_mod_rows(mod_rows(d.get_mod_rows(), out));
        d.set_mod_total(total);
        // the aside: loader, packs, modpack
        let lc = u5::loader::card(&p.instance);
        let pk = u5::content::packs();
        let card = |title: &str,
                    text: String,
                    buttons: Vec<crate::shell::ui::IField>,
                    inline: bool| IAside {
            title: ss(title),
            text: ss(&text),
            buttons: model(buttons),
            inline,
        };
        let mut b = field("button", "loader", &lc.button);
        b.enabled = !running;
        let mut pb = field("button", "packs", &pk.open);
        pb.icon = ss("image");
        let mc = modpack::card(
            p.modpack.as_ref(),
            p.modpack_update.as_ref(),
            p.modpack_checking,
            p.busy,
            running,
        );
        let mut mb = vec![];
        if let Some(u) = &mc.update_button {
            let mut b = field("button", "modpack-update", u);
            b.primary = true;
            mb.push(b);
        }
        if let Some((l, off)) = &mc.check_button {
            let mut b = field("button", "modpack-check", l);
            b.enabled = !off;
            mb.push(b);
        }
        if let Some(l) = &mc.browse {
            mb.push(field("button", "modpack-browse", l));
        }
        let mut eb = field("button", "export", &mc.export);
        eb.icon = ss("upload");
        mb.push(eb);
        let mut text = mc.sub.clone();
        for n in [&mc.from_file_note, &mc.stop_note].into_iter().flatten() {
            text = format!("{text}\n{n}");
        }
        let mut aside = vec![
            card(&lc.title, lc.line.clone(), vec![b], true),
            card(&mc.title, text, mb, false),
        ];
        // the grouped page has the packs as sub-tabs of their own
        if !p.grouped {
            aside.insert(1, card(&pk.title, pk.text.clone(), vec![pb], true));
        }
        d.set_aside_cards(model(aside));
        let _ = loader;
        let id = p.id.clone();
        // ask for the pictures of the rows that came into the window
        let token = self.token;
        let dd = self.data_dir.clone();
        for key in want {
            if let Some(path) = pics::jar_path(&dd, &id, &key) {
                if let Some(p) = self.page.as_mut() {
                    p.asked.insert(key.clone());
                }
                queue(Job {
                    kind: Kind::Icon,
                    key,
                    path,
                    token,
                });
            }
        }
    }

    // ================================================================ Data packs (the grouped page)

    pub(super) fn load_datapacks(&mut self) {
        let id = self.page_id();
        let call = u5::call("list_datapacks", vec![id.as_str().into()]);
        self.run(call, |c, r| {
            match r {
                Ok(v) => {
                    let list = v.as_array().cloned().unwrap_or_default();
                    let n = list.len();
                    if let Some(p) = c.page.as_mut() {
                        p.datapacks = Some(list);
                    }
                    c.set_content_counts(&[("datapacks", n)]);
                }
                Err(e) => c.toast_error(&e.message),
            }
            if c.page.as_ref().is_some_and(|p| p.tab == "datapacks") {
                c.render_instance();
            }
        });
    }

    pub(super) fn render_datapacks(&mut self) {
        let Some(w) = self.ui() else { return };
        let running = self.page.as_ref().is_some_and(|p| self.running(&p.id));
        let Some(p) = self.page.as_ref() else { return };
        let d = w.global::<IData>();
        d.set_packs_title(ss(&t("discover_filters.data_packs")));
        d.set_packs_sub(ss(&t(if running {
            "instance.datapacks_stop_game"
        } else {
            "instance.datapacks_sub"
        })));
        d.set_packs_add(ss(&t("instance.datapacks_add")));
        let list = p.datapacks.as_deref();
        let empty = list.is_some_and(<[Value]>::is_empty);
        d.set_packs_empty_title(ss(&if empty {
            t("instance.datapacks_empty_title")
        } else {
            String::new()
        }));
        d.set_packs_empty(ss(&t("instance.datapacks_empty_body")));
        let mut rows = vec![];
        let mut world = None;
        for x in list.unwrap_or_default() {
            let (of, file) = (
                x["world"].as_str().unwrap_or(""),
                x["file"].as_str().unwrap_or(""),
            );
            if world != Some(of) {
                world = Some(of);
                let mut h = row();
                h.title = ss(of);
                h.h = 32.0;
                rows.push(h);
            }
            let mut ir = row();
            // a world and a file name never hold a slash
            ir.key = ss(&format!("{of}/{file}"));
            ir.title = ss(file);
            ir.sub = ss(&match x["size"].as_f64().filter(|s| *s > 0.0) {
                Some(s) => crate::kit::format::format_bytes(s, true),
                None => t("instance.datapacks_folder"),
            });
            ir.icon = ss("package");
            ir.h = 56.0;
            ir.acts = model(vec![act("remove", "trash-2", "", !running, false)]);
            rows.push(ir);
        }
        d.set_pack_rows(model(rows));
    }

    fn datapacks_act(&mut self, key: &str, action: &str) {
        let id = self.page_id();
        match action {
            "add" => self.navigate(&format!(
                "#/discover?instance={}&kind=datapack",
                crate::pages::discover::enc(&id)
            )),
            "remove" => {
                let Some((world, file)) = key.split_once('/') else {
                    return;
                };
                let name = file.to_string();
                let call = u5::call(
                    "remove_datapack",
                    vec![id.as_str().into(), world.into(), file.into()],
                );
                self.run(call, move |c, r| match r {
                    Err(e) => c.toast_error(&e.message),
                    Ok(gone) => {
                        let tid = gone["id"].as_str().unwrap_or("").to_string();
                        c.toast(
                            "info",
                            &crate::i18n::t_with("instance.datapacks_removed", &[("name", &name)]),
                            Some((
                                t("common.undo"),
                                Box::new(move |c: &mut Ctl| {
                                    let call = screenshots::restore_trash(&tid);
                                    c.run(call, |c, r| {
                                        if let Err(e) = r {
                                            c.toast_error(&e.message);
                                        }
                                        c.load_datapacks();
                                    });
                                }),
                            )),
                        );
                        c.load_datapacks();
                    }
                });
            }
            _ => {}
        }
    }

    // ================================================================ Worlds, backups, servers

    fn load_worlds(&mut self) {
        let id = self.page_id();
        self.run(worlds::list_worlds(&id), |c, r| {
            match r {
                Ok(v) => {
                    if let Some(p) = c.page.as_mut() {
                        p.worlds
                            .set_worlds(v.as_array().cloned().unwrap_or_default());
                    }
                }
                Err(e) => c.toast_error(&e.message),
            }
            c.render_instance();
        });
        self.load_backups();
        if !self.page.as_ref().is_some_and(|p| p.horizon) {
            self.load_servers();
        }
        self.run(worlds::list_instances(), |c, r| {
            if let (Ok(v), Some(p)) = (r, c.page.as_mut()) {
                p.shelf = v["instances"].as_array().cloned().unwrap_or_default();
            }
        });
    }

    fn load_backups(&mut self) {
        let id = self.page_id();
        self.run(worlds::list_backups(&id), |c, r| {
            if let (Ok(v), Some(p)) = (r, c.page.as_mut()) {
                p.worlds.backups = v.as_array().cloned().unwrap_or_default();
            }
            c.render_instance();
        });
    }

    fn load_servers(&mut self) {
        let id = self.page_id();
        self.run(servers::list_servers(&id), |c, r| {
            match r {
                Ok(v) => {
                    if let Some(p) = c.page.as_mut() {
                        p.servers = Some(v.as_array().cloned().unwrap_or_default());
                    }
                }
                Err(e) => c.toast_error(&e.message),
            }
            c.render_instance();
        });
    }

    /// The task runner of the worlds card (backup → progress → reload).
    pub(super) fn world_run(&mut self, call: u5::Call, done_msg: String) {
        if self.page.as_ref().is_none_or(|p| p.working) {
            return;
        }
        if let Some(p) = self.page.as_mut() {
            p.working = true;
            p.work_text = " ".into();
        }
        self.render_instance();
        self.run(call, move |c, r| match r {
            Err(e) => c.world_run_end(Some(e.message), None),
            Ok(res) => {
                let task = res.get("task").cloned().unwrap_or(res);
                let tid = task["id"].as_str().unwrap_or("").to_string();
                c.wait(&tid, move |c, w| {
                    if w.state == "error" {
                        c.world_run_end(Some(w.error.unwrap_or_else(worlds::not_finished)), None);
                    } else {
                        c.world_run_end(None, (w.state == "done").then_some(done_msg));
                    }
                });
            }
        });
    }

    fn world_run_end(&mut self, error: Option<String>, ok: Option<String>) {
        if let Some(p) = self.page.as_mut() {
            p.working = false;
            p.work_text.clear();
        }
        if let Some(e) = error {
            self.toast_error(&e);
        } else if let Some(m) = ok {
            self.toast_ok(&m);
        }
        self.load_backups();
        self.load_worlds_only();
    }

    pub(super) fn load_worlds_only(&mut self) {
        let id = self.page_id();
        self.run(worlds::list_worlds(&id), |c, r| {
            if let (Ok(v), Some(p)) = (r, c.page.as_mut()) {
                p.worlds
                    .set_worlds(v.as_array().cloned().unwrap_or_default());
            }
            c.render_instance();
        });
    }

    pub(super) fn world_pick(&mut self, key: &str, action: &str) {
        let id = self.page_id();
        let Some(w) = self
            .page
            .as_ref()
            .and_then(|p| p.worlds.worlds.as_ref())
            .and_then(|l| l.iter().find(|w| w["folder"] == key).cloned())
        else {
            return;
        };
        let title = crate::kit::world_row::world_title(&w);
        match action {
            "backup" => self.world_run(
                worlds::backup_world(&id, key),
                worlds::backed_up_toast(&title),
            ),
            "more" => {
                let locked = self.running(&id);
                let busy = self.page.as_ref().is_some_and(|p| p.working);
                let (k, idc) = (key.to_string(), id.clone());
                let label =
                    crate::i18n::t_with("worlds_move.actions_for_title", &[("title", &title)]);
                self.menu_dialog(
                    &label,
                    worlds::menu(&w, busy, locked),
                    move |c, a| match a {
                        worlds::WorldAction::Backup => {
                            let t2 = title.clone();
                            c.world_run(
                                worlds::backup_world(&idc, &k),
                                worlds::backed_up_toast(&t2),
                            );
                        }
                        worlds::WorldAction::Folder => c.fire(worlds::open_world_folder(&idc, &k)),
                        worlds::WorldAction::Trash => c.trash_worlds(vec![k.clone()]),
                        worlds::WorldAction::Copy | worlds::WorldAction::Move => {
                            c.toast_info(&t("worlds_move.copy_to"))
                        }
                    },
                );
            }
            _ => {}
        }
    }

    /// removeWorld(s): the world trash, with Undo; a question only when the trash would go over its limit.
    pub(super) fn trash_worlds(&mut self, folders: Vec<String>) {
        let id = self.page_id();
        let f2 = folders.clone();
        let infos_call = u5::removal::world_delete_info(&id, &folders[0]);
        let single = folders.len() == 1;
        self.run(infos_call, move |c, r| match r {
            Err(e) => c.toast_error(&e.message),
            Ok(info) => {
                let title = if single {
                    u5::removal::world_title(&f2[0])
                } else {
                    u5::removal::worlds_title(f2.len())
                };
                if let Some(m) = u5::removal::make_room(&info, &title) {
                    let mut fields = vec![field("note", "", &m.body)];
                    if let Some(n) = &m.names {
                        fields.push(field("note", "", n));
                    }
                    let mut buttons = vec![act("cancel", "", &t("common.cancel"), true, false)];
                    if let Some(d) = &m.delete_oldest {
                        buttons.push(act("room", "", d, true, true));
                    }
                    buttons.push(act("keep", "primary", &m.keep_all, true, false));
                    let (f3, room) = (f2.clone(), info["make_room"].clone());
                    c.open_dialog(
                        &m.title,
                        "modal",
                        "",
                        fields,
                        buttons,
                        move |c, b| {
                            c.dialog_close();
                            match b {
                                "room" => {
                                    let f4 = f3.clone();
                                    c.run(
                                        u5::removal::purge_world_trash(&room),
                                        move |c, r| match r {
                                            Ok(_) => c.do_trash_worlds(
                                                f4.clone(),
                                                info_keep_days(&Value::Null),
                                            ),
                                            Err(e) => c.toast_error(&e.message),
                                        },
                                    );
                                }
                                "keep" => {
                                    c.do_trash_worlds(f3.clone(), info_keep_days(&Value::Null))
                                }
                                _ => {}
                            }
                        },
                        None,
                    );
                } else {
                    let days = info_keep_days(&info);
                    c.do_trash_worlds(f2.clone(), days);
                }
            }
        });
    }

    fn do_trash_worlds(&mut self, folders: Vec<String>, keep_days: i64) {
        let id = self.page_id();
        let calls: Vec<u5::Call> = folders
            .iter()
            .map(|f| u5::removal::delete_world(&id, f))
            .collect();
        let n = folders.len();
        let first_title = folders[0].clone();
        let (tx, rx) = std::sync::mpsc::channel();
        for call in calls {
            let tx = tx.clone();
            self.core.bridge.spawn(call.name, call.args, move |r| {
                let _ = tx.send(r);
            });
        }
        drop(tx);
        self.run_global(u5::call("noop", vec![]), move |_, _| {});
        let token = self.token;
        std::thread::spawn(move || {
            let results: Vec<_> = rx.iter().collect();
            let _ = slint::invoke_from_event_loop(move || {
                super::with_ctl(|c| {
                    let ids: Vec<String> = results
                        .iter()
                        .filter_map(|r| {
                            r.as_ref()
                                .ok()
                                .and_then(|v| v["trash_id"].as_str().map(String::from))
                        })
                        .collect();
                    if let Some(Err(e)) = results.iter().find(|r| r.is_err()) {
                        c.toast_error(&e.message);
                    }
                    if !ids.is_empty() {
                        let msg = if n == 1 {
                            u5::removal::world_moved_toast(&first_title, keep_days)
                        } else {
                            u5::removal::worlds_moved_toast(ids.len())
                        };
                        c.toast(
                            "info",
                            &msg,
                            Some((
                                t("common.undo"),
                                Box::new(move |c: &mut Ctl| {
                                    for tid in &ids {
                                        c.fire(u5::removal::restore_world_trash(tid));
                                    }
                                    c.load_worlds_only();
                                }),
                            )),
                        );
                    }
                    if c.token == token {
                        c.load_worlds_only();
                    }
                });
            });
        });
    }

    pub(super) fn server_dialog(&mut self, existing: Option<Value>) {
        let id = self.page_id();
        let d = servers::dialog(existing.is_some());
        let mut name = field("text", "name", &d.name_label);
        name.text = ss(existing
            .as_ref()
            .and_then(|e| e["name"].as_str())
            .unwrap_or(""));
        let mut addr = field("text", "address", &d.address_label);
        addr.text = ss(existing
            .as_ref()
            .and_then(|e| e["address"].as_str())
            .unwrap_or(""));
        addr.placeholder = ss(&d.address_placeholder);
        addr.hint = ss(&d.address_hint);
        let ex = existing.clone();
        self.open_dialog(
            &d.title,
            "modal",
            "",
            vec![name, addr],
            vec![
                act("cancel", "", &t("common.cancel"), true, false),
                act("save", "primary", &d.save, true, false),
            ],
            move |c, b| {
                if b != "save" {
                    c.dialog_close();
                    return;
                }
                let (n, a) = c
                    .dlg
                    .as_ref()
                    .map(|d| (d.fields[0].text.to_string(), d.fields[1].text.to_string()))
                    .unwrap_or_default();
                let call = servers::save_call(&id, ex.as_ref(), &n, &a);
                c.run(call, |c, r| match r {
                    Ok(rows) => {
                        c.dialog_close();
                        if let Some(p) = c.page.as_mut() {
                            p.servers = Some(rows.as_array().cloned().unwrap_or_default());
                            p.server_results.clear();
                        }
                        c.render_instance();
                    }
                    Err(e) => {
                        // the backend's message stands under the address field
                        if let Some(d) = c.dlg.as_mut() {
                            d.fields[1].error = ss(&e.message);
                            let f = d.fields.clone();
                            c.dialog_fields(f);
                        }
                    }
                });
            },
            Some(Box::new(|c, key, ev| {
                if let (FieldEv::Edit(v) | FieldEv::Commit(v), Some(d)) = (ev, c.dlg.as_mut()) {
                    if let Some(f) = d.fields.iter_mut().find(|f| f.key == key) {
                        f.text = ss(&v);
                        f.error = ss("");
                    }
                }
            })),
        );
    }

    pub(super) fn ping(&mut self, indices: Option<Vec<i64>>) {
        let Some(p) = self.page.as_mut() else { return };
        if p.checking_servers || p.servers.as_ref().is_none_or(Vec::is_empty) {
            return;
        }
        p.checking_servers = true;
        let id = p.id.clone();
        self.run(servers::ping_servers(&id, indices.as_deref()), |c, r| {
            if let Some(p) = c.page.as_mut() {
                p.checking_servers = false;
                if let Ok(v) = &r {
                    for (k, x) in v.as_object().into_iter().flatten() {
                        if let Ok(i) = k.parse::<i64>() {
                            p.server_results.insert(i, x.clone());
                        }
                    }
                }
            }
            if let Err(e) = r {
                c.toast_error(&e.message);
            }
            c.render_instance();
        });
        self.render_instance();
    }

    pub fn render_worlds(&mut self) {
        let Some(w) = self.ui() else { return };
        let running = self.page.as_ref().is_some_and(|p| self.running(&p.id));
        let Some(p) = self.page.as_ref() else { return };
        let d = w.global::<IData>();
        let (title, sub) = worlds::head(p.horizon);
        d.set_worlds_title(ss(&title));
        d.set_worlds_sub(ss(&sub));
        let (et, eb) = worlds::empty();
        let none = p.worlds.worlds.as_ref().is_some_and(Vec::is_empty);
        d.set_worlds_empty_title(ss(if none { &et } else { "" }));
        d.set_worlds_empty(ss(if none { &eb } else { "" }));
        let (now, off) = (super::now_s() as i64, super::offset());
        let rows = p.worlds.rows(running, now, off);
        d.set_world_rows(model(
            rows.iter()
                .map(|r| {
                    let mut ir = row();
                    ir.key = ss(&r.folder);
                    ir.title = ss(&r.title);
                    ir.sub = ss(&r.meta);
                    ir.icon = ss("globe");
                    ir.pick = i32::from(r.selected);
                    ir.h = 64.0;
                    let mut badges = vec![];
                    if let Some(h) = &r.hardcore {
                        badges.push(badge("bad", h));
                    }
                    if let Some(x) = &r.damaged {
                        badges.push(badge("warn", x));
                    }
                    ir.badges = model(badges);
                    ir.acts = model(vec![
                        act(
                            "backup",
                            "hard-drive",
                            &t("instance_worlds.back_up"),
                            !r.back_up_disabled,
                            false,
                        ),
                        act("more", "ellipsis", "", true, false),
                    ]);
                    ir
                })
                .collect(),
        ));
        d.set_worlds_selected(ss(&worlds::selection_bar(
            p.worlds.selected.len(),
            p.working,
            running,
        )
        .map(|b| b.count)
        .unwrap_or_default()));
        let bar = worlds::selection_bar(p.worlds.selected.len(), p.working, running);
        d.set_worlds_bar(model(bar.map_or(vec![], |b| {
            vec![
                act(
                    "copy",
                    "copy",
                    &t("worlds_move.copy_to"),
                    !b.copy_disabled,
                    false,
                ),
                act(
                    "move",
                    "folder-open",
                    &t("worlds_move.move_to"),
                    !b.move_disabled,
                    false,
                ),
                act(
                    "trash",
                    "trash-2",
                    &t("worlds_move.move_to_trash"),
                    !b.trash_disabled,
                    true,
                ),
                act("clear", "x", &t("worlds_move.clear_selection"), true, false),
            ]
        })));
        d.set_worlds_progress(ss(&p.work_text));
        d.set_worlds_head_acts(model({
            let mut v = vec![];
            if !p.horizon {
                v.push(act(
                    "backup-instance",
                    "hard-drive",
                    &t("instance_worlds.back_up_instance"),
                    !p.working && !running,
                    false,
                ));
            }
            v.push(act("folder", "folder", "", true, false));
            v
        }));
        // backups
        let bl = backups::build(&p.worlds.backups, running, p.horizon, off);
        d.set_backups_title(ss(&bl.heading));
        d.set_backups_note(ss(&bl.note));
        d.set_backups_empty_title(ss(bl.empty.as_ref().map_or("", |e| e.0.as_str())));
        d.set_backups_empty(ss(bl.empty.as_ref().map_or("", |e| e.1.as_str())));
        let mut brows = vec![];
        for day in &bl.days {
            let mut h = row();
            h.title = ss(&day.date);
            h.h = 32.0;
            brows.push(h);
            for b in &day.rows {
                let mut ir = row();
                ir.key = ss(&b.id);
                ir.title = ss(&b.title);
                ir.sub = ss(&b.meta);
                ir.icon = ss("hard-drive");
                ir.h = 64.0;
                ir.badges = model(vec![badge(
                    if b.is_world { "info" } else { "accent" },
                    &b.kind_badge,
                )]);
                ir.acts = model(vec![
                    act(
                        "restore",
                        "rotate-ccw",
                        &t("common.restore"),
                        !p.working,
                        false,
                    ),
                    act("delete", "trash-2", "", !p.working, false),
                ]);
                brows.push(ir);
            }
        }
        d.set_backup_rows(model(brows));
        // servers
        let h = servers::head();
        d.set_servers_title(ss(&h.title));
        d.set_servers_note(ss(&h.note));
        let list = p.servers.clone().unwrap_or_default();
        let (st, sb) = servers::empty();
        d.set_servers_empty(ss(&if p.servers.as_ref().is_some_and(Vec::is_empty) {
            format!("{st}. {sb}")
        } else {
            String::new()
        }));
        d.set_servers_locked(ss(&if running {
            servers::locked_note()
        } else {
            String::new()
        }));
        d.set_servers_head_acts(model(if p.horizon {
            vec![]
        } else {
            vec![
                act(
                    "check-all",
                    "refresh-cw",
                    &h.check,
                    servers::check_enabled(p.checking_servers, list.len()),
                    false,
                ),
                act("add", "plus", &h.add, !running, false),
            ]
        }));
        let srows = servers::rows(&list, &p.server_results, p.checking_servers, running);
        d.set_server_rows(model(
            srows
                .into_iter()
                .map(|r| {
                    let mut ir = row();
                    ir.key = ss(&r.index.to_string());
                    ir.title = ss(&r.name);
                    ir.sub = ss(&r.address);
                    ir.icon = ss("server");
                    ir.h = 76.0;
                    let mut badges = vec![];
                    match &r.status {
                        servers::Status::Checking => ir.extra = ss("…"),
                        servers::Status::NotChecked => {
                            ir.extra = ss(&t("instance_servers.not_checked"))
                        }
                        servers::Status::Offline { label, error } => {
                            badges.push(badge("bad", label));
                            ir.extra = ss(error);
                        }
                        servers::Status::Online { label, bars, line } => {
                            badges.push(badge("ok", label));
                            ir.extra = ss(&[r.motd.clone().unwrap_or_default(), line.clone()]
                                .into_iter()
                                .filter(|s| !s.is_empty())
                                .collect::<Vec<_>>()
                                .join(" · "));
                            ir.signal = bars.map_or(-1, i32::from);
                        }
                    }
                    ir.badges = model(badges);
                    ir.acts = model(vec![
                        act("check", "refresh-cw", "", !r.check_disabled, false),
                        act("edit", "pencil", "", !r.edit_disabled, false),
                        act("remove", "trash-2", "", !r.edit_disabled, false),
                    ]);
                    ir
                })
                .collect(),
        ));
    }

    // ================================================================ Screenshots

    fn load_shots(&mut self) {
        let id = self.page_id();
        let (tx, rx) = std::sync::mpsc::channel();
        for call in [
            screenshots::list_screenshots(&id),
            screenshots::screenshots_signature(&id),
        ] {
            let tx = tx.clone();
            self.core.bridge.spawn(call.name, call.args, move |r| {
                let _ = tx.send(r);
            });
        }
        drop(tx);
        let token = self.token;
        std::thread::spawn(move || {
            let r: Vec<_> = rx.iter().collect();
            let _ = slint::invoke_from_event_loop(move || {
                super::with_ctl(|c| {
                    if c.token != token {
                        return;
                    }
                    // the two answers arrive in either order: the array is the list, the string the signature
                    let mut rows = None;
                    let mut sig = String::new();
                    for x in r {
                        match x {
                            Ok(Value::Array(a)) => rows = Some(a),
                            Ok(Value::String(s)) => sig = s,
                            Ok(_) => {}
                            Err(e) => return c.toast_error(&e.message),
                        }
                    }
                    if let (Some(rows), Some(p)) = (rows, c.page.as_mut()) {
                        p.shots.loaded(rows, &sig);
                    }
                    c.render_instance();
                });
            });
        });
    }

    /// The folder's signature is polled while the gallery is open: new pictures appear while the game runs.
    pub fn poll_shots(&mut self) {
        let Some(p) = self.page.as_ref() else { return };
        if p.tab != "screenshots" || p.shots.shots.is_none() {
            return;
        }
        let (id, tick) = (
            p.id.clone(),
            (super::now_s() as u64).is_multiple_of(screenshots::POLL_MS / 1000),
        );
        if !tick {
            return;
        }
        self.run(screenshots::screenshots_signature(&id), |c, r| {
            if let Ok(v) = r {
                if c.page
                    .as_ref()
                    .is_some_and(|p| p.shots.changed(v.as_str().unwrap_or("")))
                {
                    c.load_shots();
                }
            }
        });
    }

    /// XMCL's content-card banner: the newest screenshots' thumbnails (the Screenshots tab's cache and decoder), up to four.
    pub(super) fn xm_banner(&mut self) {
        use crate::shell::ui::{Skin, XShot, XM};
        let Some(w) = self.ui() else { return };
        if !w.global::<Skin>().get_xmcl() {
            return;
        }
        let Some(p) = self.page.as_ref() else { return };
        let mut shown = p.shots.shown(super::now_s());
        shown.truncate(4);
        let (mut out, mut want) = (vec![], vec![]);
        for s in &shown {
            let id = s["id"].as_str().unwrap_or("");
            match p.tiles.peek(id) {
                Some(Some(dec)) => out.push(XShot {
                    pic: image_of(dec),
                    ok: true,
                }),
                Some(None) => {}
                None => want.push((
                    id.to_string(),
                    s["name"].as_str().unwrap_or("").to_string(),
                    s["thumb"] == true,
                )),
            }
        }
        w.global::<XM>().set_banner(model(out));
        let (token, dd, id) = (self.token, self.data_dir.clone(), p.id.clone());
        for (sid, name, has_thumb) in want {
            if let Some(path) = pics::shot_path(&dd, &id, &name) {
                let upload = (!has_thumb).then(|| (id.clone(), sid.clone()));
                if let Some(p) = self.page.as_mut() {
                    p.tiles.put(&sid, None);
                }
                queue(Job {
                    kind: Kind::Shot { upload },
                    key: sid,
                    path,
                    token,
                });
            }
        }
    }

    pub fn render_shots(&mut self) {
        let Some(w) = self.ui() else { return };
        let Some(p) = self.page.as_ref() else { return };
        let d = w.global::<IData>();
        let now = super::now_s();
        let off = super::offset();
        let shown = p.shots.shown(now);
        d.set_shots_count(ss(&p
            .shots
            .shots
            .as_ref()
            .map(|s| screenshots::count_line(s.len()))
            .unwrap_or_default()));
        d.set_shots_folder(ss(&t("instance_screenshots.open_screenshots_folder")));
        d.set_shots_search_label(ss(&t("shots.search")));
        d.set_shots_ranges(put(
            d.get_shots_ranges(),
            screenshots::RANGES
                .iter()
                .map(|r| ss(&screenshots::range_label(r.0)))
                .collect(),
        ));
        d.set_shots_range(
            screenshots::RANGES
                .iter()
                .position(|r| r.0 == p.shots.range)
                .unwrap_or(0) as i32,
        );
        d.set_shots_sorts(put(
            d.get_shots_sorts(),
            screenshots::SORTS
                .iter()
                .map(|s| ss(&screenshots::sort_label(s)))
                .collect(),
        ));
        d.set_shots_sort(
            screenshots::SORTS
                .iter()
                .position(|s| *s == p.shots.sort)
                .unwrap_or(0) as i32,
        );
        let bar = screenshots::bar(p.shots.picked.len());
        d.set_shots_selected(ss(bar.as_ref().map_or("", |b| b.text.as_str())));
        d.set_shots_bar(put(
            d.get_shots_bar(),
            bar.map_or(vec![], |b| {
                vec![
                    act("export", "download", &b.export, true, false),
                    act("delete", "trash-2", &b.delete, true, true),
                    act("clear", "", &b.clear, true, false),
                ]
            }),
        ));
        match screenshots::body(&p.shots, shown.len()) {
            screenshots::Body::Empty { title, body, .. }
            | screenshots::Body::NoMatch { title, body } => {
                d.set_shots_empty_title(ss(&title));
                d.set_shots_empty_body(ss(&body));
                d.set_shot_rows(shot_rows(d.get_shot_rows(), vec![]));
                return;
            }
            screenshots::Body::Loading => {
                d.set_shots_empty_title(ss(""));
                d.set_shot_rows(shot_rows(d.get_shot_rows(), vec![]));
                return;
            }
            screenshots::Body::Grid => d.set_shots_empty_title(ss("")),
        }
        // Prism: the grid sits beside the 172 px toolbar, inside the 162 px page list
        let gw = self.width - if crate::skin::prism_on() { 374.0 } else { 96.0 };
        let cols = screenshots::columns_for(gw.max(220.0));
        d.set_shot_columns(cols as i32);
        let layout = screenshots::layout_rows(&shown, cols, &p.shots.sort, off);
        let tile_w = ((gw - 12.0 * (cols as f32 - 1.0)) / cols as f32).max(100.0);
        let tile_h = tile_w * 9.0 / 16.0;
        // windowed rows: day headings 36 px, tile rows tile_h + 12
        let mut y = 0.0;
        let mut out = vec![];
        let mut want = vec![];
        let by_id: BTreeMap<&str, &Value> = shown
            .iter()
            .filter_map(|s| s["id"].as_str().map(|i| (i, s)))
            .collect();
        for r in &layout {
            let h = match r {
                screenshots::RowKind::Day { .. } => 36.0,
                screenshots::RowKind::Tiles { .. } => tile_h + 12.0,
            };
            let visible =
                y + h >= p.shots_scroll - 600.0 && y <= p.shots_scroll + p.shots_view + 600.0;
            if visible {
                match r {
                    screenshots::RowKind::Day { key, taken } => out.push(IShotRow {
                        key: ss(key),
                        y,
                        h,
                        day: ss(&screenshots::day_heading(*taken, off)),
                        tiles: model(vec![]),
                    }),
                    screenshots::RowKind::Tiles { key, ids } => {
                        let tiles = ids
                            .iter()
                            .filter_map(|i| by_id.get(i.as_str()))
                            .map(|s| {
                                let id = s["id"].as_str().unwrap_or("");
                                let name = s["name"].as_str().unwrap_or("");
                                let mut t = IShot {
                                    id: ss(id),
                                    name: ss(name),
                                    picked: p.shots.picked.contains(id),
                                    label: ss(&screenshots::tile_label(name)),
                                    pick_label: ss(&screenshots::select_label(name)),
                                    ..Default::default()
                                };
                                match p.tiles.peek(id) {
                                    Some(Some(dec)) => {
                                        t.pic = image_of(dec);
                                        t.has_pic = true;
                                    }
                                    Some(None) => {}
                                    None => want.push((
                                        id.to_string(),
                                        name.to_string(),
                                        s["thumb"] == true,
                                    )),
                                }
                                t
                            })
                            .collect::<Vec<_>>();
                        out.push(IShotRow {
                            key: ss(key),
                            y,
                            h,
                            day: ss(""),
                            tiles: model(tiles),
                        });
                    }
                }
            }
            y += h;
        }
        d.set_shot_rows(shot_rows(d.get_shot_rows(), out));
        d.set_shot_total(y);
        let (token, dd, id) = (self.token, self.data_dir.clone(), p.id.clone());
        for (sid, name, has_thumb) in want {
            if self.page.as_ref().is_some_and(|p| p.thumbs.waiting() > 400) {
                break;
            }
            if let Some(path) = pics::shot_path(&dd, &id, &name) {
                let upload = (!has_thumb).then(|| (id.clone(), sid.clone()));
                if let Some(p) = self.page.as_mut() {
                    p.tiles.put(&sid, None); // asked: do not ask again until the picture arrives
                }
                queue(Job {
                    kind: Kind::Shot { upload },
                    key: sid,
                    path,
                    token,
                });
            }
        }
        self.render_prism_extras();
    }

    /// The viewer (components/lightbox.js): Prev / Next / Save as / Delete over one big picture. Keys, zoom and pan are the
    /// kit's `Lightbox`; this stage shows the fitted picture and the buttons.
    fn open_viewer(&mut self, start: &str) {
        let Some(p) = self.page.as_ref() else { return };
        let shown = p.shots.shown(super::now_s());
        let items: Vec<crate::kit::lightbox::Shot> = shown
            .iter()
            .map(|s| crate::kit::lightbox::Shot {
                url: s["id"].as_str().unwrap_or("").into(),
                name: s["name"].as_str().unwrap_or("").into(),
                taken: s["taken"].as_i64().unwrap_or(0),
                size: s["size"].as_f64().unwrap_or(0.0),
                width: s["width"].as_u64().unwrap_or(0) as u32,
                height: s["height"].as_u64().unwrap_or(0) as u32,
                hdr: s["hdr"] == true,
            })
            .collect();
        let at = items.iter().position(|i| i.url == start).unwrap_or(0);
        let lb = std::rc::Rc::new(std::cell::RefCell::new(
            crate::kit::lightbox::Lightbox::new(items, at),
        ));
        self.viewer_draw(&lb);
        let l2 = lb.clone();
        self.open_dialog(
            "",
            "wide",
            "",
            vec![],
            vec![],
            move |c, b| {
                let id = l2
                    .borrow()
                    .current()
                    .map(|s| s.url.clone())
                    .unwrap_or_default();
                match b {
                    "prev" => {
                        l2.borrow_mut().go(-1);
                    }
                    "next" => {
                        l2.borrow_mut().go(1);
                    }
                    "save" => c.fire(screenshots::save_screenshot_as(&c.page_id(), &id)),
                    "wallpaper" => c.shot_wallpaper(&id),
                    "delete" => {
                        c.dialog_close();
                        c.shots_delete(vec![id]);
                        return;
                    }
                    _ => {
                        if let Some(w) = c.ui() {
                            w.global::<IData>().set_dialog_has_pic(false);
                            w.global::<IData>().set_dialog_pic(Image::default());
                        }
                        c.dialog_close();
                        return;
                    }
                }
                c.viewer_draw(&l2);
            },
            None,
        );
        self.viewer_draw(&lb);
    }

    /// lightbox "Set as wallpaper": the picture is re-encoded off the UI thread, then `set_background` adopts the config.
    pub(super) fn shot_wallpaper(&mut self, shot: &str) {
        let name = self
            .page
            .as_ref()
            .and_then(|p| p.shots.shots.as_ref())
            .and_then(|l| {
                l.iter()
                    .find(|s| s["id"] == shot)
                    .and_then(|s| s["name"].as_str().map(String::from))
            })
            .unwrap_or_default();
        let Some(path) = pics::shot_path(&self.data_dir, &self.page_id(), &name) else {
            return;
        };
        std::thread::spawn(move || {
            let b64 = screenshots::wallpaper_b64(&path);
            let _ = slint::invoke_from_event_loop(move || {
                super::with_ctl(|c| match b64 {
                    Err(e) => c.toast_error(&e),
                    Ok(b64) => c.run_global(screenshots::set_background(&b64), |c, r| match r {
                        Ok(cfg) => {
                            c.core.adopt_config(cfg);
                            c.toast_ok(&t("shots.wallpaper_set"));
                        }
                        Err(e) => c.toast_error(&e.message),
                    }),
                });
            });
        });
    }

    fn viewer_draw(
        &mut self,
        lb: &std::rc::Rc<std::cell::RefCell<crate::kit::lightbox::Lightbox>>,
    ) {
        let (name, meta, count, prev_off, next_off, id) = {
            let l = lb.borrow();
            let cur = l.current().cloned();
            (
                cur.as_ref().map(|s| s.name.clone()).unwrap_or_default(),
                l.meta(super::now_s() as i64, super::offset()),
                l.count_text(),
                l.prev_disabled(),
                l.next_disabled(),
                cur.map(|s| s.url).unwrap_or_default(),
            )
        };
        if let Some(w) = self.ui() {
            let d = w.global::<IData>();
            d.set_dialog_title(ss(&name));
            d.set_dialog_has_pic(false);
            d.set_dialog_status(ss(&format!("{count} · {meta}")));
        }
        self.dialog_buttons(vec![
            act(
                "prev",
                "chevron-left",
                &t("lightbox.previous_screenshot"),
                !prev_off,
                false,
            ),
            act(
                "next",
                "chevron-right",
                &t("lightbox.next_screenshot"),
                !next_off,
                false,
            ),
            act("save", "download", &t("lightbox.save_as"), true, false),
            act(
                "wallpaper",
                "image",
                &t("lightbox.set_wallpaper"),
                true,
                false,
            ),
            act("delete", "trash-2", &t("common.delete"), true, true),
            act("close", "", &t("common.close"), true, false),
        ]);
        let (dd, pid) = (self.data_dir.clone(), self.page_id());
        let token = self.token;
        let name2 = self
            .page
            .as_ref()
            .and_then(|p| p.shots.shots.as_ref())
            .and_then(|l| {
                l.iter()
                    .find(|s| s["id"] == id.as_str())
                    .and_then(|s| s["name"].as_str().map(String::from))
            })
            .unwrap_or_default();
        if let Some(path) = pics::shot_path(&dd, &pid, &name2) {
            queue(Job {
                kind: Kind::Viewer,
                key: id,
                path,
                token,
            });
        }
    }

    /// The VortexMC layout's "Change icon": a grid of the icon tiles beside a preview; nothing changes until "Use".
    fn icon_grid_dialog(&mut self, id: &str, current: &str) {
        let inst = self
            .page
            .as_ref()
            .filter(|p| p.id == id)
            .map(|p| p.instance.clone())
            .or_else(|| {
                let l = self.list.as_ref()?;
                l.list.iter().find(|i| i["id"] == id).cloned()
            })
            .unwrap_or_default();
        let keys = crate::icons::block_keys();
        let mut f = field("iconpick", "icon", inst["name"].as_str().unwrap_or(""));
        f.hint = ss(&crate::kit::play::instance_label(
            &crate::kit::play::Inst::from_value(&inst),
        ));
        f.options = model(
            keys.iter()
                .map(|k| ss(&crate::kit::instance_icon::key_name(k)))
                .collect(),
        );
        f.keys = model(keys.iter().map(|k| ss(k)).collect());
        f.current = keys
            .iter()
            .position(|k| *k == current)
            .map_or(-1, |i| i as i32);
        let buttons = |chosen: bool| {
            vec![
                super::dialogs::plain("cancel", &t("common.cancel")),
                super::dialogs::primary("use", &t("instance_icon.use_this_icon"), chosen),
            ]
        };
        let picked = std::rc::Rc::new(std::cell::Cell::new(f.current));
        let (seen, idc, ks) = (picked.clone(), id.to_string(), keys.clone());
        self.open_dialog(
            &t("instance_icon.change_icon"),
            "icons",
            &t("instance_icon.shown_where"),
            vec![f.clone()],
            buttons(f.current >= 0),
            move |c, a| {
                let key = ks.get(seen.get().max(0) as usize).copied();
                c.dialog_close();
                if let (true, Some(k)) = (a == "use", key) {
                    let (m, k) = crate::kit::instance_icon::set_call(k);
                    c.run(u5::call(m, vec![json!(idc), json!(k)]), |c, r| match r {
                        Ok(_) => c.reload_page_data(),
                        Err(e) => c.toast_error(&e.message),
                    });
                }
            },
            Some(Box::new(move |c, _, ev| {
                if let FieldEv::Choose(i) = ev {
                    picked.set(i);
                    f.current = i;
                    c.dialog_fields(vec![f.clone()]);
                    c.dialog_buttons(buttons(true));
                }
            })),
        );
    }

    pub fn icon_dialog(&mut self, id: &str, current: &str) {
        if crate::u6host::unified() {
            return self.icon_grid_dialog(id, current);
        }
        let (glyphs, blocks) = crate::kit::instance_icon::picker_keys();
        let keys: Vec<&'static str> = glyphs.into_iter().chain(blocks).collect();
        let mut f = field("radio", "icon", &t("instance_icon.icons"));
        f.options = model(
            keys.iter()
                .map(|k| ss(&crate::kit::instance_icon::key_name(k)))
                .collect(),
        );
        // the picker grid draws each choice: a Lucide sprite name in `icons`, or a pixel block's key in `keys`
        f.icons = model(
            keys.iter()
                .map(|k| {
                    ss(crate::kit::instance_icon::GLYPHS
                        .iter()
                        .find(|g| g.0 == *k)
                        .map_or("", |g| g.1))
                })
                .collect(),
        );
        f.keys = model(
            keys.iter()
                .map(|k| {
                    ss(
                        if crate::kit::instance_icon::GLYPHS.iter().any(|g| g.0 == *k) {
                            ""
                        } else {
                            k
                        },
                    )
                })
                .collect(),
        );
        f.current = keys
            .iter()
            .position(|k| *k == current)
            .map_or(-1, |i| i as i32);
        let idc = id.to_string();
        let ks = keys.clone();
        self.open_dialog(
            &t("instance_icon.change_icon"),
            "modal",
            "",
            vec![f],
            vec![act("cancel", "", &t("common.cancel"), true, false)],
            |c, _| c.dialog_close(),
            Some(Box::new(move |c, _, ev| {
                if let FieldEv::Choose(i) = ev {
                    if let Some(k) = ks.get(i as usize) {
                        let (m, key) = crate::kit::instance_icon::set_call(k);
                        c.dialog_close();
                        c.run(u5::call(m, vec![json!(idc), json!(key)]), |c, r| match r {
                            Ok(_) => c.reload_page_data(),
                            Err(e) => c.toast_error(&e.message),
                        });
                    }
                }
            })),
        );
    }

    fn shots_delete(&mut self, ids: Vec<String>) {
        let id = self.page_id();
        let call = if ids.len() == 1 {
            screenshots::delete_screenshot(&id, &ids[0])
        } else {
            screenshots::delete_screenshots(&id, &ids)
        };
        let name = ids
            .first()
            .and_then(|i| {
                self.page
                    .as_ref()
                    .and_then(|p| p.shots.shots.as_ref())
                    .and_then(|s| {
                        s.iter()
                            .find(|x| x["id"] == i.as_str())
                            .and_then(|x| x["name"].as_str().map(String::from))
                    })
            })
            .unwrap_or_default();
        let n = ids.len();
        self.run(call, move |c, r| match r {
            Err(e) => c.toast_error(&e.message),
            Ok(trash) => {
                if let Some(p) = c.page.as_mut() {
                    p.shots.remove(&ids);
                }
                let trash_ids: Vec<String> = match &trash {
                    Value::Array(a) => a
                        .iter()
                        .filter_map(|x| x.as_str().map(String::from))
                        .collect(),
                    Value::String(s) => vec![s.clone()],
                    _ => vec![],
                };
                let msg = if n == 1 {
                    screenshots::deleted_toast(&name)
                } else {
                    screenshots::deleted_many_toast(n)
                };
                c.toast(
                    "info",
                    &msg,
                    Some((
                        t("common.undo"),
                        Box::new(move |c: &mut Ctl| {
                            for tid in &trash_ids {
                                c.fire(screenshots::restore_trash(tid));
                            }
                            c.load_shots();
                            c.toast_info(&screenshots::restored_toast());
                        }),
                    )),
                );
                c.render_instance();
            }
        });
    }

    // ================================================================ Console

    pub fn start_console(&mut self) {
        let id = self.page_id();
        if let Some(f) = self.feed.attach(&id) {
            self.fetch_console(f);
        }
        self.render_instance();
    }

    pub fn fetch_console(&mut self, f: console::Fetch) {
        let call = console::get_console(&f.id, f.after);
        self.run_global(call, move |c, r| match r {
            Ok(v) => {
                let (changed, next) = c.feed.replied(&f, &console::parse_lines(&v));
                if let Some(n) = next {
                    c.fetch_console(n);
                }
                if changed {
                    c.console_changed(&f.id);
                }
            }
            Err(_) => c.feed.failed(&f), // the next pass tries again
        });
    }

    pub fn console_changed(&mut self, id: &str) {
        if self
            .page
            .as_ref()
            .is_some_and(|p| p.id == id && p.tab == "console")
        {
            self.render_instance();
        }
    }

    pub fn render_console(&mut self) {
        let Some(w) = self.ui() else { return };
        let Some(p) = self.page.as_ref() else { return };
        let d = w.global::<IData>();
        let lines = self.feed.lines(&p.id);
        let rows = p.console.rows(lines);
        d.set_console_search_label(ss(&console::search_label()));
        d.set_console_levels(put(
            d.get_console_levels(),
            console::levels().iter().map(|l| ss(&l.1)).collect(),
        ));
        d.set_console_level(i32::from(p.console.min_rank) - 1);
        d.set_console_follow(p.console.follow);
        d.set_console_follow_label(ss(&console::follow_label()));
        d.set_console_export(ss(&t("common.export")));
        d.set_console_copy_text(ss(&p.console.text(lines)));
        match p.console.empty(lines) {
            Some((_, title, body)) => {
                d.set_console_empty_title(ss(&title));
                d.set_console_empty_body(ss(&body));
            }
            None => d.set_console_empty_title(ss("")),
        }
        // windowed lines: only the ones near the view exist as widgets; follow keeps the end in view
        let n = rows.len();
        let lh = console::LINE_PX;
        let total = n as f32 * lh;
        let scroll = if p.console.follow {
            (total - p.console_view).max(0.0)
        } else {
            p.console_scroll
        };
        let first = (((scroll - 400.0) / lh).floor().max(0.0) as usize).min(n);
        let last = (((scroll + p.console_view + 400.0) / lh).ceil() as usize).min(n);
        let out: Vec<ILine> = rows[first..last]
            .iter()
            .enumerate()
            .map(|(k, l)| ILine {
                y: (first + k) as f32 * lh,
                text: ss(&l.text),
                level: i32::from(console::rank(&l.level)),
                hit: p.console.hit == Some(first + k),
            })
            .collect();
        d.set_console_lines(sync(
            d.get_console_lines(),
            out,
            |a, b| a == b,
            |a, b| a.y == b.y,
        ));
        d.set_console_total(total);
        let state = self.game_state(&p.id).unwrap_or_default();
        match console::crash_banner(p.instance["type"].as_str().unwrap_or(""), &state) {
            Some((t1, b, a)) => {
                d.set_console_crash_title(ss(&t1));
                d.set_console_crash_body(ss(&b));
                d.set_console_crash_action(ss(&a));
            }
            None => d.set_console_crash_title(ss("")),
        }
        self.render_prism_extras();
    }

    // ================================================================ Health + repair

    pub fn load_health(&mut self, _show: bool) {
        let id = self.page_id();
        self.run(issues::check_health(&id), |c, r| {
            match r {
                Ok(report) => {
                    let summary = report["summary"].clone();
                    let pid = c.page_id();
                    c.core.store.set(|s| {
                        let mut health = s.health.clone();
                        health.insert(pid.clone(), summary.clone());
                        crate::store::AppState {
                            health,
                            ..s.clone()
                        }
                    });
                    if let Some(p) = c.page.as_mut() {
                        p.report = Some(report);
                        p.health_busy = false;
                    }
                }
                Err(e) => {
                    if let Some(p) = c.page.as_mut() {
                        p.health_busy = false;
                    }
                    c.toast_error(&e.message);
                }
            }
            c.render_instance();
        });
    }

    fn load_verify(&mut self) {
        let id = self.page_id();
        self.run(repair::get_verify_report(&id), |c, r| {
            if let (Ok(v), Some(p)) = (r, c.page.as_mut()) {
                p.verify = Some(v);
            }
            c.render_instance();
        });
    }

    pub(super) fn health_act(&mut self, scope: &str, key: &str, action: &str) {
        let id = self.page_id();
        match (scope, action) {
            ("health-head", "safe-mode") => {
                let (name, horizon) = self
                    .page
                    .as_ref()
                    .map(|p| (p.name(), p.horizon))
                    .unwrap_or_default();
                self.safe_mode_dialog(&id, &name, horizon);
            }
            ("health-head", "check") => {
                if let Some(p) = self.page.as_mut() {
                    p.health_busy = true;
                }
                self.load_health(true);
            }
            ("health-head", "toggle-ignored") => {
                if let Some(p) = self.page.as_mut() {
                    p.show_ignored = !p.show_ignored;
                }
                self.render_instance();
            }
            ("findings", a) if a.starts_with("fix:") => {
                let n: usize = a[4..].parse().unwrap_or(0);
                let Some(f) = self
                    .page
                    .as_ref()
                    .and_then(|p| p.report.as_ref())
                    .and_then(|r| r["findings"].as_array())
                    .and_then(|l| l.iter().find(|f| f["id"] == key).cloned())
                else {
                    return;
                };
                match health::run_fix(&id, &f, n) {
                    health::Fix::Go(h) => self.navigate(&h),
                    health::Fix::Call(call) => {
                        if let Some(p) = self.page.as_mut() {
                            p.health_busy = true;
                        }
                        self.run(call, move |c, r| {
                            if let Some(p) = c.page.as_mut() {
                                p.health_busy = false;
                            }
                            match r {
                                Ok(res) => c.fix_done(res),
                                Err(e) => c.toast_error(&e.message),
                            }
                            c.load_health(true);
                            c.reload_page_data();
                        });
                    }
                }
            }
            ("findings", "ignore") => {
                let Some(f) = self
                    .page
                    .as_ref()
                    .and_then(|p| p.report.as_ref())
                    .and_then(|r| r["findings"].as_array())
                    .and_then(|l| l.iter().find(|f| f["id"] == key).cloned())
                else {
                    return;
                };
                let ask = issues::ask_reason(&f);
                let mut input = field("text", "reason", &ask.aria);
                input.placeholder = ss(&ask.placeholder);
                let (fid, idc) = (key.to_string(), id.clone());
                self.open_dialog(
                    &ask.title,
                    "modal",
                    &ask.body,
                    vec![input],
                    vec![
                        act("cancel", "", &ask.cancel, true, false),
                        act("ok", "primary", &ask.ok, true, false),
                    ],
                    move |c, b| {
                        if b != "ok" {
                            c.dialog_close();
                            return;
                        }
                        let text = c
                            .dlg
                            .as_ref()
                            .map(|d| d.fields[0].text.to_string())
                            .unwrap_or_default();
                        if let Some(r) = issues::reason(&text) {
                            c.dialog_close();
                            c.run(
                                issues::ignore_health_issue(&idc, &fid, &r),
                                |c, r| match r {
                                    Ok(report) => {
                                        if let Some(p) = c.page.as_mut() {
                                            p.report = Some(report);
                                        }
                                        c.toast_info(&issues::ignored_toast());
                                        c.render_instance();
                                    }
                                    Err(e) => c.toast_error(&e.message),
                                },
                            );
                        }
                    },
                    Some(Box::new(|c, _, ev| {
                        if let (FieldEv::Edit(v) | FieldEv::Commit(v), Some(d)) =
                            (ev, c.dlg.as_mut())
                        {
                            d.fields[0].text = ss(&v);
                        }
                    })),
                );
            }
            ("findings", "unignore") => {
                self.run(issues::unignore_health_issue(&id, key), |c, r| match r {
                    Ok(report) => {
                        if let Some(p) = c.page.as_mut() {
                            p.report = Some(report);
                        }
                        c.render_instance();
                    }
                    Err(e) => c.toast_error(&e.message),
                });
            }
            ("repair", job) => self.repair_job(job),
            _ => {}
        }
    }

    fn fix_done(&mut self, res: Value) {
        let msg = res["message"].as_str().unwrap_or("").to_string();
        let id = self.page_id();
        let undo = res.get("undo").filter(|u| !u.is_null()).cloned();
        let finish = move |c: &mut Ctl| {
            let text = if msg.is_empty() {
                t("health.done")
            } else {
                msg.clone()
            };
            match undo.clone() {
                Some(u) => {
                    let calls = health::undo_calls(&id, &u);
                    c.toast(
                        "success",
                        &text,
                        Some((
                            t("common.undo"),
                            Box::new(move |c: &mut Ctl| {
                                for call in calls {
                                    c.fire(call);
                                }
                                c.toast_info(&t("health.change_undone"));
                                c.load_health(true);
                            }),
                        )),
                    );
                }
                None => c.toast_ok(&text),
            }
        };
        if let Some(tid) = res["task"]["id"].as_str().map(String::from) {
            self.toast_info(&format!("{}…", res["message"].as_str().unwrap_or("")));
            self.wait(&tid, move |c, w| {
                if w.state == "error" {
                    c.toast_error(&w.error.unwrap_or_else(|| t("common.that_did_not_work")));
                } else if w.state == "done" {
                    finish(c);
                }
                c.load_health(true);
            });
        } else {
            finish(self);
        }
    }

    fn repair_job(&mut self, job: &str) {
        let id = self.page_id();
        let (j, call) = match job {
            "verify" => (repair::Job::Verify, repair::verify_instance_files(&id)),
            "files" => (repair::Job::Files, repair::repair_instance(&id)),
            "loader" => (repair::Job::Loader, repair::reinstall_loader(&id)),
            _ => {
                let (title, body, ok) = repair::reset_dialog();
                self.confirm(&title, &body, &ok, true, move |c| {
                    let id = c.page_id();
                    if let Some(p) = c.page.as_mut() {
                        p.repair_busy = Some(repair::Job::Reset);
                    }
                    c.run(repair::reset_instance_config(&id), move |c, r| {
                        if let Some(p) = c.page.as_mut() {
                            p.repair_busy = None;
                        }
                        match r {
                            Ok(res) => {
                                let backup = res["backup"].clone();
                                let id2 = id.clone();
                                c.toast(
                                    "success",
                                    &repair::config_reset_toast(),
                                    Some((
                                        t("common.restore"),
                                        Box::new(move |c: &mut Ctl| {
                                            c.run_global(
                                                repair::restore_instance_config(&id2, &backup),
                                                |c, r| match r {
                                                    Ok(_) => c.toast_info(
                                                        &repair::config_restored_toast(),
                                                    ),
                                                    Err(e) => c.toast_error(&e.message),
                                                },
                                            );
                                        }),
                                    )),
                                );
                            }
                            Err(e) => c.toast_error(&e.message),
                        }
                        c.render_instance();
                    });
                    c.render_instance();
                });
                return;
            }
        };
        if let Some(p) = self.page.as_mut() {
            p.repair_busy = Some(j);
        }
        self.render_instance();
        self.run(call, move |c, r| match r {
            Err(e) => {
                if let Some(p) = c.page.as_mut() {
                    p.repair_busy = None;
                }
                c.toast_error(&e.message);
                c.render_instance();
            }
            Ok(task) => {
                let tid = task["id"].as_str().unwrap_or("").to_string();
                if let Some(p) = c.page.as_mut() {
                    p.repair_task = Some(tid.clone());
                }
                let t2 = tid.clone();
                c.wait(&t2, move |c, w| {
                    let msg = c
                        .core
                        .store
                        .get()
                        .tasks
                        .get(&tid)
                        .and_then(|t| t["message"].as_str())
                        .unwrap_or("")
                        .to_string();
                    if let Some(p) = c.page.as_mut() {
                        p.repair_busy = None;
                        p.repair_task = None;
                        p.repair_text.clear();
                    }
                    if w.state == "error" {
                        c.toast_error(&repair::failed_text(j, w.error.as_deref().unwrap_or("")));
                    } else if w.state == "done" {
                        if j == repair::Job::Verify {
                            c.load_verify();
                        } else {
                            c.toast_ok(&repair::done_text(j, &msg));
                        }
                    }
                    c.load_health(true);
                    c.reload_page_data();
                });
            }
        });
    }

    pub fn render_health(&mut self) {
        let Some(w) = self.ui() else { return };
        let running = self.page.as_ref().is_some_and(|p| self.running(&p.id));
        let Some(p) = self.page.as_ref() else { return };
        let d = w.global::<IData>();
        let (now, off) = (super::now_s() as i64, super::offset());
        if let Some(r) = &p.report {
            let h = issues::head(r, running, now, off);
            d.set_health_head_title(ss(&h.title));
            d.set_health_head_sub(ss(&h.sub));
            d.set_health_banner(ss(h.running_banner.as_deref().unwrap_or("")));
            d.set_health_head_acts(model(vec![
                act(
                    "safe-mode",
                    "shield-check",
                    &h.safe_mode,
                    !p.health_busy && !running,
                    false,
                ),
                act("check", "refresh-cw", &h.check_again, !p.health_busy, false),
            ]));
            let findings = r["findings"].as_array().cloned().unwrap_or_default();
            let (et, eb) = if findings.is_empty() {
                issues::empty_card(r, &p.instance, now, off)
            } else {
                (String::new(), String::new())
            };
            d.set_health_empty_title(ss(&et));
            d.set_health_empty_body(ss(&eb));
            let mk = |f: &Value, ignored: bool| {
                let x = issues::finding(f, ignored, p.health_busy, running);
                let mut ir = row();
                ir.key = ss(&x.id);
                ir.title = ss(&x.title);
                ir.sub = ss(&x.detail);
                ir.extra = ss(&[
                    x.mods.clone(),
                    x.evidence.clone(),
                    x.ignored_reason.clone().unwrap_or_default(),
                ]
                .into_iter()
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join(" · "));
                ir.icon = ss(health::sev_icon(f["severity"].as_str().unwrap_or("")));
                ir.h = 92.0;
                ir.badges = model(vec![badge(x.severity_kind, &x.severity)]);
                let mut acts: Vec<_> = x
                    .fixes
                    .iter()
                    .enumerate()
                    .map(|(n, b)| act(&format!("fix:{n}"), b.icon, &b.label, !b.disabled, false))
                    .collect();
                if let Some(i) = &x.ignore {
                    acts.push(act(
                        "ignore",
                        "",
                        i,
                        issues::can_ignore(p.health_busy),
                        false,
                    ));
                }
                if let Some(u) = &x.unignore {
                    acts.push(act("unignore", "", u, !p.health_busy, false));
                }
                ir.acts = model(acts);
                ir
            };
            let mut rows: Vec<IRow> = findings.iter().map(|f| mk(f, false)).collect();
            let ignored = r["ignored"].as_array().cloned().unwrap_or_default();
            if !ignored.is_empty() {
                let mut t = row();
                t.key = ss("toggle-ignored");
                t.title = ss(&issues::ignored_toggle(ignored.len(), p.show_ignored));
                t.h = 48.0;
                t.acts = model(vec![act("toggle-ignored", "", &t.title, true, false)]);
                rows.push(t);
                if p.show_ignored {
                    rows.extend(ignored.iter().map(|f| mk(f, true)));
                }
            }
            d.set_finding_rows(model(rows));
        }
        // repair
        if p.horizon {
            d.set_repair_title(ss(""));
            d.set_repair_rows(model(vec![]));
        } else {
            let (title, sub) = repair::head();
            d.set_repair_title(ss(&title));
            d.set_repair_sub(ss(&sub));
            let off_b = repair::off(p.repair_busy.is_some(), running);
            let loader = p.instance["loader"].as_str().unwrap_or("");
            let mut rows: Vec<IRow> = repair::rows(loader, p.verify.as_ref())
                .into_iter()
                .map(|r| {
                    let mut ir = row();
                    ir.key = ss(match r.job {
                        repair::Job::Verify => "verify",
                        repair::Job::Files => "files",
                        repair::Job::Loader => "loader",
                        repair::Job::Reset => "reset",
                    });
                    ir.title = ss(&r.title);
                    ir.sub = ss(&r.text);
                    ir.h = 84.0;
                    if r.job == repair::Job::Verify {
                        ir.extra = ss(&repair::verify_detail(p.verify.as_ref()).join("; "));
                        if let Some((l, k)) = repair::verdict(p.verify.as_ref()) {
                            ir.badges = model(vec![badge(k, &l)]);
                        }
                    }
                    ir.wrap = true;
                    ir.acts_sub =
                        model(vec![act(ir.key.as_str(), r.icon, &r.button, !off_b, false)]);
                    ir
                })
                .collect();
            rows.truncate(4);
            d.set_repair_rows(model(rows));
            let (prog, msg) = p
                .repair_task
                .as_deref()
                .map_or((None, String::new()), |id| self.task_progress(id));
            d.set_repair_bar(if p.repair_busy.is_some() {
                prog.map_or(-1.0, |x| x as f32)
                    .max(if prog.is_some() { 0.0 } else { -1.0 })
            } else {
                -1.0
            });
            d.set_repair_progress(ss(&msg));
            let _ = d.get_repair_bar();
        }
    }

    // ================================================================ Settings + performance

    fn load_perf(&mut self) {
        if self.page.as_ref().is_none_or(|p| p.horizon) {
            return;
        }
        let id = self.page_id();
        self.run(u5::performance::get_performance(&id), |c, r| {
            if let (Ok(v), Some(p)) = (r, c.page.as_mut()) {
                p.perf = Some(v);
            }
            c.render_instance();
        });
    }

    /// Each setting saves on change; a risky one asks first (`confirm_required`).
    fn save_setting(&mut self, patch: Value) {
        let id = self.page_id();
        let p2 = patch.clone();
        self.run(
            settings::update_instance(&id, &patch, false),
            move |c, r| match settings::after_save(r.clone(), false) {
                settings::SaveStep::Saved => c.saved(r.unwrap_or_default()),
                settings::SaveStep::Fail(m) => {
                    c.toast_error(&m);
                    c.render_instance();
                }
                settings::SaveStep::Confirm(risks) => {
                    let id = c.page_id();
                    c.risk_dialog(&risks, move |c| {
                        c.run(settings::update_instance(&id, &p2, true), |c, r| match r {
                            Ok(v) => c.saved(v),
                            Err(e) => {
                                c.toast_error(&e.message);
                                c.render_instance();
                            }
                        });
                    });
                }
            },
        );
    }

    fn saved(&mut self, inst: Value) {
        if let Some(p) = self.page.as_mut() {
            if let (Some(o), Some(n)) = (p.instance.as_object_mut(), inst.as_object()) {
                for (k, v) in n {
                    o.insert(k.clone(), v.clone());
                }
            }
            p.perf = None;
        }
        self.load_perf();
        self.render_instance();
    }

    fn perf_save(&mut self, call: u5::Call) {
        if let Some(p) = self.page.as_mut() {
            p.busy = true;
        }
        self.render_instance();
        self.run(call, |c, r| {
            if let Some(p) = c.page.as_mut() {
                p.busy = false;
            }
            match r {
                Ok(_) => c.reload_page_data(),
                Err(e) => c.toast_error(&e.message),
            }
            c.load_perf_now();
        });
    }

    fn load_perf_now(&mut self) {
        if let Some(p) = self.page.as_mut() {
            p.perf = None;
        }
        self.load_perf();
    }

    pub fn render_settings(&mut self) {
        let Some(w) = self.ui() else { return };
        let running = self.page.as_ref().is_some_and(|p| self.running(&p.id));
        let Some(p) = self.page.as_ref() else { return };
        let d = w.global::<IData>();
        let ui = self.ui_config();
        let mut f = vec![];
        let sheets = settings::sheets(p.horizon);
        let num = |key: &str, label: &str, hint: &str, v: &Value| {
            let mut x = field("number", key, label);
            x.hint = ss(hint);
            x.text = ss(&v
                .as_f64()
                .filter(|n| *n > 0.0)
                .map(|n| (n as i64).to_string())
                .unwrap_or_default());
            x.placeholder = ss(&t("common.default"));
            x
        };
        let prism = crate::skin::prism_on();
        for sh in &sheets {
            if prism && !f.is_empty() {
                f.push(field("cardbreak", "", ""));
            }
            f.push(field("head", "", &sh.title));
            for r in &sh.rows {
                match r.key {
                    "name" => {
                        let mut x = field("text", "name", &r.label);
                        x.text = ss(p.instance["name"].as_str().unwrap_or(""));
                        f.push(x);
                    }
                    "window" => {
                        let (wl, by, hl) = settings::window_unit_labels();
                        let _ = (&wl, &hl);
                        let w = num("width", &r.label, &r.hint, &p.instance["width"]);
                        let h = num("height", &r.label, "", &p.instance["height"]);
                        let mut x = field("pair", "window", &r.label);
                        x.hint = ss(&r.hint);
                        x.text = w.text.clone();
                        x.placeholder = w.placeholder.clone();
                        x.options = model(vec![h.text.clone(), ss(&by), ss("px")]);
                        f.push(x);
                    }
                    "preset" => {
                        let (opts, bound) = settings::preset_options(&ui, &p.id);
                        let mut x = field("select", "preset", &r.label);
                        x.hint = ss(&r.hint);
                        x.current = opts.iter().position(|o| o.0 == bound).unwrap_or(0) as i32;
                        x.options = model(opts.iter().map(|o| ss(&o.1)).collect());
                        f.push(x);
                    }
                    "memory_mb" => {
                        let mut x = field("number", "memory_mb", &r.label);
                        x.hint = ss(&r.hint);
                        x.text =
                            ss(&(p.instance["memory_mb"].as_f64().unwrap_or(0.0) as i64)
                                .to_string());
                        f.push(x);
                    }
                    k => {
                        let mut x = field("text", k, &r.label);
                        x.hint = ss(&r.hint);
                        x.text = ss(p.instance[k].as_str().unwrap_or(""));
                        x.placeholder = ss(&settings::placeholder(k));
                        f.push(x);
                    }
                }
            }
        }
        if w.global::<crate::shell::ui::Skin>().get_xmcl() {
            // XMCL's Versions card: what the instance runs, and the loader picker behind one button
            let loader = p.instance["loader"].as_str().unwrap_or("");
            f.push(field("cardbreak", "", ""));
            f.push(field("head", "", &t("xmcllayout.versions")));
            let mut mc = field("kv", "", &t("prismlayout.minecraft"));
            mc.text = ss(p.instance["mc_version"].as_str().unwrap_or(""));
            f.push(mc);
            if !loader.is_empty() {
                let mut lv = field("kv", "", &crate::kit::play::loader_name(loader));
                lv.text = ss(p.instance["loader_version"].as_str().unwrap_or(""));
                f.push(lv);
            }
            let mut b = field("button", "loader", &t("prismlayout.change_version"));
            b.icon = ss("layers");
            b.enabled = !running;
            f.push(b);
        }
        if !p.horizon {
            let (title, sub) = u5::performance::head();
            f.push(field("cardbreak", "", ""));
            f.push(field("head", "", &title));
            f.push(field("note", "", &sub));
            if let Some(v) = &p.perf {
                let m = u5::performance::memory(v, p.instance["mc_version"].as_str().unwrap_or(""));
                let lock = u5::performance::locked(p.busy, running);
                let mut s = field("slider", "perf-memory", &m.head);
                s.value = ((m.value_gb - m.min_gb) / (m.max_gb - m.min_gb).max(0.5)) as f32;
                s.text = ss(&format!("{} GB", m.value_gb));
                s.hint = ss(&m.note);
                s.enabled = !lock;
                f.push(s);
                if !m.recommended {
                    let mut b = field("button", "perf-use", &m.use_label);
                    b.enabled = !lock;
                    b.icon = ss("zap");
                    f.push(b);
                }
                let pr = u5::performance::presets(v);
                let mut r = field("radio", "perf-preset", &pr.head);
                r.hint = ss(&pr.note);
                // titles in `options`, their one-line descriptions in `variants` (the option cards of the default look)
                r.options = model(pr.options.iter().map(|o| ss(&o.title)).collect());
                r.variants = model(
                    pr.options
                        .iter()
                        .map(|o| {
                            ss(&format!(
                                "{}{}",
                                o.hint,
                                o.fits
                                    .as_ref()
                                    .map(|x| format!(" ({x})"))
                                    .unwrap_or_default()
                            ))
                        })
                        .collect(),
                );
                r.current = pr
                    .options
                    .iter()
                    .position(|o| o.id == pr.value)
                    .unwrap_or(0) as i32;
                r.enabled = !lock;
                f.push(r);
                let fa = u5::performance::fast(p.instance["loader"].as_str().unwrap_or(""));
                f.push(field("head", "", &fa.head));
                f.push(field("note", "", &fa.note));
                let mut b = field("button", "fast", &fa.button);
                b.enabled = fa.enabled_for && !lock;
                f.push(b);
            }
        }
        let (dt, dtext, dact) = settings::danger();
        f.push(field("cardbreak", "", ""));
        f.push(field("head", "", &dt));
        f.push(field("note", "", &dtext));
        let mut b = field("button", "delete", &dact);
        b.danger = true;
        f.push(b);
        let mut g = groups(f, false);
        // Prism has Performance as a page of its own: the second card
        if prism {
            prism_titles(&mut g);
            if !p.horizon && g.len() > 3 {
                d.set_perf_groups(model(vec![g.remove(2)]));
            }
        }
        d.set_settings_groups(model(g));
        self.render_prism_extras();
    }

    fn setting_event(&mut self, key: &str, ev: FieldEv) {
        let id = self.page_id();
        match (key, ev) {
            ("name" | "java_path" | "jvm_args", FieldEv::Commit(v)) => {
                if self
                    .page
                    .as_ref()
                    .is_some_and(|p| p.instance[key].as_str().unwrap_or("") != v)
                {
                    self.save_setting(settings::text_patch(key, &v));
                }
            }
            ("width" | "height" | "memory_mb", FieldEv::Commit(v)) => {
                let (min, max) = if key == "memory_mb" {
                    (settings::MEMORY_MIN, settings::MEMORY_MAX)
                } else {
                    (0.0, settings::WINDOW_MAX)
                };
                let n = v
                    .trim()
                    .parse::<f64>()
                    .unwrap_or(if key == "memory_mb" {
                        settings::MEMORY_MIN
                    } else {
                        0.0
                    })
                    .clamp(min, max);
                self.save_setting(settings::number_patch(key, n));
            }
            ("preset", FieldEv::Choose(i)) => {
                let ui = self.ui_config();
                let (opts, _) = settings::preset_options(&ui, &id);
                let pid = opts
                    .get(i as usize)
                    .map_or("", |o| o.0.as_str())
                    .to_string();
                self.bind_look(&pid);
            }
            ("perf-memory", FieldEv::Slide(x)) => {
                if let Some(m) = self
                    .page
                    .as_ref()
                    .and_then(|p| p.perf.as_ref())
                    .map(|v| u5::performance::memory(v, ""))
                {
                    let gb = m.min_gb + x * (m.max_gb - m.min_gb);
                    let gb = (gb * 2.0).round() / 2.0;
                    self.perf_save(u5::performance::set_memory(
                        &id,
                        u5::performance::gb_to_mb(gb),
                    ));
                }
            }
            ("perf-use", FieldEv::Press) => {
                if let Some(rec) = self
                    .page
                    .as_ref()
                    .and_then(|p| p.perf.as_ref())
                    .and_then(|v| v["recommended_mb"].as_i64())
                {
                    self.perf_save(u5::performance::set_memory(&id, rec));
                }
            }
            ("perf-preset", FieldEv::Choose(i)) => {
                if let Some(v) = self.page.as_ref().and_then(|p| p.perf.clone()) {
                    let pr = u5::performance::presets(&v);
                    if let Some(o) = pr.options.get(i as usize) {
                        self.perf_save(u5::performance::apply_jvm_preset(&id, &o.id));
                    }
                }
            }
            ("fast", FieldEv::Press) => self.fast_dialog(),
            ("loader", FieldEv::Press) => self.pick_loader_dialog(),
            ("delete", FieldEv::Press) => {
                let name = self.page.as_ref().map(|p| p.name()).unwrap_or_default();
                self.delete_instance_flow(&id, &name);
            }
            _ => {}
        }
    }

    fn fast_dialog(&mut self) {
        let Some(p) = &self.page else { return };
        let (id, mc) = (
            p.id.clone(),
            p.instance["mc_version"].as_str().unwrap_or("").to_string(),
        );
        let tx = u5::fastmods::texts();
        let picked = std::rc::Rc::new(std::cell::RefCell::new((
            std::collections::BTreeSet::<String>::new(),
            Value::Null,
        )));
        let (pa, pf) = (picked.clone(), picked.clone());
        let idc = id.clone();
        self.open_dialog(
            &tx.title,
            "modal",
            &u5::fastmods::intro(&mc),
            vec![],
            vec![
                act("cancel", "", &tx.cancel, true, false),
                act("go", "primary", &tx.go, false, false),
            ],
            move |c, b| {
                if b != "go" {
                    c.dialog_close();
                    return;
                }
                let call = u5::fastmods::install(&idc, &pa.borrow().0);
                c.dialog_status(None, "");
                c.run(call, |c, r| match r {
                    Ok(task) => {
                        let tid = task["id"].as_str().unwrap_or("").to_string();
                        let t2 = tid.clone();
                        c.wait(&tid, move |c, w| {
                            let msg = c
                                .core
                                .store
                                .get()
                                .tasks
                                .get(&t2)
                                .and_then(|t| t["message"].as_str())
                                .unwrap_or("")
                                .to_string();
                            if w.state == "error" {
                                c.toast_error(&u5::fastmods::failed_toast(
                                    w.error.as_deref().unwrap_or(""),
                                ));
                            } else if w.state == "done" {
                                c.toast_ok(&u5::fastmods::added_toast(&msg));
                            }
                            c.dialog_close();
                            c.reload_loader(&c.page_id());
                        });
                    }
                    Err(e) => c.toast_error(&e.message),
                });
            },
            Some(Box::new(move |c, key, ev| {
                if let FieldEv::Toggle(on) = ev {
                    let mut s = pf.borrow_mut();
                    if on {
                        s.0.insert(key.to_string());
                    } else {
                        s.0.remove(key);
                    }
                }
                let s = pf.borrow();
                let mut fields = vec![];
                for m in s.1["mods"].as_array().into_iter().flatten() {
                    let mid = m["id"].as_str().unwrap_or("");
                    let mut sw = field(
                        "switch",
                        mid,
                        m["title"].as_str().or(m["name"].as_str()).unwrap_or(mid),
                    );
                    sw.on = s.0.contains(mid);
                    sw.enabled = m["available"] != false && m["installed"] != true;
                    fields.push(sw);
                }
                let can = u5::fastmods::can_install(&s.0);
                drop(s);
                c.dialog_fields(fields);
                c.dialog_buttons(vec![
                    act("cancel", "", &t("common.cancel"), true, false),
                    act(
                        "go",
                        "primary",
                        &t("instance_fastmods.add_to_this_instance"),
                        can,
                        false,
                    ),
                ]);
            })),
        );
        let pf = picked.clone();
        let id2 = id.clone();
        self.run(u5::fastmods::catalog(&mc, &id2), move |c, r| match r {
            Ok(v) => {
                let mut fields = vec![];
                for m in v["mods"].as_array().into_iter().flatten() {
                    let mid = m["id"].as_str().unwrap_or("");
                    let mut sw = field(
                        "switch",
                        mid,
                        m["title"].as_str().or(m["name"].as_str()).unwrap_or(mid),
                    );
                    sw.enabled = m["available"] != false && m["installed"] != true;
                    fields.push(sw);
                }
                if !u5::fastmods::usable(&v) {
                    let t2 = u5::fastmods::texts();
                    let mut b = field("banner", "", &t2.nothing_title);
                    b.hint = ss("info");
                    b.text = ss(&t2.nothing_body);
                    fields.push(b);
                }
                pf.borrow_mut().1 = v;
                c.dialog_fields(fields);
            }
            Err(e) => c.dialog_status(None, &e.message),
        });
    }

    // ================================================================ Appearance

    fn bind_look(&mut self, preset_id: &str) {
        let mut ui = self.ui_config();
        let id = self.page_id();
        let mut layers = crate::presets::Layers::default();
        crate::presets::bind_preset(&mut ui, &id, preset_id, &mut layers);
        self.commit_ui(json!({ "instance_presets": ui["instance_presets"].clone() }));
        self.render_instance();
    }

    pub fn render_appearance(&mut self) {
        let Some(w) = self.ui() else { return };
        let Some(p) = self.page.as_ref() else { return };
        let ui = self.ui_config();
        let look = u5::appearance::Look {
            ui: &ui,
            instance: &p.id,
        };
        let on = look.on();
        let tx = u5::appearance::texts(on);
        let mut f = vec![field("head", "", &tx.title)];
        let mut sw = field("switch", "look-on", &tx.custom_look);
        sw.hint = ss(&tx.custom_look_hint);
        sw.on = on;
        f.push(sw);
        if let (true, Some(own)) = (on, look.own()) {
            let v = crate::presets::preset_values(&own);
            let mut mode = field("choice", "mode", &t("appearance.mode"));
            mode.options = model(
                crate::presets::BASES
                    .iter()
                    .map(|b| {
                        ss(&if b.1.contains('.') {
                            t(b.1)
                        } else {
                            b.1.to_string()
                        })
                    })
                    .collect(),
            );
            mode.current = crate::presets::BASES
                .iter()
                .position(|b| Some(b.0) == v["theme"].as_str())
                .unwrap_or(0) as i32;
            f.push(mode);
            let mut acc = field("swatches", "accent", &t("settings_theme.accent_color"));
            acc.options = model(crate::presets::ACCENTS.iter().map(|a| ss(a)).collect());
            acc.current = crate::presets::ACCENTS
                .iter()
                .position(|a| Some(*a) == v["accent"].as_str())
                .map_or(-1, |i| i as i32);
            f.push(acc);
            let mut r = field("switch", "rounded", &tx.rounded);
            r.hint = ss(&tx.rounded_hint);
            r.on = v["radius"].as_i64().unwrap_or(12) > 0;
            f.push(r);
            let mut font = field("select", "font", &tx.font);
            font.hint = ss(&tx.font_hint);
            font.options = model(crate::presets::FONTS.iter().map(|x| ss(x)).collect());
            font.current = crate::presets::FONTS
                .iter()
                .position(|x| Some(*x) == v["font"].as_str())
                .unwrap_or(0) as i32;
            f.push(font);
            let sc = v["ui_scale"].as_f64().unwrap_or(100.0);
            let mut s = field("slider", "scale", &tx.scale);
            s.value = ((sc - u5::appearance::SCALE_MIN)
                / (u5::appearance::SCALE_MAX - u5::appearance::SCALE_MIN))
                as f32;
            s.text = ss(&format!("{sc}%"));
            f.push(s);
            let mut bg = field("head", "", &tx.wallpaper);
            bg.hint = ss(&tx.wallpaper_hint);
            f.push(bg);
            f.push(field("note", "", &tx.wallpaper_hint));
            if v["bg_image"].as_str().is_some_and(|s| !s.is_empty()) {
                f.push(field("button", "bg-clear", &tx.use_main));
            }
            let mut path = field("text", "bg-path", &t("settings_background.choose_image"));
            path.placeholder = ss(&t("settings_background.png_jpeg_webp_or_gif_up"));
            f.push(path);
        } else if !on {
            let (opts, bound) = settings::preset_options(&ui, &p.id);
            let mut x = field("select", "preset", &t("appearance.instance_preset"));
            x.hint = ss(&t("appearance.instance_preset_hint"));
            x.current = opts.iter().position(|o| o.0 == bound).unwrap_or(0) as i32;
            x.options = model(opts.iter().map(|o| ss(&o.1)).collect());
            f.push(x);
        }
        f.push(field("head", "", &tx.share));
        f.push(field(
            "note",
            "",
            &if look.own().is_some() {
                tx.share_hint.clone()
            } else {
                tx.import_hint.clone()
            },
        ));
        if look.own().is_some() {
            let mut b = field("button", "look-export", &tx.export);
            b.icon = ss("download");
            f.push(b);
        }
        let mut imp = field("text", "look-import", &t("instance_appearance.import"));
        imp.placeholder = ss(&t("instance_appearance.import_hint"));
        f.push(imp);
        if !p.appearance_error.is_empty() {
            let mut b = field("banner", "", &p.appearance_error);
            b.hint = ss("danger");
            f.push(b);
        }
        let mut g = groups(f, true);
        if crate::skin::prism_on() {
            prism_titles(&mut g);
        }
        w.global::<IData>().set_appearance_groups(model(g));
    }

    fn appearance_event(&mut self, key: &str, ev: FieldEv) {
        let ui = self.ui_config();
        let (id, name) = self
            .page
            .as_ref()
            .map(|p| (p.id.clone(), p.name()))
            .unwrap_or_default();
        let set = |c: &mut Ctl, patch: serde_json::Map<String, Value>| {
            match u5::appearance::set(&ui, &id, &patch) {
                Ok(list) => {
                    if let Some(p) = c.page.as_mut() {
                        p.appearance_error.clear();
                    }
                    c.commit_ui(json!({ "presets": list }));
                }
                Err(m) => {
                    if let Some(p) = c.page.as_mut() {
                        p.appearance_error = m;
                    }
                }
            }
            c.render_instance();
        };
        match (key, ev) {
            ("look-on", FieldEv::Toggle(true)) => match u5::appearance::enable(&ui, &id, &name) {
                Ok(list) => {
                    let mut ui2 = ui.clone();
                    let mut layers = crate::presets::Layers::default();
                    crate::presets::bind_preset(
                        &mut ui2,
                        &id,
                        &u5::appearance::own_id(&id),
                        &mut layers,
                    );
                    self.commit_ui(json!({ "presets": list, "instance_presets": ui2["instance_presets"].clone() }));
                    self.render_instance();
                }
                Err(m) => self.toast_error(&m),
            },
            ("look-on", FieldEv::Toggle(false)) => {
                let list = u5::appearance::disable(&ui, &id);
                let mut ui2 = ui.clone();
                let mut layers = crate::presets::Layers::default();
                crate::presets::bind_preset(&mut ui2, &id, "", &mut layers);
                self.commit_ui(
                    json!({ "presets": list, "instance_presets": ui2["instance_presets"].clone() }),
                );
                self.render_instance();
            }
            ("mode", FieldEv::Choose(i)) => {
                if let Some(b) = crate::presets::BASES.get(i as usize) {
                    set(self, u5::appearance::mode_patch(b.0));
                }
            }
            ("accent", FieldEv::Choose(i)) => {
                if let Some(a) = crate::presets::ACCENTS.get(i as usize) {
                    set(
                        self,
                        json!({"accent": a})
                            .as_object()
                            .cloned()
                            .unwrap_or_default(),
                    );
                }
            }
            ("rounded", FieldEv::Toggle(on)) => set(self, u5::appearance::rounded_patch(on)),
            ("font", FieldEv::Choose(i)) => {
                if let Some(f) = crate::presets::FONTS.get(i as usize) {
                    set(
                        self,
                        json!({"font": f}).as_object().cloned().unwrap_or_default(),
                    );
                }
            }
            ("scale", FieldEv::Slide(x)) => {
                let v = u5::appearance::SCALE_MIN
                    + x * (u5::appearance::SCALE_MAX - u5::appearance::SCALE_MIN);
                let v = (v / u5::appearance::SCALE_STEP).round() * u5::appearance::SCALE_STEP;
                set(
                    self,
                    json!({"ui_scale": v})
                        .as_object()
                        .cloned()
                        .unwrap_or_default(),
                );
            }
            ("preset", FieldEv::Choose(i)) => {
                let (opts, _) = settings::preset_options(&ui, &id);
                let pid = opts
                    .get(i as usize)
                    .map_or("", |o| o.0.as_str())
                    .to_string();
                self.bind_look(&pid);
            }
            ("look-export", FieldEv::Press) => {
                let rid = u5::appearance::own_id(&id);
                self.run_global(u5::appearance::export_preset(&rid), |c, r| match r {
                    Ok(v) => c.toast_ok(&u5::appearance::exported_toast(
                        v["name"].as_str().unwrap_or(""),
                    )),
                    Err(e) => c.toast_error(&e.message),
                });
            }
            ("bg-path", FieldEv::Commit(path)) if !path.trim().is_empty() => {
                let rid = u5::appearance::own_id(&id);
                std::thread::spawn(move || {
                    use base64::Engine;
                    let bytes = u5::appearance::read_look_file(&path, true);
                    let _ = slint::invoke_from_event_loop(move || {
                        super::with_ctl(|c| match bytes {
                            Err(e) => c.toast_error(&e),
                            Ok(bytes) => {
                                let b64 = base64::engine::general_purpose::STANDARD.encode(bytes);
                                c.run_global(
                                    u5::appearance::set_look_background(&rid, &b64),
                                    |c, r| match r {
                                        Ok(cfg) => {
                                            c.core.adopt_config(cfg);
                                            c.render_instance();
                                        }
                                        Err(e) => c.toast_error(&e.message),
                                    },
                                );
                            }
                        });
                    });
                });
            }
            ("look-import", FieldEv::Commit(path)) if !path.trim().is_empty() => {
                let before: Vec<String> = ui["presets"]
                    .as_array()
                    .map(|a| {
                        a.iter()
                            .filter_map(|p| p["id"].as_str().map(String::from))
                            .collect()
                    })
                    .unwrap_or_default();
                std::thread::spawn(move || {
                    let bytes = u5::appearance::read_look_file(&path, false);
                    let _ = slint::invoke_from_event_loop(move || {
                        super::with_ctl(|c| match bytes {
                            Err(e) => c.toast_error(&e),
                            Ok(bytes) => {
                                let text = String::from_utf8_lossy(&bytes).into_owned();
                                let file = std::path::Path::new(path.trim())
                                    .file_name()
                                    .map_or(String::new(), |n| n.to_string_lossy().into_owned());
                                c.run_global(
                                    u5::appearance::import_preset(&text),
                                    move |c, r| match r {
                                        Ok(cfg) => {
                                            let added = u5::appearance::imported_id(&before, &cfg);
                                            c.core.adopt_config(cfg);
                                            if let Some(pid) = added {
                                                c.bind_look(&pid);
                                            }
                                            c.toast_ok(&u5::appearance::imported_toast(&file));
                                            c.render_instance();
                                        }
                                        Err(e) => c.toast_error(&e.message),
                                    },
                                );
                            }
                        });
                    });
                });
            }
            ("bg-clear", FieldEv::Press) => {
                let rid = u5::appearance::own_id(&id);
                self.run_global(
                    u5::appearance::clear_look_background(&rid),
                    |c, r| match r {
                        Ok(cfg) => {
                            c.core.adopt_config(cfg);
                            c.render_instance();
                        }
                        Err(e) => c.toast_error(&e.message),
                    },
                );
            }
            _ => {}
        }
    }

    // ================================================================ event routing for the tabs

    pub fn on_tab_field(&mut self, scope: &str, key: &str, ev: FieldEv) {
        match scope {
            "settings" => self.setting_event(key, ev),
            "appearance" => self.appearance_event(key, ev),
            "aside" => self.aside_event(key, ev),
            "addons" if matches!(ev, FieldEv::Press) => {
                self.crit_addons_tab(key.parse().unwrap_or(0))
            }
            _ => {}
        }
    }

    fn aside_event(&mut self, key: &str, ev: FieldEv) {
        if !matches!(ev, FieldEv::Press) {
            return;
        }
        let id = self.page_id();
        match key {
            "loader" => self.pick_loader_dialog(),
            "packs" => self.navigate(&u5::content::packs_hash(&id)),
            "modpack-check" => self.check_modpack(false),
            "modpack-browse" => self.navigate(modpack::browse_hash()),
            "modpack-update" => {
                let Some(latest) = self
                    .page
                    .as_ref()
                    .and_then(|p| p.modpack_update.as_ref())
                    .map(|u| u["latest"].clone())
                else {
                    return;
                };
                let name = self
                    .page
                    .as_ref()
                    .and_then(|p| p.modpack.as_ref())
                    .and_then(|m| m["name"].as_str())
                    .unwrap_or("")
                    .to_string();
                self.toast_info(&modpack::updating_toast(&name));
                let (vid, idc) = (latest["id"].as_str().unwrap_or("").to_string(), id.clone());
                self.run(modpack::update_modpack(&id, &vid), move |c, r| match r {
                    Ok(task) => {
                        let tid = task["id"].as_str().unwrap_or("").to_string();
                        c.wait(&tid, move |c, w| {
                            if w.state == "error" {
                                c.toast_error(&w.error.unwrap_or_else(modpack::failed_toast));
                            }
                            if w.state == "done" {
                                if let Some(p) = c.page.as_mut() {
                                    p.modpack_update = None;
                                }
                                c.toast_ok(&modpack::done_toast(&name, &latest));
                                let _ = &idc;
                            }
                            c.load_modpack();
                            c.load_mods();
                        });
                    }
                    Err(e) => c.toast_error(&e.message),
                });
            }
            "export" => self.export_dialog(),
            _ => {}
        }
    }

    pub(crate) fn export_dialog(&mut self) {
        let Some(p) = &self.page else { return };
        let (id, name) = (p.id.clone(), p.name());
        let tx = u5::export::texts(&name);
        let st = std::rc::Rc::new(std::cell::RefCell::new((
            u5::export::Options::new(&name),
            None::<Value>,
            u5::export::Token::new(),
        )));
        let (sa, sf) = (st.clone(), st.clone());
        let idc = id.clone();
        self.open_dialog(
            &tx.title,
            "wide",
            "",
            vec![],
            vec![
                act("cancel", "", &tx.cancel, true, false),
                act("go", "primary", &tx.export, false, false),
            ],
            move |c, b| {
                if b != "go" {
                    c.dialog_close();
                    return;
                }
                let call = u5::export::export_modpack(&idc, &sa.borrow().0);
                c.run(call, |c, r| match r {
                    Ok(task) => {
                        c.dialog_close();
                        c.toast_info(&u5::export::started_toast());
                        let tid = task["id"].as_str().unwrap_or("").to_string();
                        c.wait(&tid, |c, w| {
                            if w.state == "done" {
                                let (m, l) = u5::export::done_toast();
                                c.toast(
                                    "success",
                                    &m,
                                    Some((
                                        l,
                                        Box::new(|c: &mut Ctl| c.fire(u5::export::open_exports())),
                                    )),
                                );
                            } else if w.state == "error" {
                                c.toast_error(&w.error.unwrap_or_else(u5::export::failed_toast));
                            }
                        });
                    }
                    Err(e) => c.toast_error(&e.message),
                });
            },
            Some(Box::new(move |c, key, ev| {
                {
                    let mut s = sf.borrow_mut();
                    match (key, ev) {
                        ("format", FieldEv::Choose(i)) => {
                            s.0.format = if i == 1 {
                                "curseforge".into()
                            } else {
                                "mrpack".into()
                            }
                        }
                        ("name", FieldEv::Edit(v)) => s.0.name = v,
                        ("version", FieldEv::Edit(v)) => s.0.version = v,
                        ("configs", FieldEv::Toggle(on)) => s.0.include_configs = on,
                        ("other", FieldEv::Toggle(on)) => s.0.include_other = on,
                        _ => {}
                    }
                    s.0.clamp();
                    s.1 = None;
                }
                c.export_refresh(&sf);
            })),
        );
        self.export_refresh(&sa_clone(&st));
        let _ = id;
    }

    fn export_refresh(
        &mut self,
        st: &std::rc::Rc<
            std::cell::RefCell<(u5::export::Options, Option<Value>, u5::export::Token)>,
        >,
    ) {
        let (call, token) = {
            let mut s = st.borrow_mut();
            let id = self.page.as_ref().map(|p| p.id.clone()).unwrap_or_default();
            (u5::export::preview_modpack_export(&id, &s.0), s.2.bump())
        };
        self.export_draw(st, None);
        let st2 = st.clone();
        self.run(call, move |c, r| {
            if !st2.borrow().2.is_current(token) {
                return;
            }
            match r {
                Ok(p) => {
                    st2.borrow_mut().1 = Some(p);
                    c.export_draw(&st2, None);
                }
                Err(e) => c.export_draw(&st2, Some(e.message)),
            }
        });
    }

    fn export_draw(
        &mut self,
        st: &std::rc::Rc<
            std::cell::RefCell<(u5::export::Options, Option<Value>, u5::export::Token)>,
        >,
        err: Option<String>,
    ) {
        let name = self.page.as_ref().map(|p| p.name()).unwrap_or_default();
        let tx = u5::export::texts(&name);
        let s = st.borrow();
        let o = &s.0;
        let mut fmt = field("choice", "format", &tx.format);
        fmt.options = model(u5::export::formats().iter().map(|f| ss(&f.1)).collect());
        fmt.current = i32::from(o.format == "curseforge");
        let mut n = field("text", "name", &tx.name);
        n.text = ss(&o.name);
        let mut v = field("text", "version", &tx.version);
        v.text = ss(&o.version);
        let mut c1 = field("switch", "configs", &tx.configs);
        c1.on = o.include_configs;
        let mut c2 = field("switch", "other", &tx.other);
        c2.on = o.include_other;
        let mut fields = vec![fmt, n, v, c1, c2];
        let mut ready = false;
        if let Some(m) = err {
            let mut b = field("banner", "", &m);
            b.hint = ss("danger");
            fields.push(b);
        } else if let Some(p) = &s.1 {
            let pv = u5::export::preview(p, o);
            fields.push(field("note", "", &pv.summary));
            if let Some(d) = &pv.disabled {
                fields.push(field("note", "", d));
            }
            if let Some(lo) = &pv.left_out {
                let mut b = field("banner", "", &lo.title);
                b.hint = ss("warning");
                b.text = ss(&lo.body);
                fields.push(b);
                for (t1, r) in &lo.items {
                    fields.push(field("note", "", &format!("{t1} · {r}")));
                }
                if let Some(m) = &lo.more {
                    fields.push(field("note", "", m));
                }
            }
            if let Some(w) = &pv.bundle_warning {
                let mut b = field("banner", "", w);
                b.hint = ss("warning");
                fields.push(b);
            }
            fields.push(field("note", "", &pv.file_note));
            ready = o.exportable();
        }
        drop(s);
        self.dialog_fields(fields);
        self.dialog_buttons(vec![
            act("cancel", "", &tx.cancel, true, false),
            act("go", "primary", &tx.export, ready, false),
        ]);
    }

    pub fn on_tab_act(&mut self, scope: &str, key: &str, action: &str) {
        if scope == "datapacks" {
            return self.datapacks_act(key, action);
        }
        if scope == "mods" && self.crit_packs() {
            return self.crit_pack_act(key, action);
        }
        if scope == "mods" && self.crit_hz() {
            return self.crit_hz_act(key, action);
        }
        let id = self.page_id();
        match scope {
            "mods" => match action {
                "update-all" => self.mod_update(vec![], None),
                "check" => self.check_updates(false),
                "add" => self.navigate(&format!(
                    "#/discover?instance={}",
                    crate::router::percent_encode(&id)
                )),
                "undo" => {
                    if let Some((cid, _)) =
                        self.page.as_ref().and_then(|p| mods::undo_offer(&p.mods))
                    {
                        self.mods_act(mods::undo_mod_change(&id, &cid), |c, _| {
                            if let Some(p) = c.page.as_mut() {
                                p.mods.reset_updates();
                            }
                            c.toast_info(&mods::undone_toast());
                        });
                    }
                }
                a => self.mod_action(key, a),
            },
            "versions" => self.versions_act(key, action),
            "worlds" => self.world_pick(key, action),
            "worlds-head" => match action {
                "backup-instance" => self.world_run(
                    worlds::backup_instance(&id),
                    worlds::instance_backed_up_toast(),
                ),
                "folder" => self.fire(worlds::open_backups_folder(&id)),
                _ => {}
            },
            "worlds-bar" => {
                let picked: Vec<String> = self
                    .page
                    .as_ref()
                    .map(|p| p.worlds.selected.iter().cloned().collect())
                    .unwrap_or_default();
                match action {
                    "clear" => {
                        if let Some(p) = self.page.as_mut() {
                            p.worlds.selected.clear();
                        }
                        self.render_instance();
                    }
                    "trash" => self.trash_worlds(picked),
                    _ => self.toast_info(&t("worlds_move.copy_to")),
                }
            }
            "backups" => {
                let Some(b) = self
                    .page
                    .as_ref()
                    .and_then(|p| p.worlds.backups.iter().find(|b| b["id"] == key).cloned())
                else {
                    return;
                };
                if action == "restore" {
                    let call = backups::restore_backup(&id, key);
                    self.run(call, |c, r| match r {
                        Ok(res) => {
                            let tid = res["task"]["id"]
                                .as_str()
                                .or(res["id"].as_str())
                                .unwrap_or("")
                                .to_string();
                            let r2 = backups::restored(&res);
                            c.wait(&tid, move |c, w| {
                                if w.state == "done" {
                                    match r2.open.clone() {
                                        Some(h) => c.toast(
                                            "success",
                                            &r2.message,
                                            Some((
                                                t("common.open"),
                                                Box::new(move |c: &mut Ctl| c.navigate(&h)),
                                            )),
                                        ),
                                        None => c.toast_ok(&r2.message),
                                    }
                                } else if w.state == "error" {
                                    c.toast_error(&w.error.unwrap_or_default());
                                }
                                c.load_backups();
                                c.load_worlds_only();
                            });
                        }
                        Err(e) => c.toast_error(&e.message),
                    });
                } else {
                    let (title, body, ok) =
                        backups::delete_dialog(&b, super::now_s() as i64, super::offset());
                    let (idc, bid) = (id, key.to_string());
                    self.confirm(&title, &body, &ok, true, move |c| {
                        c.run(backups::delete_backup(&idc, &bid), |c, r| match r {
                            Ok(_) => c.load_backups(),
                            Err(e) => c.toast_error(&e.message),
                        });
                    });
                }
            }
            "servers-head" => match action {
                "check-all" => self.ping(None),
                _ => self.server_dialog(None),
            },
            "servers" => {
                let idx: i64 = key.parse().unwrap_or(0);
                let Some(sv) = self
                    .page
                    .as_ref()
                    .and_then(|p| p.servers.as_ref())
                    .and_then(|l| l.iter().find(|s| s["index"] == idx).cloned())
                else {
                    return;
                };
                match action {
                    "check" => self.ping(Some(vec![idx])),
                    "edit" => self.server_dialog(Some(sv)),
                    _ => {
                        let (title, body, ok) = servers::remove_dialog(&sv);
                        let idc = id;
                        self.confirm(&title, &body, &ok, true, move |c| {
                            c.run(servers::remove_server(&idc, idx), |c, r| match r {
                                Ok(rows) => {
                                    if let Some(p) = c.page.as_mut() {
                                        p.servers =
                                            Some(rows.as_array().cloned().unwrap_or_default());
                                        p.server_results.clear();
                                    }
                                    c.render_instance();
                                }
                                Err(e) => c.toast_error(&e.message),
                            });
                        });
                    }
                }
            }
            "shots" => match action {
                "folder" => self.fire(screenshots::open_screenshots_folder(&id)),
                "open" => self.open_viewer(key),
                _ => {}
            },
            "shots-bar" => {
                let picked: Vec<String> = self
                    .page
                    .as_ref()
                    .map(|p| p.shots.picked.iter().cloned().collect())
                    .unwrap_or_default();
                match action {
                    "export" => {
                        self.run_global(screenshots::export_screenshots(&id, &picked), |c, r| {
                            match r {
                                Ok(n) => {
                                    if n.as_i64().unwrap_or(0) > 0 {
                                        c.toast_ok(&screenshots::exported_toast(
                                            n.as_i64().unwrap_or(0),
                                        ));
                                    }
                                }
                                Err(e) => c.toast_error(&e.message),
                            }
                        })
                    }
                    "delete" => self.shots_delete(picked),
                    _ => {
                        if let Some(p) = self.page.as_mut() {
                            p.shots.picked.clear();
                        }
                        self.render_instance();
                    }
                }
            }
            "console" => match action {
                "find-next" => self.console_find(1),
                "clear" => {
                    let lines = self.feed.lines(&id).to_vec();
                    if let Some(p) = self.page.as_mut() {
                        p.console.clear(&lines);
                    }
                    self.render_instance();
                }
                "export" => self.run_global(console::export_console(&id), |c, r| match r {
                    Ok(path) => c.toast_ok(&console::saved_toast(path.as_str().unwrap_or(""))),
                    Err(e) => c.toast_error(&e.message),
                }),
                "safe-mode" => {
                    let (name, horizon) = self
                        .page
                        .as_ref()
                        .map(|p| (p.name(), p.horizon))
                        .unwrap_or_default();
                    self.safe_mode_dialog(&id, &name, horizon);
                }
                _ => {}
            },
            "health-head" | "findings" | "repair" => {
                let (sc, a) = if scope == "repair" {
                    ("repair", key)
                } else {
                    (scope, action)
                };
                let _ = a;
                self.health_act(sc, key, action);
            }
            _ => {}
        }
    }

    pub fn on_tab_toggled(&mut self, scope: &str, key: &str, on: bool) {
        let id = self.page_id();
        match scope {
            "mods" => self.mods_act(mods::set_mod_enabled(&id, key, on), |_, _| {}),
            "worlds.pick" => {
                if let Some(p) = self.page.as_mut() {
                    p.worlds.toggle(key, on);
                }
                self.render_instance();
            }
            "shots" => {
                if let Some(p) = self.page.as_mut() {
                    p.shots.pick(key, on);
                }
                self.render_instance();
            }
            "console" => {
                if let Some(p) = self.page.as_mut() {
                    p.console.follow = on;
                }
                self.render_instance();
            }
            _ => {}
        }
    }

    pub fn on_tab_chip(&mut self, scope: &str, id: &str) {
        if scope == "mods" {
            if let Some(p) = self.page.as_mut() {
                p.mods.show = Some(mods::Show::from_id(id));
                p.mods_scroll = 0.0;
            }
            self.render_instance();
        }
    }

    pub fn on_tab_choose(&mut self, scope: &str, i: i32) {
        let Some(p) = self.page.as_mut() else { return };
        match scope {
            "shots-range" => {
                p.shots.range = screenshots::RANGES
                    .get(i as usize)
                    .map_or("all", |r| r.0)
                    .into()
            }
            "shots-sort" => {
                p.shots.sort = screenshots::SORTS
                    .get(i as usize)
                    .copied()
                    .unwrap_or("newest")
                    .into()
            }
            "console-level" => p.console.min_rank = (i + 1).clamp(1, 3) as u8,
            _ => {}
        }
        self.render_instance();
    }

    pub fn on_tab_text(&mut self, scope: &str, v: &str) {
        // Prism's console search is a find box that steps through hits instead of filtering (logpage.js)
        let prism_find = self
            .ui()
            .is_some_and(|w| w.global::<crate::shell::ui::Skin>().get_prism());
        let Some(p) = self.page.as_mut() else { return };
        match scope {
            "mods" => p.mods.filter = v.into(),
            "shots" => p.shots.query = v.into(),
            "console" if prism_find => {
                p.console.find = v.trim().to_lowercase();
                p.console.hit = None;
            }
            "console" => p.console.set_search(v),
            _ => return,
        }
        let ms = match scope {
            "mods" => mods::SEARCH_MS,
            "shots" => screenshots::SEARCH_MS,
            _ => console::SEARCH_MS,
        };
        let weak = self.win.clone();
        self.search_timer.start(
            slint::TimerMode::SingleShot,
            std::time::Duration::from_millis(ms),
            move || {
                if weak.upgrade().is_some() {
                    super::with_ctl(|c| c.render_instance());
                }
            },
        );
    }

    fn crit_hz(&self) -> bool {
        self.page.as_ref().is_some_and(|p| {
            p.horizon
                && p.prism.addons_tab == 0
                && (crate::layout_crit::on() || crate::skin::leather_on())
                && crate::layout_leather::addons_view("instance")
        })
    }

    fn crit_load_horizon(&mut self) {
        let id = self.page_id();
        self.run(
            crate::u5::call("horizon_native_view", vec![json!(id)]),
            |c, r| {
                match r {
                    Ok(v) => {
                        if let Some(p) = c.page.as_mut() {
                            p.prism.hz = Some(v);
                        }
                    }
                    Err(e) => c.toast_error(&e.message),
                }
                c.render_mods();
            },
        );
    }

    fn crit_hz_act(&mut self, key: &str, action: &str) {
        let id = self.page_id();
        let on = self
            .page
            .as_ref()
            .and_then(|p| p.prism.hz.as_ref())
            .and_then(|v| v["mods"].as_array())
            .and_then(|a| a.iter().find(|m| m["file"] == key))
            .is_some_and(|m| m["enabled"] == true);
        let call = match action {
            "toggle" => crate::u5::call(
                "horizon_native_toggle",
                vec![json!(id), json!(key), json!(!on)],
            ),
            "remove" => crate::u5::call("horizon_native_remove", vec![json!(id), json!(key)]),
            "reveal" => crate::u5::call("horizon_reveal_mod", vec![json!(id), json!(key)]),
            // the dialog's Add mods: Discover for this instance; the second button: the Horizon mods page (Add file, Add folder)
            "add" => {
                return self.navigate(&format!(
                    "#/discover?instance={}",
                    crate::router::percent_encode(&id)
                ))
            }
            "hz-files" => {
                return self.navigate(&format!(
                    "#/horizon?instance={}",
                    crate::router::percent_encode(&id)
                ))
            }
            _ => return,
        };
        self.run(call, |c, r| {
            if let Err(e) = r {
                c.toast_error(&e.message);
            }
            c.crit_load_horizon();
        });
    }

    /// The Mods tab of a Horizon instance in the View addons dialog: one row per mod from `horizon_native_view`.
    fn render_crit_horizon(&mut self, running: bool) {
        let Some(w) = self.ui() else { return };
        let Some(p) = self.page.as_mut() else { return };
        let d = w.global::<IData>();
        let all: Vec<Value> = p
            .prism
            .hz
            .as_ref()
            .and_then(|v| v["mods"].as_array())
            .cloned()
            .unwrap_or_default();
        let q = p.mods.filter.trim().to_lowercase();
        let list: Vec<&Value> = all
            .iter()
            .filter(|m| {
                q.is_empty()
                    || format!(
                        "{} {}",
                        m["name"].as_str().unwrap_or(""),
                        m["file"].as_str().unwrap_or("")
                    )
                    .to_lowercase()
                    .contains(&q)
            })
            .collect();
        w.global::<crate::shell::ui::LeatherData>()
            .set_addons_tab(0);
        w.global::<crate::shell::ui::LeatherData>()
            .set_addons_counts(model(vec![ss(&all.len().to_string())]));
        d.set_mods_title(ss(&t("common.mods")));
        d.set_mods_sub(ss(&crate::i18n::t_count(
            "common.mods",
            list.len() as i64,
            &[],
        )));
        d.set_mods_empty_title(ss(&t("horizon_native.empty_title")));
        d.set_mods_empty_body(ss(&t("horizon_native.empty_body")));
        d.set_mods_banner(ss(""));
        d.set_mods_update_all(ss(""));
        d.set_mods_check(ss(""));
        d.set_mods_add(ss(&t("instance_mods.add_mods")));
        d.set_mods_add_more(ss(&t("horizon_native.add_file")));
        d.set_mod_chips(put(d.get_mod_chips(), vec![]));
        d.set_mods_filter_visible(true);
        let h = mods::ROW_PX;
        let top = p.mods_scroll - 600.0;
        let bottom = p.mods_scroll + p.mods_view + 600.0;
        let first = ((top / h).floor().max(0.0) as usize).min(list.len());
        let last = ((bottom / h).ceil().max(0.0) as usize).min(list.len());
        let mut out = vec![];
        for (i, m) in list.iter().enumerate().take(last).skip(first) {
            let spec = crate::pages::hz::mods::row(m);
            let mut ir = row();
            ir.key = ss(m["file"].as_str().unwrap_or(""));
            ir.title = ss(m["name"].as_str().unwrap_or(""));
            ir.extra = ss(m["version"].as_str().unwrap_or(""));
            ir.sub = ss(&spec.sub);
            ir.icon = ss(if spec.glyph.is_empty() {
                "puzzle"
            } else {
                &spec.glyph
            });
            if spec.glyph.is_empty() {
                ir.letter = ss(&spec.letter);
                ir.tint = crate::u6view::tile_tint(&spec.title);
            }
            ir.toggle = -1;
            ir.y = i as f32 * h;
            ir.h = h;
            ir.badges = model(spec.badges.iter().map(|(k, x)| badge(k, x)).collect());
            let mut acts = vec![];
            if m["toggle"] == true {
                let on = m["enabled"] == true;
                acts.push(act(
                    "toggle",
                    if on { "eye" } else { "eye-off" },
                    &t(if on {
                        "packs.turn_off"
                    } else {
                        "packs.turn_on"
                    }),
                    !running,
                    false,
                ));
            }
            acts.push(act("reveal", "folder", "", true, false));
            acts.push(act(
                "remove",
                "trash-2",
                &t("common.remove"),
                !running,
                false,
            ));
            ir.acts = model(acts);
            out.push(ir);
        }
        d.set_mod_rows(mod_rows(d.get_mod_rows(), out));
        d.set_mod_total(list.len() as f32 * h);
    }

    fn crit_packs(&self) -> bool {
        self.page.as_ref().is_some_and(|p| p.prism.addons_tab > 0)
    }

    fn crit_kind(&self) -> PackKind {
        if self.page.as_ref().is_some_and(|p| p.prism.addons_tab == 2) {
            PackKind::Shader
        } else {
            PackKind::Resource
        }
    }

    /// Crit's View addons: the same dialog for Mods, Resource packs and Shaders (the tab bar of the dialog).
    pub(super) fn crit_addons_tab(&mut self, n: u8) {
        let Some(p) = self.page.as_mut() else { return };
        p.prism.addons_tab = n.min(2);
        p.mods_scroll = 0.0;
        if n == 0 {
            return self.render_mods();
        }
        self.crit_load_packs();
    }

    fn crit_load_packs(&mut self) {
        let id = self.page_id();
        let k = self.crit_kind();
        if let Some(p) = self.page.as_mut() {
            p.prism.busy = true;
        }
        self.run(k.list(&id), |c, r| {
            match r {
                Ok(v) => {
                    if let Some(p) = c.page.as_mut() {
                        p.prism.view = Some(v);
                    }
                }
                Err(e) => c.toast_error(&e.message),
            }
            if let Some(p) = c.page.as_mut() {
                p.prism.busy = false;
            }
            c.render_mods();
        });
        self.render_mods();
    }

    fn crit_pack_rows(&self) -> Vec<Value> {
        let Some(p) = self.page.as_ref() else {
            return vec![];
        };
        let key = if p.prism.addons_tab == 2 {
            "shader"
        } else {
            "resource"
        };
        let q = p.mods.filter.trim().to_lowercase();
        p.prism
            .view
            .as_ref()
            .and_then(|v| v[key].as_array())
            .map(|a| {
                a.iter()
                    .filter(|r| {
                        q.is_empty()
                            || format!(
                                "{} {}",
                                r["title"].as_str().unwrap_or(""),
                                r["file"].as_str().unwrap_or("")
                            )
                            .to_lowercase()
                            .contains(&q)
                    })
                    .cloned()
                    .collect()
            })
            .unwrap_or_default()
    }

    fn crit_pack_act(&mut self, key: &str, action: &str) {
        let id = self.page_id();
        let k = self.crit_kind();
        let Some(r) = self.crit_pack_rows().into_iter().find(|r| r["id"] == key) else {
            return;
        };
        let call = match action {
            "toggle" => {
                let on = if k == PackKind::Shader {
                    r["active"] == true
                } else {
                    r["enabled"] == true
                };
                k.set_enabled(&id, key, !on)
            }
            "remove" => k.remove(&id, key),
            _ => return,
        };
        if let Some(p) = self.page.as_mut() {
            p.prism.busy = true;
        }
        self.render_mods();
        self.run(call, |c, r| {
            if let Err(e) = r {
                c.toast_error(&e.message);
            }
            c.crit_load_packs();
        });
    }

    /// The pack tabs of Crit's View addons dialog: one row per pack in the mods rows' shape (windowed like them).
    fn render_crit_packs(&mut self, running: bool) {
        let Some(w) = self.ui() else { return };
        let list = self.crit_pack_rows();
        let Some(p) = self.page.as_mut() else { return };
        let shader = p.prism.addons_tab == 2;
        let on = |r: &Value| {
            if shader {
                r["active"] == true
            } else {
                r["enabled"] == true
            }
        };
        let (all, enabled) = p
            .prism
            .view
            .as_ref()
            .and_then(|v| v[if shader { "shader" } else { "resource" }].as_array())
            .map_or((0, 0), |a| (a.len(), a.iter().filter(|r| on(r)).count()));
        let d = w.global::<IData>();
        // the dialog's tab labels are fixed: mods-title stays "Mods"
        d.set_mods_sub(ss(&crate::i18n::t_with(
            "prismlayout.installed_enabled",
            &[
                ("installed", &all.to_string()),
                ("enabled", &enabled.to_string()),
            ],
        )));
        d.set_mods_empty_title(ss(&t(if shader {
            "prismlayout.no_shaders"
        } else {
            "prismlayout.no_resourcepacks"
        })));
        d.set_mods_empty_body(ss(""));
        d.set_mods_banner(ss(""));
        d.set_mod_chips(put(d.get_mod_chips(), vec![]));
        d.set_mods_filter_visible(true);
        let busy = running || p.prism.busy;
        let h = mods::ROW_PX;
        let top = p.mods_scroll - 600.0;
        let bottom = p.mods_scroll + p.mods_view + 600.0;
        let first = ((top / h).floor().max(0.0) as usize).min(list.len());
        let last = (((bottom / h).ceil().max(0.0)) as usize).min(list.len());
        let mut out = vec![];
        for (i, r) in list.iter().enumerate().take(last).skip(first) {
            let mut ir = row();
            ir.key = ss(r["id"].as_str().unwrap_or(""));
            ir.title = ss(r["title"].as_str().or(r["file"].as_str()).unwrap_or(""));
            ir.extra = ss(r["version"].as_str().unwrap_or(""));
            ir.sub = ss(r["file"].as_str().unwrap_or(""));
            ir.icon = ss(if shader { "sun" } else { "image" });
            ir.toggle = -1;
            ir.dim = false;
            ir.y = i as f32 * h;
            ir.h = h;
            let is_on = on(r);
            ir.acts = model(vec![
                act(
                    "toggle",
                    if is_on { "eye" } else { "eye-off" },
                    &t(if is_on {
                        "packs.turn_off"
                    } else {
                        "packs.turn_on"
                    }),
                    !busy,
                    false,
                ),
                act("remove", "trash-2", &t("common.remove"), !busy, false),
            ]);
            out.push(ir);
        }
        d.set_mod_rows(mod_rows(d.get_mod_rows(), out));
        d.set_mod_total(list.len() as f32 * h);
    }

    pub fn on_tab_scrolled(&mut self, list: &str, top: f32, view: f32) {
        let Some(p) = self.page.as_mut() else { return };
        // the offset is kept only when the window is drawn again: wheel steps of ~50 px each stay under the threshold
        // and, compared with the previous event, never reached it (the list went blank past the 600 px margin)
        let changed = match list {
            "mods" => {
                let c = (p.mods_scroll - top).abs() > 80.0 || (p.mods_view - view).abs() > 1.0;
                if c {
                    p.mods_scroll = top;
                    p.mods_view = view;
                }
                c
            }
            "shots" => {
                let c = (p.shots_scroll - top).abs() > 80.0 || (p.shots_view - view).abs() > 1.0;
                if c {
                    p.shots_scroll = top;
                    p.shots_view = view;
                }
                c
            }
            "console" => {
                let c =
                    (p.console_scroll - top).abs() > 100.0 || (p.console_view - view).abs() > 1.0;
                if c {
                    p.console_scroll = top;
                    p.console_view = view;
                }
                c
            }
            _ => false,
        };
        if changed {
            self.render_instance();
        }
    }
}

fn sa_clone<T>(x: &std::rc::Rc<T>) -> std::rc::Rc<T> {
    x.clone()
}

fn info_keep_days(info: &Value) -> i64 {
    info["keep_days"].as_i64().unwrap_or(0)
}

impl Ctl {
    /// Enter in the find box, F3, Shift+F3 (`keys::find_key`): the next row that holds the text, shown in the middle.
    pub(crate) fn console_find(&mut self, step: i32) {
        let (hit, q) = {
            let Some(p) = self.page.as_mut() else { return };
            let lines = self.feed.lines(&p.id);
            let rows = p.console.view_rows(lines);
            let texts: Vec<&str> = rows.iter().map(|l| l.text.as_str()).collect();
            let hit = console::find_next(&texts, &p.console.find, p.console.hit, step);
            if let Some(i) = hit {
                p.console.hit = Some(i);
                p.console.follow = false;
            }
            (hit, p.console.find.clone())
        };
        match hit {
            Some(i) => {
                if let Some(w) = self.ui() {
                    let d = w.global::<IData>();
                    d.set_console_goto(i as f32 * console::LINE_PX);
                    d.set_console_goto_n(d.get_console_goto_n() + 1);
                }
            }
            None if !q.is_empty() => {
                self.toast_info(&crate::i18n::t_with(
                    "prismlayout.not_found",
                    &[("text", &q)],
                ));
            }
            None => {}
        }
        self.render_console();
    }
}

/// The page of a tracked mod on the site it came from (`addons_modal.js` URLS); empty when it is not tracked.
fn project_url(m: &Value) -> String {
    let id = m["project_id"].as_str().unwrap_or("");
    if !m["tracked"].as_bool().unwrap_or(false) || id.is_empty() {
        return String::new();
    }
    let id = crate::router::percent_encode(id);
    match m["source"].as_str().unwrap_or("") {
        "modrinth" => format!("https://modrinth.com/project/{id}"),
        "curseforge" => format!("https://www.curseforge.com/projects/{id}"),
        _ => String::new(),
    }
}
