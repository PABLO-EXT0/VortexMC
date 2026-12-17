//! The U6 pages alive: routes `/discover`, `/packs`, `/trash`, the dialogs of their flows, toasts and pictures. Controllers
//! (src/pages) run on worker threads and block on the backend; the UI thread only draws the latest `Snap` and forwards
//! events. `SlintUi` is the `Ui` seam: a flow that asks a question blocks its worker until the dialog is answered.

use crate::bridge::ApiError;
use crate::i18n::t_with;
use crate::pages::dialogs::{AskForm, Form, ReviewDialog, WizardCmd, WizardForm};
use crate::pages::discover::{self, Applied, Discover, InstallClick, Memory, Mount, Route};
use crate::pages::import::Wizard;
use crate::pages::packs::{DroppedFile, Mounted, Packs, Tab};
use crate::pages::port::*;
use crate::pages::snap::{discover_options, discover_snap, packs_snap, trash_snap, Snap};
use crate::pages::trash::{self, ItemsPanel, WorldsPanel};
use crate::shell::ui::{AppWindow, U6Data};
use crate::u6view::{self, Icons};
use serde_json::{json, Value};
use slint::{ComponentHandle, Weak};
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};

mod u8host;

pub type Go = Arc<dyn Fn(&str) + Send + Sync>;
const PIC_SLOTS: usize = 6;
static PIC_BUSY: (Mutex<usize>, std::sync::Condvar) = (Mutex::new(0), std::sync::Condvar::new());

/// One of `PIC_SLOTS` concurrent picture fetches; released on drop.
struct PicSlot;
impl PicSlot {
    fn take() -> Self {
        let mut n = PIC_BUSY.0.lock().unwrap();
        while *n >= PIC_SLOTS {
            n = PIC_BUSY.1.wait(n).unwrap();
        }
        *n += 1;
        PicSlot
    }
}
impl Drop for PicSlot {
    fn drop(&mut self) {
        *PIC_BUSY.0.lock().unwrap() -= 1;
        PIC_BUSY.1.notify_one();
    }
}

/// The backend's cached picture for an https URL (`vx_net::icon_cache`): a file path, fetched at most once.
pub type IconSource = Arc<dyn Fn(&str) -> Option<PathBuf> + Send + Sync>;
/// Tells the session what Discover wants remembered (`session.remember`).
pub type Remember = Arc<dyn Fn(Value) + Send + Sync>;

const TOAST_MS: u64 = 5000;
const SCROLL_STEP: f32 = 40.0;

enum PageCtl {
    None,
    Discover {
        d: Arc<Mutex<Discover>>,
        deb: Arc<Mutex<u64>>,
    },
    Packs {
        p: Packs,
        filter: Arc<Mutex<String>>,
    },
    Trash {
        tab: Arc<Mutex<String>>,
        items: Arc<Mutex<ItemsPanel>>,
        worlds: Arc<Mutex<WorldsPanel>>,
    },
    /// Phase U8: the Horizon pages (`u8host`).
    Hz(u8host::Hz),
}

struct Pick {
    which: String,
}

struct UiState {
    snap: Snap,
    scroll: f32,
    w: f32,
    h: f32,
    last_render_scroll: f32,
    icons: Icons,
    loading: HashSet<String>,
    form: Option<Box<dyn Form>>,
    pick: Option<Pick>,
    toast: Option<(u64, Option<Box<dyn FnOnce() + Send>>)>,
    toast_id: u64,
    page: PageCtl,
    gen: u64,
    manual_refresh_gen: Option<u64>,
    /// Horizon Discover: the last keystroke's stamp (a search waits 180 ms for it to stay the latest).
    debounce_stamp: u64,
    /// The page is drawn inside the instance page's Content tab: no heading or tabs of its own.
    embedded: bool,
}

pub struct Host {
    win: Weak<AppWindow>,
    api: Arc<dyn Api>,
    tasks: Arc<dyn Tasks>,
    go: Go,
    icon_src: IconSource,
    remember: Remember,
    memory: Mutex<Memory>,
    prefetch: Mutex<crate::prefetch::Prefetch>,
    store: Arc<crate::store::Store<crate::store::AppState>>,
    st: Mutex<UiState>,
    subs: Mutex<Vec<vx_core::events::Subscription>>,
}

pub type SharedHost = Arc<Host>;

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

/// Standard base64 (no padding needed to be right: the pack thumbnails come with it).
pub fn base64_decode(s: &str) -> Option<Vec<u8>> {
    let val = |c: u8| match c {
        b'A'..=b'Z' => Some(c - b'A'),
        b'a'..=b'z' => Some(c - b'a' + 26),
        b'0'..=b'9' => Some(c - b'0' + 52),
        b'+' => Some(62),
        b'/' => Some(63),
        _ => None,
    };
    let mut out = vec![];
    let (mut acc, mut bits) = (0u32, 0);
    for c in s.bytes().filter(|c| *c != b'=' && !c.is_ascii_whitespace()) {
        acc = acc << 6 | val(c)? as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
            acc &= (1 << bits) - 1;
        }
    }
    Some(out)
}

impl Host {
    pub fn install(
        win: &AppWindow,
        api: Arc<dyn Api>,
        tasks: Arc<dyn Tasks>,
        store: Arc<crate::store::Store<crate::store::AppState>>,
        go: Go,
        icon_src: IconSource,
        remember: Remember,
    ) -> SharedHost {
        let host = Arc::new(Host {
            win: win.as_weak(),
            api,
            tasks,
            go,
            icon_src,
            remember,
            memory: Mutex::new(Memory::default()),
            prefetch: Mutex::new(crate::prefetch::Prefetch::default()),
            store,
            subs: Mutex::new(vec![]),
            st: Mutex::new(UiState {
                snap: Snap::default(),
                scroll: 0.0,
                w: 900.0,
                h: 500.0,
                last_render_scroll: 0.0,
                icons: Icons::default(),
                loading: HashSet::new(),
                form: None,
                pick: None,
                toast: None,
                toast_id: 0,
                page: PageCtl::None,
                gen: 0,
                manual_refresh_gen: None,
                debounce_stamp: 0,
                embedded: false,
            }),
        });
        let d = win.global::<U6Data>();
        let h = host.clone();
        let weak = win.as_weak();
        d.on_act(move |area, id, arg| {
            Host::act(&h, area.as_str(), id.as_str(), arg.as_str());
            // a row's tick box was pressed: new elements for that row, so it shows what the model says
            if id == "toggle" || id == "select" {
                if let Some(w) = weak.upgrade() {
                    let key = arg.split('|').next().unwrap_or("");
                    crate::models::renew(&w.global::<U6Data>().get_rows(), |r| r.id == key);
                }
            }
        });
        let h = host.clone();
        d.on_scrolled(move |scroll, vh, vw| h.scrolled(scroll, vh, vw));
        host
    }

    // ---- UI-thread plumbing ----

