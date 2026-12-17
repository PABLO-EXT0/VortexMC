//! Phase U8 on the U6 page machinery: the Horizon pages as `Snap`s with worker-thread flows. Routes: `#/horizon` (runtime
//! and server tabs; with `?instance=ID` the Horizon instance's channel card and Mods tab), `#/horizon-project`, and Discover
//! for a Horizon instance. Controllers are the headless modules in `pages::hz`; this file only holds them, builds the snapshot,
//! turns events into calls, and watches the task store so a finished task reloads the page.

use super::*;
use crate::pages::hz::{
    self, channel, config, discover as hzd, mods, overview, pack, prepare, project, runtime,
    server, sets, updates,
};
use std::collections::BTreeMap;

type Q = BTreeMap<String, String>;

pub(super) struct RuntimeCtl {
    rt: runtime::Runtime,
    server: server::Server,
    // the VortexMC layout's Overview: every Horizon instance, disk use (measured after the first draw) and why the
    // download could not be reached
    entries: Option<Vec<overview::Entry>>,
    disk: Option<Value>,
    unreachable: Option<String>,
    /// Discards results from an earlier overview reload.
    revision: u64,
}

pub(super) struct ModsCtl {
    instance: Value,
    card: channel::Card,
    mods: mods::Mods,
    panel: prepare::Panel,
    sets: Option<Value>,
    configs: Vec<Value>,
    /// The running build's task id (the flow blocks on its own copy of the panel).
    task: Option<String>,
    check_revision: u64,
    force_check: bool,
}

pub(super) struct DiscoverCtl {
    page: hzd::Page,
    note: Option<crate::pages::snap::NoticeSpec>,
}

#[derive(Clone)]
pub(super) enum Hz {
    Runtime(Arc<Mutex<RuntimeCtl>>),
    Project(Arc<Mutex<project::Project>>),
    Discover(Arc<Mutex<DiscoverCtl>>),
    Mods(Arc<Mutex<ModsCtl>>),
}

impl ModsCtl {
    /// Ask for everything the page shows.
    fn load(&mut self, a: &dyn Api, ui: &dyn Ui) -> bool {
        let id = s(&self.instance, "id").to_string();
        let loaded = self.card.load_local(a, ui);
        if !self.card.nightly() {
            let _ = self.mods.load(a, &id);
            self.panel.view = self.mods.view.clone().unwrap_or(Value::Null);
            self.panel.read_log(a, &id);
            self.sets = sets::load(a, ui, &id);
            self.configs = config::list(a, ui, &id).unwrap_or_default();
        }
        loaded
    }

    /// How many mods the instance holds; None until the list has arrived.
    pub(super) fn mod_count(&self) -> Option<usize> {
        self.mods.view.as_ref().map(|v| arr(v, "mods").len())
    }
}

fn tasks_of(h: &Host) -> BTreeMap<String, Value> {
    h.store.get().tasks.clone()
}

impl Host {
    fn hz_ctl_at(&self, gen: u64) -> Option<Hz> {
        let st = self.st.lock().unwrap();
        match &st.page {
            PageCtl::Hz(h) if st.gen == gen => Some(h.clone()),
            _ => None,
        }
    }

    // ---- mounting ----

    pub(super) fn mount_horizon(self: &Arc<Self>, gen: u64, q: &Q) {
        if let Some(id) = q.get("instance").filter(|i| !i.is_empty()) {
            return self.mount_hz_mods(gen, id);
        }
        let ctl = Arc::new(Mutex::new(RuntimeCtl {
            rt: runtime::Runtime::new(q.get("tab").map_or("runtime", String::as_str)),
            server: server::Server::default(),
            entries: None,
            disk: None,
            unreachable: None,
            revision: 0,
        }));
        self.st.lock().unwrap().page = PageCtl::Hz(Hz::Runtime(ctl));
        self.refresh_hz(gen, true);
        self.watch(gen);
    }

    pub(super) fn mount_hz_project(self: &Arc<Self>, gen: u64, q: &Q) {
        let p = project::Project::load(
            self.api.as_ref(),
            q.get("instance").map_or("", String::as_str),
            q.get("id").map_or("", String::as_str),
        );
        self.st.lock().unwrap().page = PageCtl::Hz(Hz::Project(Arc::new(Mutex::new(p))));
        self.refresh_hz(gen, false);
    }

    pub(super) fn mount_hz_discover(
        self: &Arc<Self>,
        gen: u64,
        instance: Value,
        kind: Option<String>,
    ) {
        let page = hzd::Page::new(instance, kind.as_deref().unwrap_or(""));
        let ctl = Arc::new(Mutex::new(DiscoverCtl { page, note: None }));
        self.st.lock().unwrap().page = PageCtl::Hz(Hz::Discover(ctl));
        self.refresh_hz(gen, true);
    }