    fn post(self: &Arc<Self>, f: impl FnOnce(&Arc<Host>, &AppWindow) + Send + 'static) {
        let me = self.clone();
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(w) = me.win.upgrade() {
                f(&me, &w);
            }
        });
    }

    /// Mount `route_id` as part of the instance page (Content: packs, a Horizon instance's mods).
    pub fn embed(
        self: &Arc<Self>,
        route_id: &str,
        query: &std::collections::BTreeMap<String, String>,
    ) {
        self.on_route(route_id, query);
        self.st.lock().unwrap().embedded = true;
    }

    /// The counts on the Content sub-tabs follow what the embedded page shows: (sub-tab, rows).
    fn embedded_counts(&self) -> Vec<(&'static str, usize)> {
        match &self.st.lock().unwrap().page {
            PageCtl::Packs { p, .. } => p.view().map_or(vec![], |v| {
                vec![
                    ("resourcepacks", arr(&v, "resource").len()),
                    ("shaderpacks", arr(&v, "shader").len()),
                ]
            }),
            // a running flow holds the lock: the next draw reports it
            PageCtl::Hz(u8host::Hz::Mods(c)) => c
                .try_lock()
                .ok()
                .and_then(|g| g.mod_count())
                .map_or(vec![], |n| vec![("mods", n)]),
            _ => vec![],
        }
    }

    fn render(self: &Arc<Self>, win: &AppWindow) {
        let embedded = self.st.lock().unwrap().embedded;
        let missing = {
            let mut st = self.st.lock().unwrap();
            let UiState {
                snap,
                scroll,
                w,
                h,
                icons,
                ..
            } = &mut *st;
            let inner;
            let snap: &Snap = if embedded {
                inner = embedded_snap(snap);
                &inner
            } else {
                snap
            };
            let m = u6view::apply(win, snap, *scroll, *w, *h, icons);
            st.last_render_scroll = st.scroll;
            m
        };
        win.global::<U6Data>().set_embedded(embedded);
        if embedded {
            win.set_u6_visible(false);
            let counts = self.embedded_counts();
            crate::pages_u5::with_ctl(|c| c.set_content_counts(&counts));
        }
        for key in missing {
            self.load_picture(key);
        }
    }

    fn set_snap(self: &Arc<Self>, gen: u64, snap: Snap) {
        self.post(move |me, win| {
            {
                let mut st = me.st.lock().unwrap();
                if st.gen != gen {
                    return; // a page we already left
                }
                st.snap = snap;
            }
            me.render(win);
        });
    }

    fn scrolled(self: &Arc<Self>, scroll: f32, vh: f32, vw: f32) {
        if vw < 1.0 || vh < 1.0 {
            return; // not laid out yet
        }
        let again = {
            let mut st = self.st.lock().unwrap();
            let moved = (scroll - st.last_render_scroll).abs() >= SCROLL_STEP
                || (vh - st.h).abs() > 1.0
                || (vw - st.w).abs() > 1.0;
            st.scroll = scroll;
            st.h = vh;
            st.w = vw;
            moved
        };
        if again {
            if let Some(w) = self.win.upgrade() {
                self.render(&w);
            }
        }
    }

    /// Decode a picture off the UI thread into the bounded cache, then draw again.
    fn load_picture(self: &Arc<Self>, key: String) {
        if !self.st.lock().unwrap().loading.insert(key.clone()) {
            return;
        }
        let me = self.clone();
        std::thread::spawn(move || {
            let px = if let Some(id) = key.strip_prefix("pack:") {
                me.pack_picture(id)
            } else {
                // Discover asks for ~40 pictures at once (grid, Trending, Latest); all of them racing one 8 s timeout made
                // the later ones fail and stay blank: at most PIC_SLOTS fetch at a time
                let _slot = PicSlot::take();
                // a failed fetch is cached as "no picture" until eviction: one more try rides out a burst of parallel downloads
                (0..2).find_map(|n| {
                    if n > 0 {
                        std::thread::sleep(std::time::Duration::from_millis(900));
                    }
                    (me.icon_src)(&key).and_then(|p| u6view::decode_file(&p))
                })
            };
            let gen;
            {
                let mut st = me.st.lock().unwrap();
                st.loading.remove(&key);
                gen = st.gen;
                st.icons.cache.put(
                    &key,
                    px.map_or(
                        crate::imgcache::Entry::Failed,
                        crate::imgcache::Entry::Ready,
                    ),
                );
            }
            let _ = gen;
            me.post(|me, w| {
                me.render(w);
                me.dialog_pictures(w);
            });
        });
    }

    fn pack_picture(self: &Arc<Self>, id: &str) -> Option<crate::imgcache::Pixels> {
        let p = match &self.st.lock().unwrap().page {
            PageCtl::Packs { p, .. } => p.clone(),
            _ => return None,
        };
        let view = p.view()?;
        let pack = ["resource", "shader"]
            .iter()
            .find_map(|k| arr(&view, k).iter().find(|x| s(x, "id") == id).cloned())?;
        let url = p.thumbnail(&pack)?;
        let bytes = base64_decode(url.split_once(',')?.1)?;
        u6view::decode_bytes(&bytes)
    }

    // ---- toasts and dialogs (called from any thread) ----

    fn show_toast(
        self: &Arc<Self>,
        kind: ToastKind,
        message: String,
        action: Option<(String, Box<dyn FnOnce() + Send>)>,
    ) {
        self.post(move |me, win| {
            let id = {
                let mut st = me.st.lock().unwrap();
                st.toast_id += 1;
                let id = st.toast_id;
                st.toast = Some((id, None));
                id
            };
            let d = win.global::<U6Data>();
            d.set_toast_kind(
                match kind {
                    ToastKind::Info => "info",
                    ToastKind::Success => "success",
                    ToastKind::Error => "error",
                }
                .into(),
            );
            d.set_toast_message(message.into());
            d.set_toast_action(action.as_ref().map_or("", |a| a.0.as_str()).into());
            d.set_toast_open(true);
            if let Some((_, run)) = action {
                me.st.lock().unwrap().toast = Some((id, Some(run)));
            }
            let me2 = me.clone();
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(TOAST_MS));
                me2.post(move |me, win| {
                    if me
                        .st
                        .lock()
                        .unwrap()
                        .toast
                        .as_ref()
                        .is_some_and(|t| t.0 == id)
                    {
                        me.st.lock().unwrap().toast = None;
                        win.global::<U6Data>().set_toast_open(false);
                    }
                });
            });
        });
    }

    fn show_form(self: &Arc<Self>, form: Box<dyn Form>) {
        self.post(move |me, win| {
            let old = me.st.lock().unwrap().form.replace(form);
            if let Some(mut o) = old {
                o.dismissed(); // replaced without an answer: the asker gets "closed"
            }
            me.refresh_form(win, true);
        });
    }

    fn dialog_pictures(self: &Arc<Self>, win: &AppWindow) {
        let missing = {
            let st = &mut *self.st.lock().unwrap();
            let Some(f) = st.form.as_deref() else { return };
            u6view::dialog_pictures(win, &f.blocks(), &mut st.icons)
        };
        for key in missing {
            self.load_picture(key);
        }
    }

    fn refresh_form(self: &Arc<Self>, win: &AppWindow, blocks: bool) {
        let st = self.st.lock().unwrap();
        match st.form.as_deref() {
            Some(f) => {
                if blocks {
                    u6view::apply_form(win, Some(f));
                } else {
                    // typing must not rebuild the fields: only the buttons (a woken confirm) change
                    u6view::apply_buttons(win, f);
                }
            }
            None => u6view::apply_form(win, None),
        }
        drop(st);
        if blocks {
            self.dialog_pictures(win);
        }
    }

    fn close_form(self: &Arc<Self>, win: &AppWindow) {
        self.st.lock().unwrap().form = None;
        u6view::apply_form(win, None);
    }

    pub fn close_dialog(self: &Arc<Self>) {
        self.post(|me, win| me.close_form(win));
    }

    // ---- events from the window ----

    fn act(self: &Arc<Self>, area: &str, id: &str, arg: &str) {
        let Some(win) = self.win.upgrade() else {
            return;
        };
        match area {
            "dialog" | "dialog.check" | "dialog.text" | "dialog.select" | "dialog.link" => {
                self.dialog_event(&win, area, id, arg)
            }
            "toast" => {
                let run = self.st.lock().unwrap().toast.take().and_then(|t| t.1);
                win.global::<U6Data>().set_toast_open(false);
                if id == "action" {
                    if let Some(r) = run {
                        std::thread::spawn(r);
                    }
                }
            }
            "pick" => self.pick_event(&win, id),
            _ => self.page_event(&win, area, id, arg),
        }
    }

    fn dialog_event(self: &Arc<Self>, win: &AppWindow, area: &str, id: &str, arg: &str) {
        let mut close = false;
        let mut blocks = true;
        {
            let mut st = self.st.lock().unwrap();
            let Some(f) = st.form.as_mut() else { return };
            match area {
                "dialog" if id == "close" => {
                    f.dismissed();
                    close = true;
                }
                "dialog" => close = f.press(id),
                "dialog.check" => f.check(id, arg == "1"),
                "dialog.text" => {
                    f.text(id, arg);
                    blocks = false;
                }
                "dialog.select" => f.select(id.parse().unwrap_or(0)),
                "dialog.link" => f.link(id),
                _ => {}
            }
        }
        if close {
            self.close_form(win);
        } else {
            self.refresh_form(win, blocks);
        }
    }

    fn open_pick(
        self: &Arc<Self>,
        win: &AppWindow,
        which: &str,
        title: String,
        options: Vec<(String, String, bool)>,
    ) {
        self.st.lock().unwrap().pick = Some(Pick {
            which: which.into(),
        });
        let d = win.global::<U6Data>();
        d.set_pick_title(title.into());
        // the install-target rows read "name · loader · Minecraft x": the first part is the title, the rest the second line
        let target = which == "target";
        let menu = which.starts_with("more:") || which == "hzadd";
        let has_sub = target && options.iter().any(|o| o.1.contains(" · "));
        d.set_pick_end(menu);
        d.set_pick_row_h(if has_sub { 52.0 } else { 40.0 });
        d.set_pick_options(slint::ModelRc::new(slint::VecModel::from(
            options
                .into_iter()
                .map(|(id, label, on)| {
                    let (label, sub) = match label.split_once(" · ") {
                        Some((a, b)) if target => (a.to_string(), b.to_string()),
                        _ => (label, String::new()),
                    };
                    let icon = match id.as_str() {
                        "versions" if menu => "layers",
                        "view_online" if menu => "external-link",
                        _ => "",
                    };
                    (id, label, sub, icon, on)
                })
                .map(|(id, label, sub, icon, on)| crate::shell::ui::U6Act {
                    id: id.into(),
                    label: label.into(),
                    icon: icon.into(),
                    kind: if on { "on" } else { "" }.into(),
                    enabled: true,
                    busy: false,
                    progress: -1.0,
                    a11y: sub.into(),
                })
                .collect::<Vec<_>>(),
        )));
        d.set_pick_open(true);
    }

    fn pick_event(self: &Arc<Self>, win: &AppWindow, id: &str) {
        let which = self.st.lock().unwrap().pick.take();
        win.global::<U6Data>().set_pick_open(false);
        let Some(p) = which else { return };
        if id == "close" {
            return;
        }
        let (me, id) = (self.clone(), id.to_string());
        if p.which == "hzadd" {
            std::thread::spawn(move || me.hz_event("toolbar", &id, ""));
            return;
        }
        if let Some(key) = p.which.strip_prefix("more:") {
            let key = key.to_string();
            std::thread::spawn(move || me.card_action(&id, &key));
            return;
        }
        let ctl = self.discover_ctl();
        let Some((d, _)) = ctl else { return };
        {
            let mut g = d.lock().unwrap();
            match p.which.as_str() {
                "target" => g.pick_target(&id),
                "mc" => g.ui.mc = id.clone(),
                "loader" => g.ui.loader = id.clone(),
                "category" => g.ui.category = id.clone(),
                "sources" => g.ui.sources = id.clone(),
                "sort" => g.ui.sort = id.clone(),
                "hz_kind" => g.ui.hz_kind = id.clone(),
                _ => return,
            }
        }
        let new_target = p.which == "target";
        std::thread::spawn(move || {
            if new_target {
                me.reload_categories(); // picking a target can switch tabs
            }
            me.search(true)
        });
    }

    fn discover_ctl(&self) -> Option<(Arc<Mutex<Discover>>, Arc<Mutex<u64>>)> {
        match &self.st.lock().unwrap().page {
            PageCtl::Discover { d, deb } => Some((d.clone(), deb.clone())),
            _ => None,
        }
    }

    fn page_event(self: &Arc<Self>, win: &AppWindow, area: &str, id: &str, arg: &str) {
        let me = self.clone();
        let (area, id, arg) = (area.to_string(), id.to_string(), arg.to_string());
        let kind = {
            let st = self.st.lock().unwrap();
            match &st.page {
                PageCtl::Discover { .. } => 1,
                PageCtl::Packs { .. } => 2,
                PageCtl::Trash { .. } => 3,
                PageCtl::Hz(_) => 4,
                PageCtl::None => 0,
            }
        };
        match kind {
            1 => self.discover_event(win, &area, &id, &arg),
            2 => {
                std::thread::spawn(move || me.packs_event(&area, &id, &arg));
            }
            3 => {
                std::thread::spawn(move || me.trash_event(&area, &id, &arg));
            }
            4 => {
                std::thread::spawn(move || me.hz_event(&area, &id, &arg));
            }
            _ => {}
        }
    }

    // ---- routing ----

    /// The router moved: mount the page for `route_id` (or clear the U6 view).
    pub fn on_route(
        self: &Arc<Self>,
        route_id: &str,
        query: &std::collections::BTreeMap<String, String>,
    ) {
        let mut dropped = false;
        let gen = {
            let mut st = self.st.lock().unwrap();
            st.gen += 1;
            st.embedded = false;
            st.scroll = 0.0;
            st.last_render_scroll = 0.0;
            st.icons.cache.clear(); // leaving a page frees its pictures
            st.loading.clear();
            // Crit's Import page is no modal: leaving the route closes it
            if st.form.as_ref().is_some_and(|f| f.import_page().is_some()) {
                if let Some(mut f) = st.form.take() {
                    f.dismissed();
                }
                dropped = true;
            }
            let old = std::mem::replace(&mut st.page, PageCtl::None);
            match old {
                PageCtl::Discover { d, .. } => {
                    d.lock().unwrap().leave(&mut self.memory.lock().unwrap())
                }
                PageCtl::Packs { p, .. } => p.leave(),
                _ => {}
            }
            st.snap = Snap::default();
            st.gen
        };
        let (me, q) = (self.clone(), query.clone());
        let id = route_id.to_string();
        let empty =
            !["discover", "packs", "trash", "horizon", "horizon-project"].contains(&id.as_str());
        self.post(move |me, win| {
            if dropped {
                u6view::apply_form(win, None);
            }
            win.global::<U6Data>().set_field_text("".into());
            if empty {
                u6view::apply(win, &Snap::default(), 0.0, 0.0, 0.0, &mut Icons::default());
            } else {
                let mut st = me.st.lock().unwrap();
                st.snap = Snap {
                    page: id.clone(),
                    state: "loading".into(),
                    ..Snap::default()
                };
                drop(st);
                me.render(win);
            }
        });
        if empty {
            return;
        }
        let id = route_id.to_string();
        std::thread::spawn(move || match id.as_str() {
            "discover" => me.mount_discover(gen, &q),
            "packs" => me.mount_packs(gen, &q),
            "horizon" => me.mount_horizon(gen, &q),
            "horizon-project" => me.mount_hz_project(gen, &q),
            _ => me.mount_trash(gen, &q),
        });
    }

    fn ui_seam(self: &Arc<Self>) -> Arc<SlintUi> {
        Arc::new(SlintUi { host: self.clone() })
    }

    // ---- Discover ----

    fn mount_discover(self: &Arc<Self>, gen: u64, q: &std::collections::BTreeMap<String, String>) {
        let route = Route {
            instance: q.get("instance").cloned(),
            kind: q.get("kind").cloned(),
            q: q.get("q").cloned(),
            unified: unified(),
        };
        let (saved, cf) = (self.saved_session(), self.curseforge_configured());
        let m = {
            let mut mem = self.memory.lock().unwrap();
            Discover::mount(self.api.as_ref(), &mut mem, &route, saved.as_ref(), cf)
        };
        match m {
            Err(e) => self.set_snap(gen, error_snap("discover", &e)),
            Ok(Mount::Horizon { instance, kind }) => {
                // Horizon has one source of its own (pages/discover/horizon.js)
                self.mount_hz_discover(gen, instance, kind);
            }
            Ok(Mount::Page(d)) => {
                let query = d.ui.query.clone();
                self.post(move |_, win| win.global::<U6Data>().set_field_text(query.into()));
                let d = Arc::new(Mutex::new(*d));
                self.st.lock().unwrap().page = PageCtl::Discover {
                    d,
                    deb: Arc::new(Mutex::new(0)),
                };
                let me = self.clone();
                std::thread::spawn(move || {
                    me.reload_categories();
                });
                self.search(true);
            }
        }
    }

    fn saved_session(&self) -> Option<Value> {
        self.store
            .get()
            .config
            .as_ref()
            .and_then(|c| crate::session::saved_for(c, "/discover").cloned())
    }
    fn curseforge_configured(&self) -> bool {
        self.store
            .get()
            .info
            .as_ref()
            .is_some_and(|i| i["configured"]["curseforge_proxy_url"] == json!(true))
    }

    fn reload_categories(self: &Arc<Self>) {
        let Some((d, _)) = self.discover_ctl() else {
            return;
        };
        if d.lock().unwrap().ui.kind == "horizon" {
            return; // they come with its search answer
        }
        let (tok, kind) = d.lock().unwrap().categories_request();
        let list = self
            .api
            .call("list_content_categories", vec![json!(kind)])
            .ok();
        if d.lock().unwrap().apply_categories(tok, list) {
            self.snapshot_discover();
        }
    }

    fn snapshot_discover(self: &Arc<Self>) {
        let Some((d, _)) = self.discover_ctl() else {
            return;
        };
        let gen = self.st.lock().unwrap().gen;
        let tasks = self.tasks.clone();
        // posted while the controller is locked, so two threads' snapshots reach the UI in the order they were made
        let g = d.lock().unwrap();
        let sn = discover_snap(&g, now(), 0, &|id| tasks.progress(id));
        self.set_snap(gen, sn);
        drop(g);
    }

    /// One search: the token keeps a slow answer from replacing a newer one; the skeleton appears only if it is slow.
    fn search(self: &Arc<Self>, reset: bool) {
        self.search_inner(reset, false);
    }

    fn search_inner(self: &Arc<Self>, reset: bool, manual: bool) {
        let Some((d, _)) = self.discover_ctl() else {
            return;
        };
        let (tok, method, args, inst) = {
            let mut g = d.lock().unwrap();
            let (tok, method, args) = if manual {
                let Some(call) = g.begin_refresh() else {
                    return;
                };
                call
            } else {
                g.begin_call(reset)
            };
            let inst = if reset { g.installed_request() } else { None };
            (tok, method, args, inst)
        };
        {
            let g = d.lock().unwrap();
            (self.remember)(g.remembered());
        }
        if reset {
            // pictures that failed once (a timeout in the first burst) get another try with the new results
            self.st.lock().unwrap().icons.cache.forget_failed();
        }
        self.snapshot_discover();
        if reset {
            let (me, d2) = (self.clone(), d.clone());
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(
                    discover::SKELETON_DELAY_MS,
                ));
                d2.lock().unwrap().show_skeleton(tok);
                me.snapshot_discover();
            });
        }
        let api = self.api.clone();
        let installed = inst.map(|id| {
            let api = api.clone();
            std::thread::spawn(move || api.call("list_installed_content", vec![json!(id)]).ok())
        });
        let res = self.api.call(method, args);
        let list = installed.and_then(|h| h.join().ok().flatten());
        let applied = {
            let mut g = d.lock().unwrap();
            let applied = g.apply(tok, reset, res);
            // A slower request for a previous target must not add its installed badges.
            if applied != Applied::Ignored {
                g.apply_installed(list);
            }
            applied
        };
        if applied != Applied::Ignored {
            self.snapshot_discover();
        }
        if reset {
            self.load_extras(&d);
        }
    }

    /// XMCL's Trending and Latest Minecraft Version rows: two more searches, only under that layout and only when the kind,
    /// source or release changed.
    fn load_extras(self: &Arc<Self>, d: &Arc<Mutex<Discover>>) {
        let (req, flipped) = {
            let mut g = d.lock().unwrap();
            g.xmcl = crate::layout_xmcl::on();
            // the cards are laid out differently under Leather and under Prism
            let style = crate::skin::leather_on() || crate::skin::prism_on();
            let flipped = g.leather != style;
            g.leather = style;
            (g.extras_request(), flipped)
        };
        if flipped {
            self.snapshot_discover();
        }
        let Some((key, trend, latest)) = req else {
            return;
        };
        let api = self.api.clone();
        let t2 = std::thread::spawn(move || api.call("search_content", vec![latest]).ok());
        let trend = self.api.call("search_content", vec![trend]).ok();
        let latest = t2.join().ok().flatten();
        d.lock().unwrap().apply_extras(key, trend, latest);
        self.snapshot_discover();
    }

    fn discover_event(self: &Arc<Self>, win: &AppWindow, area: &str, id: &str, arg: &str) {
        let Some((d, deb)) = self.discover_ctl() else {
            return;
        };
        let me = self.clone();
        match (area, id) {
            ("field", "edit") => {
                d.lock().unwrap().set_query(arg);
                let g = {
                    let mut x = deb.lock().unwrap();
                    *x += 1;
                    *x
                };
                std::thread::spawn(move || {
                    std::thread::sleep(std::time::Duration::from_millis(discover::DEBOUNCE_MS));
                    if *deb.lock().unwrap() == g {
                        me.search(true);
                    }
                });
            }
            ("field", _) => {
                d.lock().unwrap().set_query(arg);
                std::thread::spawn(move || me.search(true));
            }
            ("tab", kind) => {
                d.lock().unwrap().set_kind(kind);
                std::thread::spawn(move || {
                    me.reload_categories();
                    me.search(true);
                });
            }
            // the loader pills of the VortexMC layout
            ("kind", loader) => {
                d.lock().unwrap().set_loader(loader);
                std::thread::spawn(move || {
                    me.reload_categories();
                    me.search(true);
                });
            }
            ("target", _) => {
                let (title, opts) = discover_options(&d.lock().unwrap(), "target");
                self.open_pick(win, "target", title, opts);
            }
            // XMCL's tiles set a filter directly (the same value the picker would): the same value again clears it
            ("set", which) => {
                {
                    let mut g = d.lock().unwrap();
                    if g.ui.kind == "world" && matches!(which, "sources" | "loader") {
                        return;
                    }
                    let v = arg.to_string();
                    let u = &mut g.ui;
                    let flip = |cur: &mut String, v: String, off: &str| {
                        *cur = if *cur == v { off.to_string() } else { v };
                    };
                    match which {
                        "sources" => flip(&mut u.sources, v, "all"),
                        "loader" => flip(&mut u.loader, v, ""),
                        "category" => flip(&mut u.category, v, ""),
                        _ => return,
                    }
                }
                std::thread::spawn(move || me.search(true));
            }
            ("filter", "incompat") => {
                {
                    let mut g = d.lock().unwrap();
                    g.ui.incompat = !g.ui.incompat;
                }
                std::thread::spawn(move || me.search(true));
            }
            ("filter", which) => {
                let (title, opts) = discover_options(&d.lock().unwrap(), which);
                self.open_pick(win, which, title, opts);
            }
            ("chip", key) => {
                d.lock().unwrap().clear_filter(key);
                std::thread::spawn(move || me.search(true));
            }
            ("more", _) => {
                std::thread::spawn(move || me.search(false));
            }
            ("retry", _) => {
                if d.lock().unwrap().worlds_browser_only() {
                    std::thread::spawn(move || me.ui_seam().open_page(discover::WORLDS_PAGE));
                    return;
                }
                std::thread::spawn(move || me.search(true));
            }
            ("card.hover", arg2) => {
                let (key, on) = arg2.split_once('|').unwrap_or((arg2, "0"));
                self.hover(key, on == "1");
            }
            ("card.more", key) => {
                let Some((hit, _, _)) = self.hit_by_key(key) else {
                    return;
                };
                let d = d.lock().unwrap();
                let opts = d
                    .more_menu(&hit)
                    .into_iter()
                    .map(|(id, l)| (id.to_string(), l, false))
                    .collect();
                let title = t_with("discover.more_for", &[("title", s(&hit, "title"))]);
                drop(d);
                self.open_pick(win, &format!("more:{key}"), title, opts);
            }
            (a, key) if a.starts_with("card.") => {
                let action = a["card.".len()..].to_string();
                let key = key.to_string();
                std::thread::spawn(move || me.card_action(&action, &key));
            }
            _ => {}
        }
    }

    /// prefetch.js: resting on a card for 120 ms warms what its versions drawer needs; leaving cancels.
    fn hover(self: &Arc<Self>, key: &str, on: bool) {
        use crate::prefetch;
        let ms = || {
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_millis() as u64)
        };
        let act = if on {
            let spec = {
                let snap = &self.st.lock().unwrap().snap;
                snap.cards
                    .iter()
                    .find(|c| c.key == key)
                    .and_then(|c| prefetch::parse_spec(&c.prefetch))
            };
            let enabled = prefetch::enabled(self.store.get().config.as_ref());
            let target = key
                .bytes()
                .fold(7u64, |h, b| h.wrapping_mul(31).wrapping_add(b as u64));
            let (a, deadline) = {
                let mut p = self.prefetch.lock().unwrap();
                let a = p.enter(ms(), target, spec, enabled);
                (a, p.deadline())
            };
            if deadline.is_some() {
                let me = self.clone();
                std::thread::spawn(move || {
                    std::thread::sleep(std::time::Duration::from_millis(prefetch::DELAY_MS + 5));
                    let a = me.prefetch.lock().unwrap().tick(ms());
                    me.run_prefetch(a);
                });
            }
            a
        } else {
            self.prefetch.lock().unwrap().leave(false)
        };
        self.run_prefetch(act);
    }

    fn run_prefetch(&self, a: Option<crate::prefetch::Action>) {
        use crate::prefetch::Action;
        let (name, spec) = match a {
            Some(Action::Prefetch(s)) => ("prefetch", s),
            Some(Action::Cancel(s)) => ("cancel_prefetch", s),
            _ => return,
        };
        let api = self.api.clone();
        std::thread::spawn(move || {
            let _ = api.call(name, vec![json!(spec.kind), spec.r#ref]); // a refusal (Lite, rate limit) is not an error to show
        });
    }

    fn hit_by_key(&self, key: &str) -> Option<(Value, Value, bool)> {
        let (d, _) = self.discover_ctl()?;
        let g = d.lock().unwrap();
        let hit = g.hits.iter().find(|h| discover::key_of(h) == key)?.clone();
        Some((
            hit,
            g.current().cloned().unwrap_or(Value::Null),
            g.ui.kind == "modpack",
        ))
    }

    fn card_action(self: &Arc<Self>, action: &str, key: &str) {
        let Some((hit, inst, _)) = self.hit_by_key(key) else {
            return;
        };
        let ui: Arc<dyn Ui> = self.ui_seam();
        let (d, _) = self.discover_ctl().unwrap();
        match action {
            "install" | "versions" | "open" if s(&hit, "kind") == "world" => {
                ui.open_page(s(&hit, "page"));
            }
            "install" => {
                let click = d.lock().unwrap().click_install(&hit);
                if d.lock().unwrap().unified {
                    self.install_unified(&hit, ui);
                    return;
                }
                if click == InstallClick::PickTarget {
                    self.post(|me, win| {
                        if let Some((d, _)) = me.discover_ctl() {
                            let (t, o) = discover_options(&d.lock().unwrap(), "target");
                            me.open_pick(win, "target", t, o);
                        }
                    });
                    return;
                }
                self.run_install(&hit, &inst, "", None, ui);
            }
            "open" if s(&hit, "source") == "horizon" => self.card_action("details", key),
            "versions" | "open" => self.versions_dialog(&hit, &inst, ui),
            "view_online" | "open_page" => ui.open_page(s(&hit, "page")),
            "details" => {
                let browse = d.lock().unwrap().browse().cloned();
                if let Some(i) = browse {
                    (self.go)(
                        &crate::pages::hz::discover::Page::new(i, "").details_hash(s(&hit, "id")),
                    );
                }
            }
            _ => {}
        }
    }

    /// Install on the VortexMC layout: ask which instance when none is chosen, refuse what cannot go there, and say
    /// where to rebuild after a Horizon mod.
    fn install_unified(self: &Arc<Self>, hit: &Value, ui: Arc<dyn Ui>) {
        use crate::pages::{hz::project, install};
        let Some((d, _)) = self.discover_ctl() else {
            return;
        };
        let (current, targets) = {
            let g = d.lock().unwrap();
            (g.current().cloned(), g.targets.clone())
        };
        let from_horizon = s(hit, "source") == "horizon";
        if s(hit, "kind") == "modpack" && !from_horizon {
            // it makes its own instance
            return self.run_install(hit, &Value::Null, "", None, ui);
        }
        let Some(inst) = current.or_else(|| install::choose_instance(ui.as_ref(), hit, &targets))
        else {
            return;
        };
        let Some(anyway) = install::guard(ui.as_ref(), &inst, hit) else {
            return;
        };
        if !from_horizon {
            return self.run_install(hit, &inst, "", Some(anyway), ui);
        }
        d.lock().unwrap().begin_install(hit);
        self.snapshot_discover();
        let added = project::install_project(
            self.api.as_ref(),
            ui.as_ref(),
            self.tasks.as_ref(),
            &inst,
            hit,
        );
        d.lock().unwrap().end_install(hit);
        if added {
            self.search(true); // the Installed badges
            project::rebuild_alert(ui.as_ref(), &inst, hit);
        } else {
            self.snapshot_discover();
        }
    }

    fn run_install(
        self: &Arc<Self>,
        hit: &Value,
        inst: &Value,
        version: &str,
        anyway: Option<bool>,
        ui: Arc<dyn Ui>,
    ) {
        let Some((d, _)) = self.discover_ctl() else {
            return;
        };
        d.lock().unwrap().begin_install(hit);
        self.snapshot_discover();
        let me = self.clone();
        let (dd, hh) = (d.clone(), hit.clone());
        let on_task = move |id: &str| {
            dd.lock().unwrap().tracking(&hh, id);
            me.snapshot_discover();
        };
        let ok = if s(hit, "kind") == "modpack" {
            crate::pages::modpacks::install_from_site(
                self.api.as_ref(),
                ui.as_ref(),
                self.tasks.as_ref(),
                hit,
                version,
                &on_task,
            )
        } else {
            crate::pages::install::install_flow_with(
                self.api.as_ref(),
                ui.as_ref(),
                self.tasks.as_ref(),
                inst,
                hit,
                version,
                anyway,
                &on_task,
            )
        };
        let _ = ok;
        if s(hit, "kind") != "modpack" {
            let id = d.lock().unwrap().installed_request();
            let list = id.and_then(|id| {
                self.api
                    .call("list_installed_content", vec![json!(id)])
                    .ok()
            });
            d.lock().unwrap().apply_installed(list);
        }
        d.lock().unwrap().end_install(hit);
        self.snapshot_discover();
    }

    fn versions_dialog(self: &Arc<Self>, hit: &Value, inst: &Value, ui: Arc<dyn Ui>) {
        use crate::pages::install::{blocked_reason, load_versions, version_row, RowCtx, Versions};
        let (pack, mc, loader, can) = {
            let (d, _) = self.discover_ctl().unwrap();
            let g = d.lock().unwrap();
            let pack = s(hit, "kind") == "modpack";
            // the unified page judges builds against the instance, whatever the filters say
            let (mc, loader) = match g.current().filter(|_| g.unified) {
                Some(i) => (s(i, "mc_version").to_string(), s(i, "loader").to_string()),
                None => (g.ui.mc.clone(), g.ui.loader.clone()),
            };
            (
                pack,
                if pack { String::new() } else { mc },
                if pack { String::new() } else { loader },
                pack || g.can_install(hit),
            )
        };
        let target = if pack {
            crate::i18n::t("discover.a_new_instance")
        } else if inst.is_null() {
            String::new()
        } else {
            format!(
                "{} ({})",
                s(inst, "name"),
                crate::kit::play::instance_label(&crate::kit::play::Inst::from_value(inst))
            )
        };
        let _ = blocked_reason;
        match load_versions(self.api.as_ref(), hit, &mc, &loader) {
            Versions::Failed(e) => ui.toast(ToastKind::Error, &e.message),
            Versions::Empty { title, body } => {
                ui.ask(Ask {
                    title: crate::i18n::t_with(
                        "discover_versions.title_versions",
                        &[("title", s(hit, "title"))],
                    ),
                    blocks: vec![Block::Text {
                        text: format!("{title}. {body}"),
                        dim: true,
                        warn: false,
                    }],
                    buttons: vec![],
                    has_confirm: false,
                });
            }
            Versions::Ready(list) => {
                let ctx = RowCtx {
                    can_install: can,
                    target: &target,
                    action: &crate::i18n::t("common.install"),
                    current: "",
                    offset: 0,
                };
                let rows: Vec<_> = list.iter().map(|v| version_row(v, &ctx)).collect();
                let (tx, rx) = channel();
                let form = VersionsForm {
                    title: crate::i18n::t_with(
                        "discover_versions.title_versions",
                        &[("title", s(hit, "title"))],
                    ),
                    rows,
                    tx: Some(tx),
                    target,
                };
                self.show_form(Box::new(form));
                if let Ok(Some(id)) = rx.recv() {
                    self.close_dialog();
                    self.run_install(hit, inst, &id, None, ui);
                }
            }
        }
    }

    // ---- Packs ----

    fn mount_packs(self: &Arc<Self>, gen: u64, q: &std::collections::BTreeMap<String, String>) {
        let ui: Arc<dyn Ui> = self.ui_seam();
        match Packs::mount(
            self.api.clone(),
            ui,
            self.tasks.clone(),
            q.get("id").map_or("", String::as_str),
            q.get("tab").map(String::as_str),
        ) {
            Mounted::NotFound { title, body } => {
                let mut sn = Snap {
                    page: "packs".into(),
                    state: "error".into(),
                    state_icon: "box".into(),
                    state_title: title,
                    state_body: body,
                    ..Snap::default()
                };
                sn.state_retry = String::new();
                self.set_snap(gen, sn);
            }
            Mounted::Page(p) => {
                self.st.lock().unwrap().page = PageCtl::Packs {
                    p: p.clone(),
                    filter: Arc::new(Mutex::new(String::new())),
                };
                self.refresh_packs(true);
            }
        }
    }

    fn refresh_packs(self: &Arc<Self>, load: bool) {
        self.refresh_packs_inner(load, true);
    }

    fn refresh_packs_inner(self: &Arc<Self>, load: bool, offer_shader: bool) {
        let (p, f) = match &self.st.lock().unwrap().page {
            PageCtl::Packs { p, filter } => (p.clone(), filter.clone()),
            _ => return,
        };
        let gen = self.st.lock().unwrap().gen;
        if load {
            if let Err(e) = p.load() {
                self.set_snap(gen, error_snap("packs", &e));
                return;
            }
        }
        if offer_shader && p.tab() == Tab::Shader {
            p.ensure_offer();
        }
        let sn = packs_snap(&p, &f.lock().unwrap(), true);
        self.set_snap(gen, sn);
    }

    fn packs_event(self: &Arc<Self>, area: &str, id: &str, arg: &str) {
        let (p, filter) = match &self.st.lock().unwrap().page {
            PageCtl::Packs { p, filter } => (p.clone(), filter.clone()),
            _ => return,
        };
        let pack = |id: &str| {
            let v = p.view()?;
            ["resource", "shader"]
                .iter()
                .find_map(|k| arr(&v, k).iter().find(|x| s(x, "id") == id).cloned())
        };
        match (area, id) {
            ("tab", t) => {
                p.set_tab(if t == "shader" {
                    Tab::Shader
                } else {
                    Tab::Resource
                });
                (self.go)(&format!(
                    "#/packs?id={}&tab={}",
                    discover::enc(s(&p.0.instance, "id")),
                    t
                ));
            }
            ("nav", "back") => (self.go)(&format!(
                "#/instance?id={}",
                discover::enc(s(&p.0.instance, "id"))
            )),
            ("field", "edit") | ("field", "commit") if p.tab() == Tab::Resource => {
                *filter.lock().unwrap() = arg.to_string();
            }
            ("field", "commit") => {
                if p.save_preset_named(arg) {
                    self.post(|_, w| w.global::<U6Data>().set_field_text("".into()));
                }
            }
            ("toolbar", "add_file") => p.add_file(),
            ("toolbar", "update_all") => p.update_all(),
            ("toolbar", "browse") => (self.go)(&format!(
                "#/discover?instance={}&kind={}",
                discover::enc(s(&p.0.instance, "id")),
                p.tab().kind()
            )),
            ("toolbar", "undo_last") => {
                if let Some(l) = p.view().and_then(|v| arr(&v, "history").first().cloned()) {
                    p.undo(s(&l, "id"));
                }
            }
            ("toolbar", "open_instance") => (self.go)(&format!(
                "#/instance?id={}",
                discover::enc(s(&p.0.instance, "id"))
            )),
            ("toolbar", "open_optifine") => {
                let url = p
                    .ensure_offer()
                    .map(|o| s(&o, "optifine_url").to_string())
                    .unwrap_or_default();
                self.ui_seam().open_page(&url);
            }
            ("toolbar", "install_engine") => p.install_engine(),
            ("row.toggle", rid) => {
                let (pid, on) = rid.split_once('|').unwrap_or((rid, "0"));
                p.toggle(pid, on == "1");
            }
            (a, rid) if a.starts_with("row.") => {
                let kind = &a[4..];
                match kind {
                    "remove" => {
                        if let Some(x) = pack(rid) {
                            p.remove(&x)
                        }
                    }
                    "update" => {
                        if let Some(x) = pack(rid) {
                            p.update(&x)
                        }
                    }
                    "up" | "down" => {
                        if let Some(v) = p.view() {
                            let on: Vec<&Value> = arr(&v, "resource")
                                .iter()
                                .filter(|x| x["enabled"] == json!(true))
                                .collect();
                            if let Some(i) = on.iter().position(|x| s(x, "id") == rid) {
                                let to = if kind == "up" {
                                    i as isize - 1
                                } else {
                                    i as isize + 1
                                };
                                if let Some((ids, title, pos)) = p.move_order(rid, to) {
                                    p.reorder(&ids, &title, pos);
                                }
                            }
                        }
                    }
                    "use" => p.set_active(rid),
                    "off" => p.set_active(""),
                    "apply" | "delete_preset" => {
                        if let Some(pre) = p.view().and_then(|v| {
                            arr(&v, "presets")
                                .iter()
                                .find(|x| s(x, "id") == rid)
                                .cloned()
                        }) {
                            if kind == "apply" {
                                p.preset_apply(&pre)
                            } else {
                                p.preset_remove(&pre)
                            }
                        }
                    }
                    "restore_preset" => p.preset_restore(),
                    "versions" => self.pack_versions(&p, rid),
                    _ => {}
                }
            }
            ("retry", _) => {}
            _ => return,
        }
        self.refresh_packs(area == "retry" || matches!(area, "tab"));
    }

    fn pack_versions(self: &Arc<Self>, p: &Packs, id: &str) {
        use crate::pages::install::{load_versions, version_row, RowCtx, Versions};
        let Some(v) = p.view() else { return };
        let Some(pk) = ["resource", "shader"]
            .iter()
            .find_map(|k| arr(&v, k).iter().find(|x| s(x, "id") == id).cloned())
        else {
            return;
        };
        let kind = if p.tab() == Tab::Shader {
            "shader"
        } else {
            "resourcepack"
        };
        let hit = json!({"title": s(&pk, "title"), "source": s(&pk, "source"), "id": s(&pk, "project_id"), "kind": kind});
        let ui = self.ui_seam();
        match load_versions(
            self.api.as_ref(),
            &hit,
            s(&v, "mc_version"),
            s(&v, "loader"),
        ) {
            Versions::Failed(e) => ui.toast(ToastKind::Error, &e.message),
            Versions::Empty { title, body } => {
                ui.ask(Ask {
                    title: crate::i18n::t_with(
                        "discover_versions.title_versions",
                        &[("title", s(&hit, "title"))],
                    ),
                    blocks: vec![Block::Text {
                        text: format!("{title}. {body}"),
                        dim: true,
                        warn: false,
                    }],
                    buttons: vec![],
                    has_confirm: false,
                });
            }
            Versions::Ready(list) => {
                let target = s(&p.0.instance, "name").to_string();
                let ctx = RowCtx {
                    can_install: true,
                    target: &target,
                    action: &crate::i18n::t("common.switch"),
                    current: s(&pk, "version_id"),
                    offset: 0,
                };
                let rows: Vec<_> = list.iter().map(|x| version_row(x, &ctx)).collect();
                let (tx, rx) = channel();
                self.show_form(Box::new(VersionsForm {
                    title: crate::i18n::t_with(
                        "discover_versions.title_versions",
                        &[("title", s(&hit, "title"))],
                    ),
                    rows,
                    tx: Some(tx),
                    target,
                }));
                if let Ok(Some(vid)) = rx.recv() {
                    self.close_dialog();
                    if let Some(ver) = list.iter().find(|x| s(x, "id") == vid) {
                        p.switch_version(&pk, ver);
                    }
                }
            }
        }
    }

    /// Files dropped on the window while Packs is open.
    pub fn drop_files(self: &Arc<Self>, files: Vec<PathBuf>) {
        let p = match &self.st.lock().unwrap().page {
            PageCtl::Packs { p, .. } => p.clone(),
            _ => return,
        };
        let me = self.clone();
        std::thread::spawn(move || {
            let list: Vec<DroppedFile> = files
                .into_iter()
                .map(|f| DroppedFile {
                    name: f
                        .file_name()
                        .map_or(String::new(), |n| n.to_string_lossy().into()),
                    size: std::fs::metadata(&f).map_or(0, |m| m.len()),
                    read: Box::new(move || std::fs::read(&f).map_err(|e| e.to_string())),
                })
                .collect();
            p.take_files(list);
            me.refresh_packs(true);
        });
    }

    // ---- Trash ----

    fn mount_trash(self: &Arc<Self>, gen: u64, q: &std::collections::BTreeMap<String, String>) {
        let tab = trash::tab_from(q.get("tab").map(String::as_str)).to_string();
        let items = Arc::new(Mutex::new(ItemsPanel::default()));
        let worlds = Arc::new(Mutex::new(WorldsPanel::default()));
        self.st.lock().unwrap().page = PageCtl::Trash {
            tab: Arc::new(Mutex::new(tab)),
            items,
            worlds,
        };
        self.refresh_trash(gen, true);
    }

    fn trash_ctl(
        &self,
    ) -> Option<(
        Arc<Mutex<String>>,
        Arc<Mutex<ItemsPanel>>,
        Arc<Mutex<WorldsPanel>>,
    )> {
        match &self.st.lock().unwrap().page {
            PageCtl::Trash { tab, items, worlds } => {
                Some((tab.clone(), items.clone(), worlds.clone()))
            }
            _ => None,
        }
    }

    fn refresh_trash(self: &Arc<Self>, gen: u64, load: bool) {
        let Some((tab, items, worlds)) = self.trash_ctl() else {
            return;
        };
        let tabname = tab.lock().unwrap().clone();
        let ui = self.ui_seam();
        if load {
            let r = if tabname == "items" {
                items.lock().unwrap().load(self.api.as_ref())
            } else {
                worlds.lock().unwrap().load(self.api.as_ref())
            };
            if let Err(e) = r {
                self.set_snap(gen, error_snap("trash", &e));
                return;
            }
        }
        let _ = ui;
        let sn = trash_snap(
            &tabname,
            &mut items.lock().unwrap(),
            &worlds.lock().unwrap(),
            now(),
            0,
        );
        self.set_snap(gen, sn);
    }

    fn trash_event(self: &Arc<Self>, area: &str, id: &str, arg: &str) {
        let Some((tab, items, worlds)) = self.trash_ctl() else {
            return;
        };
        let gen = self.st.lock().unwrap().gen;
        let ui = self.ui_seam();
        let api = self.api.clone();
        let cur = tab.lock().unwrap().clone();
        let mut load = false;
        match (area, id) {
            ("tab", t) => {
                *tab.lock().unwrap() = t.to_string();
                (self.go)(&trash::tab_hash(t));
                load = true;
            }
            ("toolbar", "settings") => (self.go)("#/settings?section=storage"),
            ("toolbar", "empty") if cur == "items" => {
                items.lock().unwrap().empty_all(api.as_ref(), ui.as_ref())
            }
            ("toolbar", "empty") => worlds.lock().unwrap().empty_all(api.as_ref(), ui.as_ref()),
            ("toolbar", "free_up") => worlds.lock().unwrap().free_up(api.as_ref(), ui.as_ref()),
            ("kind", k) => items.lock().unwrap().kind = k.to_string(),
            ("field", _) => items.lock().unwrap().set_query(arg),
            ("selection", "restore_selected") => worlds
                .lock()
                .unwrap()
                .restore_selected(api.as_ref(), ui.as_ref()),
            ("selection", "purge_selected") => worlds
                .lock()
                .unwrap()
                .purge_selected(api.as_ref(), ui.as_ref()),
            ("selection", "clear_selection") => worlds.lock().unwrap().clear_selection(),
            ("row.select", rid) => {
                let (wid, on) = rid.split_once('|').unwrap_or((rid, "0"));
                worlds.lock().unwrap().pick(wid, on == "1");
            }
            ("row.restore", rid) => {
                if cur == "items" {
                    let it =
                        items.lock().unwrap().data.as_ref().and_then(|d| {
                            arr(d, "items").iter().find(|x| s(x, "id") == rid).cloned()
                        });
                    if let Some(it) = it {
                        items
                            .lock()
                            .unwrap()
                            .restore(api.as_ref(), ui.as_ref(), &it);
                    }
                } else {
                    let it =
                        worlds.lock().unwrap().data.as_ref().and_then(|d| {
                            arr(d, "items").iter().find(|x| s(x, "id") == rid).cloned()
                        });
                    if let Some(it) = it {
                        worlds
                            .lock()
                            .unwrap()
                            .restore(api.as_ref(), ui.as_ref(), &it);
                    }
                }
            }
            ("row.purge", rid) => {
                if cur == "items" {
                    let it =
                        items.lock().unwrap().data.as_ref().and_then(|d| {
                            arr(d, "items").iter().find(|x| s(x, "id") == rid).cloned()
                        });
                    if let Some(it) = it {
                        items.lock().unwrap().purge(api.as_ref(), ui.as_ref(), &it);
                    }
                } else {
                    let it =
                        worlds.lock().unwrap().data.as_ref().and_then(|d| {
                            arr(d, "items").iter().find(|x| s(x, "id") == rid).cloned()
                        });
                    if let Some(it) = it {
                        worlds
                            .lock()
                            .unwrap()
                            .purge(api.as_ref(), ui.as_ref(), &[it]);
                    }
                }
            }
            ("retry", _) => load = true,
            _ => return,
        }
        self.refresh_trash(gen, load);
    }

    /// The `trash` / `world_trash` events: the lists reload.
    pub fn trash_changed(self: &Arc<Self>) {
        if self.trash_ctl().is_some() {
            let (me, gen) = (self.clone(), self.st.lock().unwrap().gen);
            std::thread::spawn(move || me.refresh_trash(gen, true));
        }
    }

    // ---- the transfer sheet (Worlds tab, trash): copy or move worlds to other instances ----

    pub fn open_transfer(
        self: &Arc<Self>,
        instance: Value,
        worlds: Vec<Value>,
        selected: Vec<String>,
        targets: Vec<String>,
        mode: crate::pages::transfer::Mode,
    ) {
        use crate::pages::dialogs::{transfer_result_blocks, TransferCmd, TransferForm};
        let me = self.clone();
        std::thread::spawn(move || {
            let ui: Arc<dyn Ui> = me.ui_seam();
            let api_arc = me.api.clone();
            let tasks = me.tasks.clone();
            let Some(t0) = crate::pages::transfer::Transfer::open(
                api_arc.as_ref(),
                ui.as_ref(),
                &instance,
                &worlds,
                &selected,
                &targets,
                mode,
            ) else {
                return;
            };
            let t_ = Arc::new(Mutex::new(t0));
            let (tx, rx) = channel();
            let form = TransferForm::new(t_.clone(), tx);
            let (result, running) = (form.result.clone(), form.running.clone());
            me.show_form(Box::new(form));
            let gen = Arc::new(std::sync::atomic::AtomicU64::new(0));
            let cur_task: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));
            let refresh = |me: &Arc<Host>| me.post(|me, win| me.refresh_form(win, true));
            let replan = |t_: &Arc<Mutex<crate::pages::transfer::Transfer>>,
                          me: &Arc<Host>,
                          gen: &Arc<std::sync::atomic::AtomicU64>| {
                let g = gen.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
                let (t_, me, gen, api) = (t_.clone(), me.clone(), gen.clone(), me.api.clone());
                std::thread::spawn(move || {
                    std::thread::sleep(std::time::Duration::from_millis(
                        crate::pages::transfer::PLAN_DELAY_MS,
                    ));
                    if gen.load(std::sync::atomic::Ordering::SeqCst) != g {
                        return;
                    }
                    let Some((tok, args)) = t_.lock().unwrap().plan_request() else {
                        return;
                    };
                    let res = api.call("plan_world_transfer", args);
                    let err = t_.lock().unwrap().apply_plan(tok, res);
                    if let Some(m) = err {
                        me.show_toast(ToastKind::Error, m, None);
                    }
                    me.post(|me, win| me.refresh_form(win, true));
                });
            };
            replan(&t_, &me, &gen);
            while let Ok(cmd) = rx.recv() {
                match cmd {
                    TransferCmd::Replan => replan(&t_, &me, &gen),
                    TransferCmd::Start => {
                        let Some(args) = t_.lock().unwrap().begin_run() else {
                            continue;
                        };
                        *running.lock().unwrap() = Some(s(&instance, "name").to_string());
                        refresh(&me);
                        let started = api_arc.call("start_world_transfer", args);
                        let outcome = match started {
                            Err(e) => {
                                t_.lock().unwrap().failed_start(ui.as_ref(), &e);
                                *running.lock().unwrap() = None;
                                refresh(&me);
                                replan(&t_, &me, &gen);
                                continue;
                            }
                            Ok(task) => {
                                *cur_task.lock().unwrap() = Some(s(&task, "id").to_string());
                                // the Stop button is served by the loop below while this waits: wait on a helper thread
                                let (tk, id) = (tasks.clone(), s(&task, "id").to_string());
                                let (wtx, wrx) = channel();
                                std::thread::spawn(move || {
                                    let _ = wtx.send(tk.wait(&id));
                                });
                                let w = loop {
                                    if let Ok(w) =
                                        wrx.recv_timeout(std::time::Duration::from_millis(100))
                                    {
                                        break w;
                                    }
                                    while let Ok(c) = rx.try_recv() {
                                        if c == TransferCmd::Cancel {
                                            if let Some(id) = cur_task.lock().unwrap().clone() {
                                                crate::pages::import::cancel(api_arc.as_ref(), &id);
                                            }
                                        }
                                    }
                                };
                                t_.lock().unwrap().finish_run(w, &ui, &api_arc, &tasks)
                            }
                        };
                        *running.lock().unwrap() = None;
                        *result.lock().unwrap() = Some(transfer_result_blocks(&outcome));
                        refresh(&me);
                    }
                    TransferCmd::Cancel => {}
                    TransferCmd::Undo(id) => crate::pages::transfer::undo_transfer(
                        api_arc.as_ref(),
                        ui.as_ref(),
                        tasks.as_ref(),
                        &id,
                        &|| {},
                    ),
                    TransferCmd::Close => break,
                }
            }
            me.close_dialog();
        });
    }

    // ---- the import wizard ----

    /// "Import modpack" / "Import instance .zip": pick the file, then the same review and install as the wizard's.
    pub fn import_file(self: &Arc<Self>, modpack: bool) {
        let (api, ui, tasks) = (self.api.clone(), self.ui_seam(), self.tasks.clone());
        std::thread::spawn(move || {
            if modpack {
                crate::pages::modpacks::import_from_file(api.as_ref(), ui.as_ref(), tasks.as_ref());
            } else {
                crate::pages::modpacks::import_instance_zip(
                    api.as_ref(),
                    ui.as_ref(),
                    tasks.as_ref(),
                );
            }
        });
    }

    /// Instances > Import, or a layout's Import page that picked a source already.
    pub fn open_import(self: &Arc<Self>, source: Option<Value>) {
        let me = self.clone();
        std::thread::spawn(move || {
            let ui: Arc<dyn Ui> = me.ui_seam();
            let w = Arc::new(Mutex::new(Wizard::new(source.clone())));
            let (tx, rx) = channel();
            me.show_form(Box::new(WizardForm::new(w.clone(), tx)));
            let api = me.api.clone();
            let refresh = |me: &Arc<Host>| me.post(|me, win| me.refresh_form(win, true));
            match source {
                Some(src) => {
                    w.lock()
                        .unwrap()
                        .preview(api.as_ref(), s(&src, "id"), s(&src, "name"))
                }
                None => w.lock().unwrap().load(api.as_ref()),
            }
            refresh(&me);
            while let Ok(cmd) = rx.recv() {
                match cmd {
                    WizardCmd::Pick(id) => {
                        let name = w
                            .lock()
                            .unwrap()
                            .sources
                            .iter()
                            .find(|x| s(x, "id") == id)
                            .map_or(String::new(), |x| s(x, "name").to_string());
                        w.lock().unwrap().preview(api.as_ref(), &id, &name);
                    }
                    WizardCmd::PickFolder => w.lock().unwrap().pick_folder(api.as_ref()),
                    WizardCmd::FromZip => {
                        w.lock().unwrap().close(api.as_ref());
                        let (api2, ui2, tasks) = (me.api.clone(), ui.clone(), me.tasks.clone());
                        std::thread::spawn(move || {
                            crate::pages::modpacks::import_instance_zip(
                                api2.as_ref(),
                                ui2.as_ref(),
                                tasks.as_ref(),
                            )
                        });
                        break;
                    }
                    WizardCmd::FromPack => {
                        w.lock().unwrap().close(api.as_ref());
                        let (api2, ui2, tasks) = (me.api.clone(), ui.clone(), me.tasks.clone());
                        std::thread::spawn(move || {
                            crate::pages::modpacks::import_from_file(
                                api2.as_ref(),
                                ui2.as_ref(),
                                tasks.as_ref(),
                            )
                        });
                        break;
                    }
                    WizardCmd::Continue => w.lock().unwrap().to_review(),
                    WizardCmd::Back => {
                        let on_review = matches!(
                            w.lock().unwrap().screen,
                            crate::pages::import::Screen::Review
                        );
                        if on_review {
                            w.lock().unwrap().back_to_preview(api.as_ref());
                        } else {
                            let mut g = w.lock().unwrap();
                            g.draw_sources();
                        }
                    }
                    WizardCmd::TryAgain => w.lock().unwrap().load(api.as_ref()),
                    WizardCmd::Install => {
                        let task = w.lock().unwrap().install(api.as_ref());
                        refresh(&me);
                        if let Some(t) = task {
                            let waited = me.tasks.wait(&t);
                            w.lock().unwrap().finished(
                                &waited.state,
                                waited.error.as_deref(),
                                waited.result.as_ref(),
                            );
                        }
                    }
                    WizardCmd::Cancel => {
                        let task = match &w.lock().unwrap().screen {
                            crate::pages::import::Screen::Progress { task, .. } => {
                                Some(task.clone())
                            }
                            _ => None,
                        };
                        if let Some(t) = task {
                            crate::pages::import::cancel(api.as_ref(), &t);
                        }
                    }
                    WizardCmd::Done => break,
                }
                refresh(&me);
            }
            let instance = w.lock().unwrap().close(api.as_ref());
            me.close_dialog();
            if let Some(i) = instance {
                (me.go)(&format!("#/instance?id={}", discover::enc(s(&i, "id"))));
            }
        });
    }
}