    fn mount_hz_mods(self: &Arc<Self>, gen: u64, id: &str) {
        let call = crate::u5::loader::get_instance(id);
        let inst = match self.api.call(call.name, call.args.clone()) {
            Ok(i) if s(&i, "type") == "horizon" => i,
            Ok(_) => {
                return self.set_snap(
                    gen,
                    error_snap(
                        "horizon",
                        &ApiError {
                            code: "x".into(),
                            message: crate::i18n::t("hmods.pick_instance"),
                            details: json!({}),
                        },
                    ),
                )
            }
            Err(e) => return self.set_snap(gen, error_snap("horizon", &e)),
        };
        let ctl = Arc::new(Mutex::new(ModsCtl {
            card: channel::Card::new(inst.clone()),
            instance: inst,
            mods: mods::Mods::default(),
            panel: prepare::Panel::default(),
            sets: None,
            configs: vec![],
            task: None,
            check_revision: 0,
            force_check: false,
        }));
        self.st.lock().unwrap().page = PageCtl::Hz(Hz::Mods(ctl));
        self.refresh_hz(gen, true);
        self.watch(gen);
    }

    /// A finished task of ours (or an account change) reloads the page; a running server's log is polled every 4 s, a running
    /// build's log every second.
    fn watch(self: &Arc<Self>, gen: u64) {
        let me = self.clone();
        std::thread::spawn(move || {
            let mut last = None;
            let mut n = 0u64;
            loop {
                std::thread::sleep(std::time::Duration::from_millis(1000));
                if me.st.lock().unwrap().gen != gen {
                    return;
                }
                n += 1;
                let tasks = tasks_of(&me);
                let key = (
                    runtime::finished_tasks(&tasks),
                    server::finished_server_tasks(&tasks),
                    me.store.get().accounts.to_string(),
                );
                if last.as_ref().is_some_and(|l| l != &key) {
                    me.refresh_hz(gen, true);
                } else if let Some(Hz::Runtime(c)) = me.hz_ctl_at(gen) {
                    let poll = {
                        let g = c.lock().unwrap();
                        g.rt.tab == "server"
                            && g.server.running()
                            && n.is_multiple_of(server::POLL_MS / 1000)
                    };
                    if poll {
                        let mut server = c.lock().unwrap().server.clone();
                        let previous = server.logs.clone();
                        server.poll_logs(me.api.as_ref());
                        let changed = {
                            let mut g = c.lock().unwrap();
                            if g.rt.tab == "server"
                                && g.server.running()
                                && g.server.status == server.status
                                && g.server.logs == previous
                                && g.server.logs != server.logs
                            {
                                g.server.logs = server.logs;
                                true
                            } else {
                                false
                            }
                        };
                        if changed {
                            me.refresh_hz(gen, false);
                        }
                    }
                } else if let Some(Hz::Mods(c)) = me.hz_ctl_at(gen) {
                    let pending = {
                        let g = c.lock().unwrap();
                        g.task.as_ref().map(|task| {
                            (
                                task.clone(),
                                s(&g.instance, "id").to_string(),
                                g.panel.clone(),
                            )
                        })
                    };
                    if let Some((task, id, mut p)) = pending {
                        let previous = p.log.clone();
                        p.read_log(me.api.as_ref(), &id);
                        let changed = {
                            let mut g = c.lock().unwrap();
                            if g.task.as_ref() == Some(&task)
                                && g.panel.log == previous
                                && g.panel.log != p.log
                            {
                                g.panel.log = p.log;
                                true
                            } else {
                                false
                            }
                        };
                        if changed {
                            me.refresh_hz(gen, false);
                        }
                    }
                }
                last = Some(key);
            }
        });
    }

    // ---- snapshots ----

    /// Leather's Horizon page ends with the mods of every Horizon instance: a row each, with "Mods and native build" and "Browse mods".
    fn leather_mods(&self, sn: &mut crate::pages::snap::Snap) {
        use crate::pages::snap::{ActSpec, RowSpec};
        let t = crate::i18n::t;
        sn.rows
            .push(RowSpec::header(&t("leatherlayout.horizon_mods")));
        let mut note = RowSpec::row("hzmods-note", &t("leatherlayout.horizon_mods_hint"));
        note.kind = "note".into();
        sn.rows.push(note);
        let list = self
            .api
            .call("list_instances", vec![])
            .ok()
            .and_then(|v| v["instances"].as_array().cloned())
            .unwrap_or_default();
        let hz: Vec<&Value> = list.iter().filter(|i| i["type"] == "horizon").collect();
        if hz.is_empty() {
            let mut r = RowSpec::row("hzmods-none", &t("leatherlayout.no_horizon_instances"));
            r.kind = "note".into();
            sn.rows.push(r);
        }
        for i in hz {
            let mut r = RowSpec::row(s(i, "id"), s(i, "name"));
            r.sub = s(i, "mc_version").to_string();
            r.acts = vec![
                ActSpec::new("hzmods", &t("leatherlayout.mods_and_build"), "").icon("package"),
                ActSpec::new("hzbrowse", &t("leatherlayout.browse_mods"), "").icon("search"),
            ];
            sn.rows.push(r);
        }
    }

    pub(super) fn refresh_hz(self: &Arc<Self>, gen: u64, load: bool) {
        let Some(ctl) = self.hz_ctl_at(gen) else {
            return;
        };
        let ui = self.ui_seam();
        let st = self.store.get();
        let info = st.info.clone().unwrap_or(Value::Null);
        let tasks = st.tasks.clone();
        let sn = match ctl {
            Hz::Runtime(c) => {
                let unified = crate::u6host::unified();
                let draw = |g: &RuntimeCtl| {
                    let mut sn = runtime_view(g, unified, &info, &st.accounts, &tasks);
                    if g.rt.tab != "server" && crate::layouts::layout_of(st.ui()) == "leatherlayout"
                    {
                        self.leather_mods(&mut sn);
                    }
                    sn
                };
                let mut g = c.lock().unwrap();
                if load {
                    g.revision += 1;
                    if let Err(e) = g.rt.load(self.api.as_ref()) {
                        return self.set_snap(gen, error_snap("horizon", &e));
                    }
                    let ready = g.rt.status.as_ref().is_some_and(|s| s["step"] == "ready");
                    g.server.ready = ready;
                    if g.rt.tab == "server" {
                        g.server.draw(self.api.as_ref(), ui.as_ref());
                    }
                }
                if load && unified && g.rt.tab != "server" {
                    // Publish the local list before checking each instance or measuring disk use.
                    let revision = g.revision;
                    self.set_snap(gen, draw(&g));
                    drop(g);
                    // a failed list is a toast and an empty overview: the page's other controls still work
                    let list = overview::gather(self.api.as_ref())
                        .map_err(|e| hz::fail(ui.as_ref(), &e))
                        .unwrap_or_default();
                    g = c.lock().unwrap();
                    if g.revision != revision {
                        return;
                    }
                    g.entries = Some(list);
                    g.disk = None;
                    self.set_snap(gen, draw(&g));
                    drop(g);
                    let me = self.clone();
                    let details = c.clone();
                    std::thread::spawn(move || {
                        let count = {
                            let g = details.lock().unwrap();
                            if g.revision != revision {
                                return;
                            }
                            g.entries.as_ref().map_or(0, Vec::len)
                        };
                        for index in 0..count {
                            if me.st.lock().unwrap().gen != gen {
                                return;
                            }
                            let mut entry = {
                                let g = details.lock().unwrap();
                                if g.revision != revision {
                                    return;
                                }
                                g.entries.as_ref().unwrap()[index].clone()
                            };
                            overview::enrich(me.api.as_ref(), &mut entry);
                            {
                                let mut g = details.lock().unwrap();
                                if g.revision != revision {
                                    return;
                                }
                                g.entries.as_mut().unwrap()[index] = entry;
                            }
                            me.refresh_hz(gen, false);
                        }
                    });
                    let me = self.clone();
                    std::thread::spawn(move || {
                        if me.st.lock().unwrap().gen != gen {
                            return;
                        }
                        if c.lock().unwrap().revision != revision {
                            return;
                        }
                        let disk = me.api.call("get_storage_usage", vec![]).ok();
                        if me.st.lock().unwrap().gen != gen {
                            return;
                        }
                        {
                            let mut g = c.lock().unwrap();
                            if g.revision != revision {
                                return;
                            }
                            g.disk = disk;
                        }
                        me.refresh_hz(gen, false);
                    });
                    return;
                }
                // Keep publication ordered with the detail and disk workers.
                return self.set_snap(gen, draw(&g));
            }
            Hz::Project(c) => c.lock().unwrap().snap(),
            Hz::Discover(c) => {
                let mut g = c.lock().unwrap();
                if load {
                    g.page.search(self.api.as_ref());
                    g.note = if g.page.nightly() {
                        None
                    } else {
                        project::prepare_note(self.api.as_ref(), &g.page.instance)
                    };
                }
                let note = g.note.clone();
                g.page.snap(note, now())
            }
            Hz::Mods(c) => {
                let mut g = c.lock().unwrap();
                if load {
                    g.check_revision += 1;
                    g.card.checking = false;
                    let loaded = g.load(self.api.as_ref(), ui.as_ref());
                    if loaded && g.card.nightly() {
                        self.check_nightly(c.clone(), &mut g, gen);
                    }
                }
                // the instance header above says the same as this panel's badge
                let id = s(&g.instance, "id").to_string();
                let build = s(&g.panel.view["status"], "state").to_string();
                self.post(move |_, _| {
                    crate::pages_u5::with_ctl(|c| c.set_build_state(&id, &build));
                });
                // Publish while holding the controller lock, as with the status worker.
                return self.set_snap(gen, mods_snap(&g, &tasks, self.tasks.as_ref()));
            }
        };
        self.set_snap(gen, sn);
    }