/// The VortexMC layout is on screen: Prism, XMCL, Crit and Leather keep their own Discover behaviour.
pub(crate) fn unified() -> bool {
    !(crate::skin::prism_on()
        || crate::skin::leather_on()
        || crate::layout_xmcl::on()
        || crate::layout_crit::on())
}

fn error_snap(page: &str, e: &ApiError) -> Snap {
    Snap {
        page: page.into(),
        state: "error".into(),
        state_icon: "triangle-alert".into(),
        state_title: crate::i18n::t("states.something_went_wrong"),
        state_body: e.message.clone(),
        state_retry: crate::i18n::t("common.try_again"),
        ..Snap::default()
    }
}

// ---- the Ui seam ----

pub struct SlintUi {
    host: SharedHost,
}

impl Ui for SlintUi {
    fn toast(&self, kind: ToastKind, message: &str) {
        self.host.show_toast(kind, message.into(), None);
    }
    fn toast_action(
        &self,
        kind: ToastKind,
        message: &str,
        label: &str,
        run: Box<dyn FnOnce() + Send>,
    ) {
        self.host
            .show_toast(kind, message.into(), Some((label.into(), run)));
    }
    fn ask(&self, ask: Ask) -> Reply {
        let (tx, rx) = channel();
        self.host.show_form(Box::new(AskForm::new(ask, tx)));
        let r = rx.recv().unwrap_or_default();
        self.host.close_dialog();
        r
    }
    fn review(&self, review: &Value) -> Option<Value> {
        let (tx, rx) = channel();
        self.host.show_form(Box::new(ReviewDialog::new(review, tx)));
        let r = rx.recv().ok().flatten();
        self.host.close_dialog();
        r
    }
    fn navigate(&self, hash: &str) {
        (self.host.go)(hash);
    }
    fn open_page(&self, url: &str) {
        match self.host.api.call("open_content_page", vec![json!(url)]) {
            Ok(_) => {}
            Err(e) => match crate::kit::dialog::external_plan(&e) {
                crate::kit::dialog::External::Toast(m) => self.toast(ToastKind::Error, &m),
                crate::kit::dialog::External::Confirm(c) => {
                    if confirm(self, &c.title, &c.body, &c.confirm, false) {
                        if let Err(e) = self
                            .host
                            .api
                            .call("open_content_page", vec![json!(url), json!(true)])
                        {
                            self.toast(ToastKind::Error, &e.message);
                        }
                    }
                }
            },
        }
    }
}