    /// Fetch release information after the local card is available. A newer
    /// check or reload supersedes this result, and navigation discards it.
    /// `force_check` is spent only when the check really starts.
    fn check_nightly(self: &Arc<Self>, c: Arc<Mutex<ModsCtl>>, g: &mut ModsCtl, gen: u64) {
        g.check_revision += 1;
        let revision = g.check_revision;
        g.card.checking = true;
        let card = g.card.clone();
        let me = self.clone();
        std::thread::spawn(move || {
            if me.st.lock().unwrap().gen != gen {
                return;
            }
            let force = {
                let mut g = c.lock().unwrap();
                if g.check_revision != revision {
                    return;
                }
                std::mem::take(&mut g.force_check)
            };
            let result = card.check_status(me.api.as_ref(), force);
            if me.st.lock().unwrap().gen != gen {
                return;
            }
            let error = {
                let mut g = c.lock().unwrap();
                if g.check_revision != revision {
                    return;
                }
                g.card.checking = false;
                match result {
                    Ok(status) => {
                        g.card.status = Some(status);
                        None
                    }
                    Err(error) => {
                        g.card.status = Some(json!({"error": error.message.clone()}));
                        Some(error)
                    }
                }
            };
            if let Some(error) = error {
                hz::fail(me.ui_seam().as_ref(), &error);
            }
            me.refresh_hz(gen, false);
        });
    }

    // ---- events ----

    pub(super) fn hz_event(self: &Arc<Self>, area: &str, id: &str, arg: &str) {
        let gen = self.st.lock().unwrap().gen;
        let Some(ctl) = self.hz_ctl_at(gen) else {
            return;
        };
        let ui = self.ui_seam();
        let api = self.api.clone();
        let mut load = false;
        // the Add mods button opens its menu (on the UI thread: the pick popup is anchored by the click)
        if area == "toolbar" && id == "add" && matches!(ctl, Hz::Mods(_)) {
            self.post(|me, win| {
                let opts = mods::add_menu()
                    .into_iter()
                    .map(|(i, l)| (i, l, false))
                    .collect();
                me.open_pick(win, "hzadd", crate::i18n::t("instance_mods.add_mods"), opts);
            });
            return;
        }
        match ctl {
            Hz::Runtime(c) => match (area, id) {
                ("tab" | "row.tab", t) => {
                    let ready = {
                        let mut g = c.lock().unwrap();
                        g.rt.tab = t.to_string();
                        g.rt.status.as_ref().is_some_and(|s| s["step"] == "ready")
                    };
                    c.lock().unwrap().server.ready = ready;
                    (self.go)(&format!("#/horizon?tab={t}"));
                    load = true;
                }
                ("toolbar" | "row.update", "update" | "plate") => {
                    let status = c.lock().unwrap().rt.status.clone().unwrap_or(Value::Null);
                    if crate::u6host::unified() {
                        // a source that does not answer stays on the page, not in a passing toast
                        let failed = runtime::try_update(api.as_ref(), ui.as_ref(), &status).err();
                        c.lock().unwrap().unreachable = match failed {
                            Some(e) if matches!(e.code.as_str(), "network" | "rate_limited") => {
                                Some(e.message)
                            }
                            Some(e) => {
                                hz::fail(ui.as_ref(), &e);
                                None
                            }
                            None => None,
                        };
                    } else {
                        runtime::update(api.as_ref(), ui.as_ref(), &status);
                    }
                }
                ("row.open", iid) => (self.go)(&format!(
                    "#/instance?id={}",
                    crate::pages::discover::enc(iid)
                )),
                ("row.content", iid) => (self.go)(&format!(
                    "#/instance?id={}&tab=mods",
                    crate::pages::discover::enc(iid)
                )),
                ("toolbar", "prepare") | ("row.prepare", _) => {
                    runtime::prepare_again(api.as_ref(), ui.as_ref())
                }
                ("toolbar", "instances") | ("row.instances", _) => (self.go)("#/instances"),
                // sign-in lives on the Accounts page; the gate sends the player there with the one thing that opens Horizon
                ("notice", "gate") => (self.go)("#/accounts"),
                ("row.remove", bid) => load = runtime::remove_build(api.as_ref(), ui.as_ref(), bid),
                ("row.setup", _) => {
                    let ok = c.lock().unwrap().server.ask_setup(ui.as_ref());
                    if ok {
                        c.lock().unwrap().server.set_up(api.as_ref(), ui.as_ref());
                        load = true;
                    }
                }
                ("row.start", _) => {
                    c.lock()
                        .unwrap()
                        .server
                        .run(api.as_ref(), ui.as_ref(), "horizon_server_start")
                }
                ("row.stop", _) => {
                    c.lock()
                        .unwrap()
                        .server
                        .run(api.as_ref(), ui.as_ref(), "horizon_server_stop")
                }
                ("row.restart", _) => {
                    c.lock()
                        .unwrap()
                        .server
                        .restart(api.as_ref(), ui.as_ref(), self.tasks.as_ref())
                }
                ("row.delete-server", _) => {
                    load = c.lock().unwrap().server.delete(
                        api.as_ref(),
                        ui.as_ref(),
                        self.tasks.as_ref(),
                    )
                }
                ("row.refresh", _) => load = true,
                // Leather's list of Horizon instances under the page (leatherlayout/horizon.js)
                ("row.hzmods", iid) => (self.go)(&format!(
                    "#/horizon?instance={}",
                    crate::pages::discover::enc(iid)
                )),
                ("row.hzbrowse", iid) => (self.go)(&format!(
                    "#/discover?instance={}",
                    crate::pages::discover::enc(iid)
                )),
                ("field", "commit") => {
                    c.lock()
                        .unwrap()
                        .server
                        .command(api.as_ref(), ui.as_ref(), arg);
                }
                ("retry", _) => load = true,
                _ => return,
            },
            Hz::Project(c) => match (area, id) {
                ("toolbar", "install") => {
                    let added =
                        c.lock()
                            .unwrap()
                            .install(api.as_ref(), ui.as_ref(), self.tasks.as_ref());
                    if let Some((inst, hit)) = added.filter(|_| super::unified()) {
                        // the page redraws once the alert is answered
                        project::rebuild_alert(ui.as_ref(), &inst, &hit);
                    }
                }
                ("toolbar", "online") => c.lock().unwrap().view_online(ui.as_ref()),
                ("nav", "back") => {
                    let h = c.lock().unwrap().back_hash();
                    (self.go)(&h)
                }
                ("retry", _) => {
                    let (inst, pid) = {
                        let g = c.lock().unwrap();
                        (
                            g.instance
                                .as_ref()
                                .map(|i| s(i, "id").to_string())
                                .unwrap_or_default(),
                            g.query_id.clone(),
                        )
                    };
                    *c.lock().unwrap() = project::Project::load(api.as_ref(), &inst, &pid);
                }
                _ => return,
            },
            Hz::Discover(c) => {
                load = self.hz_discover_event(&c, area, id, arg, gen);
                if !load && area != "tab" {
                    // nothing to fetch: draw again
                }
            }
            Hz::Mods(c) => load = self.hz_mods_event(&c, gen, area, id, arg),
        }
        self.refresh_hz(gen, load);
    }