/// The versions drawer as a form: a row per build, the Install button wakes only for a build that fits.
struct VersionsForm {
    title: String,
    rows: Vec<crate::pages::install::VersionRow>,
    tx: Option<std::sync::mpsc::Sender<Option<String>>>,
    target: String,
}

impl Form for VersionsForm {
    fn title(&self) -> String {
        self.title.clone()
    }
    fn shape(&self) -> &'static str {
        "wide"
    }
    fn blocks(&self) -> Vec<crate::pages::dialogs::Blk> {
        use crate::pages::dialogs::Blk;
        let mut out = vec![];
        if !self.target.is_empty() {
            out.push(Blk::new(
                "dim",
                "",
                &crate::i18n::t_with("discover_versions.for_target", &[("target", &self.target)]),
            ));
        }
        let (beta, alpha) = (
            crate::i18n::t("discover_versions.beta"),
            crate::i18n::t("discover_versions.alpha"),
        );
        for r in &self.rows {
            let installable = r.downloadable && r.disabled.is_empty();
            // what the row says under its facts: the check that runs on install, or why it cannot be installed
            let note = if installable {
                match &r.hash {
                    Some(
                        crate::pages::install::Hash::Checked { label, .. }
                        | crate::pages::install::Hash::Missing { label, .. },
                    ) => format!(
                        "{} · {label}",
                        crate::i18n::t("discover_versions.filter_fits")
                    ),
                    None => crate::i18n::t("discover_versions.filter_fits"),
                }
            } else if !r.downloadable {
                crate::i18n::t("discover_versions.manual_download")
            } else {
                r.disabled.clone()
            };
            let kind = if r.channel.is_empty() {
                0.0
            } else if r.channel == beta {
                1.0
            } else if r.channel == alpha {
                2.0
            } else {
                1.0
            };
            let mut b = Blk::new("version", &r.title, &r.sub)
                .id(&r.id)
                .note(&note, &r.action)
                .checked(installable);
            b.initial = r.channel.clone();
            b.value = kind;
            b.enabled = installable;
            out.push(b);
        }
        out
    }
    fn buttons(&self) -> Vec<crate::pages::dialogs::Act> {
        vec![crate::pages::dialogs::Act::new(
            "close",
            crate::i18n::t("common.close"),
            "",
            true,
        )]
    }
    fn link(&mut self, id: &str) {
        if let Some(tx) = self.tx.take() {
            let _ = tx.send(Some(id.into()));
        }
    }
    fn press(&mut self, _id: &str) -> bool {
        self.dismissed();
        true
    }
    fn dismissed(&mut self) {
        if let Some(tx) = self.tx.take() {
            let _ = tx.send(None);
        }
    }
}

thread_local! {
    static HOST: std::cell::RefCell<Option<SharedHost>> = const { std::cell::RefCell::new(None) };
}

/// The router moved (called from `Shell::navigated`).
pub fn route_changed(route_id: &str, query: &std::collections::BTreeMap<String, String>) {
    if let Some(h) = HOST.with(|h| h.borrow().clone()) {
        h.on_route(route_id, query);
    }
}

/// Retry this controller in place. In particular, Discover keeps its live filters and query.
pub(crate) fn refresh_page() {
    let Some(h) = HOST.with(|h| h.borrow().clone()) else {
        return;
    };
    let (gen, kind) = {
        let mut st = h.st.lock().unwrap();
        let kind = match st.page {
            PageCtl::Discover { .. } => 0,
            PageCtl::Packs { .. } => 1,
            PageCtl::Trash { .. } => 2,
            PageCtl::Hz(_) => 3,
            PageCtl::None => return,
        };
        if st.form.is_some() || st.manual_refresh_gen == Some(st.gen) {
            return;
        }
        st.manual_refresh_gen = Some(st.gen);
        (st.gen, kind)
    };
    std::thread::spawn(move || {
        if h.st.lock().unwrap().gen == gen {
            match kind {
                0 => h.search_inner(true, true),
                1 => h.refresh_packs_inner(true, false),
                2 => h.refresh_trash(gen, true),
                _ => h.refresh_hz(gen, true),
            }
        }
        let mut st = h.st.lock().unwrap();
        if st.manual_refresh_gen == Some(gen) {
            st.manual_refresh_gen = None;
        }
    });
}