    fn hz_discover_event(
        self: &Arc<Self>,
        c: &Arc<Mutex<DiscoverCtl>>,
        area: &str,
        id: &str,
        arg: &str,
        gen: u64,
    ) -> bool {
        let ui = self.ui_seam();
        match (area, id) {
            ("tab", k) => {
                c.lock().unwrap().page.q.kind = k.to_string();
                true
            }
            ("field", _) => {
                // 180 ms after the last keystroke
                c.lock().unwrap().page.q.query = arg.trim().to_string();
                let me = self.clone();
                let stamp = now_ms();
                self.st.lock().unwrap().debounce_stamp = stamp;
                std::thread::spawn(move || {
                    std::thread::sleep(std::time::Duration::from_millis(hzd::DEBOUNCE_MS));
                    if me.st.lock().unwrap().debounce_stamp == stamp {
                        me.refresh_hz(gen, true);
                    }
                });
                false
            }
            ("filter", "sort") => {
                let mut g = c.lock().unwrap();
                let list = hzd::sorts();
                let at = list
                    .iter()
                    .position(|(k, _)| *k == g.page.q.sort)
                    .unwrap_or(0);
                g.page.q.sort = list[(at + 1) % list.len()].0.to_string();
                true
            }
            ("filter", "category") => {
                let mut g = c.lock().unwrap();
                let mut all = vec![String::new()];
                all.extend(g.page.categories.clone());
                let at = all
                    .iter()
                    .position(|k| *k == g.page.q.category)
                    .unwrap_or(0);
                g.page.q.category = all[(at + 1) % all.len()].clone();
                true
            }
            ("filter", "back") => {
                let h = c.lock().unwrap().page.back_hash();
                (self.go)(&h);
                false
            }
            ("notice", "prepare") => {
                let h = project::prepare_hash(s(&c.lock().unwrap().page.instance, "id"));
                (self.go)(&h);
                false
            }
            ("card.details", key) => {
                let h = c.lock().unwrap().page.details_hash(key);
                (self.go)(&h);
                false
            }
            ("card.install", key) => {
                let (inst, hit) = {
                    let mut g = c.lock().unwrap();
                    g.page.busy.insert(key.to_string());
                    (
                        g.page.instance.clone(),
                        g.page.hits.iter().find(|h| s(h, "id") == key).cloned(),
                    )
                };
                self.refresh_hz(gen, false);
                if let Some(h) = hit {
                    project::install_project(
                        self.api.as_ref(),
                        ui.as_ref(),
                        self.tasks.as_ref(),
                        &inst,
                        &h,
                    );
                }
                c.lock().unwrap().page.busy.remove(key);
                true
            }
            ("retry", _) => true,
            _ => false,
        }
    }