/// A page inside the instance page shows no heading, way back or tabs of its own: the instance page has them. The
/// VortexMC packs page keeps its "Resource packs · 3" line as the heading of its card, like the Mods card.
fn embedded_snap(snap: &Snap) -> Snap {
    let (heading, subheading) = if unified() && snap.page == "packs" {
        let (a, b) = snap
            .subheading
            .split_once(" · ")
            .unwrap_or((&snap.subheading, ""));
        (a.to_string(), b.to_string())
    } else {
        Default::default()
    };
    Snap {
        heading,
        subheading,
        back_label: String::new(),
        tabs: vec![],
        ..snap.clone()
    }
}

/// tests/layout.rs: the Horizon page on `tab` ("runtime" or "server"), with the unreachable-download message if given.
#[doc(hidden)]
pub fn draw_horizon(
    win: &AppWindow,
    api: Arc<dyn Api>,
    ui: Arc<dyn Ui>,
    tab: &str,
    unreachable: Option<&str>,
    w: f32,
    h: f32,
) {
    let snap = u8host::page_snap_of(api.as_ref(), ui.as_ref(), tab, unreachable);
    u6view::apply(win, &snap, 0.0, w, h, &mut Icons::default());
    win.global::<U6Data>().set_embedded(false);
}

/// tests/layout.rs: the page inside the Content tab `tab`, from the controllers and view code the running app uses.
#[doc(hidden)]
pub fn draw_embedded(
    win: &AppWindow,
    api: Arc<dyn Api>,
    ui: Arc<dyn Ui>,
    tab: &str,
    id: &str,
    w: f32,
    h: f32,
) {
    let tasks: Arc<dyn Tasks> = Arc::new(StoreTasks(crate::store::Store::new(
        crate::store::AppState::default(),
    )));
    let snap = if tab == "mods" {
        u8host::mods_snap_of(api.as_ref(), ui.as_ref(), tasks.as_ref(), id)
    } else {
        let kind = if tab == "shaderpacks" {
            "shader"
        } else {
            "resource"
        };
        let Mounted::Page(p) = Packs::mount(api, ui, tasks, id, Some(kind)) else {
            panic!("no packs page for {id}");
        };
        p.load().expect("packs");
        packs_snap(&p, "", true)
    };
    u6view::apply(win, &embedded_snap(&snap), 0.0, w, h, &mut Icons::default());
    win.global::<U6Data>().set_embedded(true);
    win.set_u6_visible(false);
}