    fn hz_mods_event(
        self: &Arc<Self>,
        c: &Arc<Mutex<ModsCtl>>,
        gen: u64,
        area: &str,
        id: &str,
        _arg: &str,
    ) -> bool {
        let ui = self.ui_seam();
        let api = self.api.clone();
        let inst = c.lock().unwrap().instance.clone();
        let iid = s(&inst, "id").to_string();
        let reload: Arc<dyn Fn() + Send + Sync> = {
            let me = self.clone();
            Arc::new(move || {
                let gen = me.st.lock().unwrap().gen;
                let m = me.clone();
                std::thread::spawn(move || m.refresh_hz(gen, true));
            })
        };
        let (act, row) = match area.strip_prefix("row.") {
            Some(a) => (a, id),
            None => (area, id),
        };
        match (area, id) {
            ("toolbar", "browse") => (self.go)(&mods::browse_hash(&iid)),
            ("toolbar", "add-file") | ("toolbar", "add-folder") => {
                let call = if id == "add-file" {
                    "horizon_native_add_file"
                } else {
                    "horizon_native_add_dropped_unused"
                };
                let call = if id == "add-folder" {
                    "horizon_native_add_folder"
                } else {
                    call
                };
                let r = mods::add_from_picker(api.as_ref(), ui.as_ref(), &iid, call);
                self.after_added(r, &inst);
                return true;
            }
            ("toolbar", "export") => {
                pack::export_pack(api.as_ref(), ui.as_ref(), &inst);
                return false;
            }
            ("notice", "copy-command") => {
                let cmd = c.lock().unwrap().panel.view["prerequisites"]["command"]
                    .as_str()
                    .unwrap_or("")
                    .to_string();
                self.copy_text(&cmd);
                return false;
            }
            _ => {}
        }
        // rows
        match act {
            "toggle" => {
                let (r, on) = row.split_once('|').unwrap_or((row, "0"));
                if r == "channel-update" {
                    let mut g = c.lock().unwrap();
                    g.check_revision += 1;
                    g.card.checking = false;
                    g.card.set_auto(api.as_ref(), ui.as_ref(), on == "1");
                } else if r.starts_with("try-") {
                    c.lock().unwrap().panel.isolate = on == "1";
                    return false;
                } else {
                    mods::toggle(api.as_ref(), ui.as_ref(), &iid, r, on == "1");
                }
                true
            }
            "choose" => {
                let v = row.strip_prefix("build:").unwrap_or("");
                let mut g = c.lock().unwrap();
                g.check_revision += 1;
                g.card.checking = false;
                g.card.choose_build_only(api.as_ref(), ui.as_ref(), v);
                true
            }
            "update" if row == "channel-update" => {
                let mut card = {
                    let mut g = c.lock().unwrap();
                    g.check_revision += 1;
                    g.card.checking = false;
                    g.card.clone()
                };
                card.run_update_only(api.as_ref(), ui.as_ref(), self.tasks.as_ref());
                c.lock().unwrap().force_check = true;
                true
            }
            "check" => {
                let mut g = c.lock().unwrap();
                if g.card.nightly() {
                    g.force_check = true;
                    self.check_nightly(c.clone(), &mut g, gen);
                }
                false
            }
            "setup" => {
                (self.go)("#/horizon");
                false
            }
            "folder" => {
                c.lock()
                    .unwrap()
                    .card
                    .open_mods_folder(api.as_ref(), ui.as_ref());
                false
            }
            "convert" => {
                channel::convert_instance(api.as_ref(), ui.as_ref(), self.tasks.as_ref(), &inst);
                false
            }
            "update" => {
                updates::preview(
                    api.clone(),
                    ui.as_ref(),
                    self.tasks.as_ref(),
                    &iid,
                    Some(row),
                    reload,
                );
                false
            }
            "check-updates" | "review-updates" => {
                updates::preview(
                    api.clone(),
                    ui.as_ref(),
                    self.tasks.as_ref(),
                    &iid,
                    None,
                    reload,
                );
                false
            }
            "rollback" => {
                updates::roll_back(api.as_ref(), ui.as_ref(), &iid, row);
                true
            }
            "details" => {
                if let Some(m) = c.lock().unwrap().mods.find(row) {
                    ui.ask(mods::details(&m));
                }
                false
            }
            "reveal" => {
                mods::reveal(api.as_ref(), ui.as_ref(), &iid, row);
                false
            }
            "remove" => {
                if let Some(m) = c.lock().unwrap().mods.find(row) {
                    mods::remove(api.clone(), ui.as_ref(), &iid, &m, reload);
                }
                false
            }
            "save" => sets::save(api.as_ref(), ui.as_ref(), &iid),
            "use" => {
                let set = c.lock().unwrap().sets.as_ref().and_then(|v| {
                    arr(v, "sets")
                        .iter()
                        .find(|x| row == format!("set:{}", s(x, "id")))
                        .cloned()
                });
                if let Some(set) = set {
                    sets::use_set(api.clone(), ui.as_ref(), &iid, &set, reload);
                }
                false
            }
            "delete" => {
                let sid = row.strip_prefix("set:").unwrap_or(row);
                sets::remove(api.as_ref(), ui.as_ref(), &iid, sid);
                true
            }
            "edit" => {
                let f = row.strip_prefix("cfg:").unwrap_or(row);
                config::edit(api.clone(), ui.as_ref(), &iid, f);
                true
            }
            "cancel" => {
                if let Some(t) = c.lock().unwrap().task.clone() {
                    prepare::cancel(api.as_ref(), ui.as_ref(), &t);
                }
                false
            }
            "base-check" => {
                prepare::check_base(api.as_ref(), ui.as_ref(), self.tasks.as_ref(), &iid);
                true
            }
            p if p.starts_with("profile:") => {
                prepare::set_profile(api.as_ref(), ui.as_ref(), &iid, &p[8..]);
                true
            }
            p if p.starts_with("keep:") => {
                let (panel, mods_of) = {
                    let g = c.lock().unwrap();
                    let i: usize = p[5..].parse().unwrap_or(usize::MAX);
                    let m: Vec<String> = arr(&g.panel.view["status"], "groups")
                        .get(i)
                        .map(|gr| {
                            arr(gr, "mods")
                                .iter()
                                .filter_map(|x| x.as_str().map(String::from))
                                .collect()
                        })
                        .unwrap_or_default();
                    (g.panel.clone(), m)
                };
                prepare::turn_off_others(api.as_ref(), ui.as_ref(), &panel, &iid, &mods_of);
                true
            }
            p => {
                // a build button: only `prepare::start` can start one, and it asks for consent first
                let extra = c.lock().unwrap().panel.extra_for(p);
                let Some(extra) = extra else { return false };
                let mut panel = c.lock().unwrap().panel.clone();
                let cc = c.clone();
                prepare::start(
                    api.as_ref(),
                    ui.as_ref(),
                    self.tasks.as_ref(),
                    &mut panel,
                    &iid,
                    extra,
                    &|t| cc.lock().unwrap().task = Some(t.to_string()),
                );
                let mut g = c.lock().unwrap();
                g.task = None;
                g.panel.log = panel.log;
                true
            }
        }
    }

    fn after_added(self: &Arc<Self>, r: mods::Added, inst: &Value) {
        if let mods::Added::Review(rv) = r {
            pack::run_pack_review(
                self.api.as_ref(),
                self.ui_seam().as_ref(),
                self.tasks.as_ref(),
                inst,
                &rv,
            );
        }
    }

    /// There is no clipboard in the native window: the command is shown in a message the player can read and type.
    fn copy_text(self: &Arc<Self>, text: &str) {
        self.show_toast(ToastKind::Info, text.to_string(), None);
    }
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

/// A Horizon instance's mods page as it first loads (`u6host::draw_embedded`).
pub(super) fn mods_snap_of(
    api: &dyn Api,
    ui: &dyn Ui,
    tasks: &dyn Tasks,
    id: &str,
) -> crate::pages::snap::Snap {
    let call = crate::u5::loader::get_instance(id);
    let inst = api.call(call.name, call.args).expect("instance");
    let mut g = ModsCtl {
        card: channel::Card::new(inst.clone()),
        instance: inst,
        mods: mods::Mods::default(),
        panel: prepare::Panel::default(),
        sets: None,
        configs: vec![],
        task: None,
        check_revision: 0,
        force_check: false,
    };
    if g.load(api, ui) && g.card.nightly() {
        // as check_nightly does: the error shows on the card and as one toast
        g.card.status = Some(match g.card.check_status(api, false) {
            Ok(status) => status,
            Err(e) => {
                hz::fail(ui, &e);
                json!({"error": e.message})
            }
        });
    }
    mods_snap(&g, &BTreeMap::new(), tasks)
}

/// The runtime page's snapshot; the VortexMC layout (`unified`) arranges it as Overview and Dedicated server.
fn runtime_view(
    g: &RuntimeCtl,
    unified: bool,
    info: &Value,
    accounts: &Value,
    tasks: &BTreeMap<String, Value>,
) -> crate::pages::snap::Snap {
    let mut sn = runtime::snap(&g.rt, info, accounts, tasks);
    if g.rt.tab == "server" {
        sn.rows.retain(|r| r.col == 0); // the plate and the tabs stay; the builds go
    }
    if unified {
        overview::arrange(&mut sn, &g.rt, g.entries.as_deref(), g.disk.as_ref());
        sn.notices
            .extend(g.unreachable.as_deref().map(overview::unreachable));
    }
    if g.rt.tab == "server" {
        g.server.fill(&mut sn);
    }
    sn
}

/// tests/layout.rs: the VortexMC Horizon page on `tab`, from the controllers and view code the running app uses.
pub(super) fn page_snap_of(
    api: &dyn Api,
    ui: &dyn Ui,
    tab: &str,
    unreachable: Option<&str>,
) -> crate::pages::snap::Snap {
    let mut g = RuntimeCtl {
        rt: runtime::Runtime::new(tab),
        server: server::Server::default(),
        entries: overview::gather(api).ok().map(|mut list| {
            list.iter_mut().for_each(|e| overview::enrich(api, e));
            list
        }),
        disk: api.call("get_storage_usage", vec![]).ok(),
        unreachable: unreachable.map(String::from),
        revision: 0,
    };
    g.rt.load(api).expect("horizon_status");
    g.server.ready = true;
    g.server.draw(api, ui);
    let accounts = json!({"accounts": []});
    runtime_view(&g, true, &Value::Null, &accounts, &BTreeMap::new())
}

/// The Horizon instance's page: the channel card, and for Native the build panel, updates, mods, sets and configs.
fn mods_snap(
    g: &ModsCtl,
    tasks: &BTreeMap<String, Value>,
    t: &dyn Tasks,
) -> crate::pages::snap::Snap {
    use crate::pages::snap::{card, NoticeSpec, RowSpec, Snap};
    let mut sn = Snap {
        page: "horizon".into(),
        heading: s(&g.instance, "name").to_string(),
        subheading: crate::i18n::t("common.horizon"),
        state: "ready".into(),
        ..Snap::default()
    };
    // the VortexMC layout leads with the game that has to be built; its channel and versions follow
    let lead_with_build = crate::u6host::unified() && !g.card.nightly();
    let channel_rows = || {
        if crate::u6host::unified() {
            g.card.grouped_rows()
        } else {
            g.card.rows()
        }
    };
    if !lead_with_build {
        sn.rows.extend(card(channel_rows()));
    }
    if g.card.nightly() {
        let (title, body, action) = mods::nightly_note(&g.instance);
        let mut r = RowSpec::row("nightly-note", &title);
        r.sub = body;
        r.acts = vec![crate::pages::snap::ActSpec::new("convert", &action, "primary").icon("copy")];
        sn.rows.extend(card(vec![r]));
        return sn;
    }
    sn.toolbar = mods::header_acts();
    let mut panel = g.panel.clone();
    panel.task_id = g.task.clone();
    let progress = g.task.as_ref().map(|id| {
        let task = tasks.get(id);
        (
            t.progress(id),
            task.map(|x| s(x, "message").to_string())
                .unwrap_or_default(),
        )
    });
    let (n, rows) = prepare::rows(&panel, progress);
    sn.notices.extend(n);
    sn.rows.extend(card(rows));
    if lead_with_build {
        sn.rows.extend(card(channel_rows()));
    }
    let mut mods_card = vec![RowSpec::header(&crate::i18n::t("common.mods"))];
    let empty = g
        .mods
        .view
        .as_ref()
        .is_some_and(|v| arr(v, "mods").is_empty());
    if crate::u6host::unified() {
        sn.toolbar = mods::quiet_acts(std::mem::take(&mut sn.toolbar), empty);
    }
    if let Some(v) = &g.mods.view {
        let bar = updates::bar(v);
        let mut r = RowSpec::row("updates-bar", &bar.ready.clone().unwrap_or_default());
        r.acts.push(
            crate::pages::snap::ActSpec::new("check-updates", &bar.check_label, "secondary")
                .icon("refresh-cw"),
        );
        if bar.open > 0 {
            r.acts.push(
                crate::pages::snap::ActSpec::new("review-updates", &bar.review_label, "primary")
                    .icon("download"),
            );
        }
        mods_card.push(r);
        if let Some((id, label)) = bar.undo {
            let mut u = RowSpec::row(&id, &label);
            u.acts.push(
                crate::pages::snap::ActSpec::new(
                    "rollback",
                    &crate::i18n::t("common.undo"),
                    "ghost",
                )
                .icon("rotate-ccw"),
            );
            mods_card.push(u);
        }
    }
    mods_card.push(RowSpec::note(&crate::i18n::t("horizon_native.java_note")));
    sn.notices.extend(g.mods.notices());
    mods_card.extend(g.mods.rows());
    if !empty {
        // the empty state already says a file can be dropped here
        mods_card.push(RowSpec::note(&crate::i18n::t("horizon_native.drop_hint")));
    }
    sn.rows.extend(card(mods_card));
    if let Some(v) = &g.sets {
        sn.rows.extend(card(sets::rows(v)));
    }
    sn.rows.extend(card(config::rows(&g.configs)));
    if let Some(e) = &g.mods.error {
        sn.notices.push(NoticeSpec {
            kind: "danger".into(),
            body: e.clone(),
            ..NoticeSpec::default()
        });
    }
    sn
}