/// The instance page asks for (or drops) the page inside its Content tab.
pub fn embed(page: Option<(&str, &[(&str, &str)])>) {
    if let Some(h) = HOST.with(|h| h.borrow().clone()) {
        match page {
            Some((id, q)) => h.embed(
                id,
                &q.iter()
                    .map(|(k, v)| (k.to_string(), v.to_string()))
                    .collect(),
            ),
            None => h.on_route("instance", &Default::default()),
        }
    }
}

/// Open the import wizard (Instances > Import, the palette, a layout's Import page).
pub fn open_import(source: Option<Value>) {
    if let Some(h) = HOST.with(|h| h.borrow().clone()) {
        h.open_import(source);
    }
}

/// What the page's Import menu and Create Game's import buttons open (`pages_u5::IMPORT`).
fn open_import_kind(kind: crate::u5::instances::ImportKind) {
    use crate::u5::instances::ImportKind;
    match kind {
        ImportKind::Launcher => open_import(None),
        ImportKind::InstanceZip | ImportKind::Modpack => {
            if let Some(h) = HOST.with(|h| h.borrow().clone()) {
                h.import_file(kind == ImportKind::Modpack);
            }
        }
    }
}

/// Wire the U6 pages into the shell window: the bridge, the task store, navigation, the session and the trash events.
pub fn install_into_shell(
    win: &AppWindow,
    core: &Arc<crate::core::Core>,
    icons: Option<Arc<dyn Fn(&str) -> Option<PathBuf> + Send + Sync>>,
) {
    let go: Go = Arc::new(|hash: &str| {
        let h = hash.to_string();
        let _ = slint::invoke_from_event_loop(move || {
            crate::shell::go_to(&h);
        });
    });
    let remember: Remember = Arc::new(|v: Value| {
        let _ = slint::invoke_from_event_loop(move || {
            crate::shell::remember_discover(&v);
        });
    });
    let host = Host::install(
        win,
        Arc::new(core.bridge.clone()),
        Arc::new(StoreTasks(core.store.clone())),
        core.store.clone(),
        go,
        icons.unwrap_or_else(|| Arc::new(|_: &str| None)),
        remember,
    );
    let _ = crate::pages_u5::IMPORT.set(open_import_kind);
    let h = host.clone();
    host.subs
        .lock()
        .unwrap()
        .extend(crate::pages::trash::subscribe(
            &core.bridge,
            Arc::new(move || h.trash_changed()),
        ));
    let (h, told) = (
        host.clone(),
        Mutex::new(crate::pages::updates::Told::default()),
    );
    host.subs
        .lock()
        .unwrap()
        .push(core.bridge.on("update", move |status| {
            if let Some(msg) = told.lock().unwrap().on_update(status) {
                let go = h.go.clone();
                h.show_toast(
                    ToastKind::Info,
                    msg,
                    Some((
                        crate::i18n::t("common.view"),
                        Box::new(move || go(crate::pages::updates::VIEW_HASH)),
                    )),
                );
            }
        }));
    HOST.with(|c| *c.borrow_mut() = Some(host));
}
