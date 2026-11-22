//! The dialogs the four non-default layouts open (Prism, Crit, XMCL), as headless models: what they show, when their
//! buttons are awake, and exactly which backend call (method, argument order) each answer makes. A window draws them
//! with the kit's dialog host; nothing here owns a widget, so a dialog costs no RAM until it is open.

use crate::i18n::{t, t_with};
use crate::kit::dialog::{name_ok, Confirm, NameDialog, NameResult, NAME_MAX};
use serde_json::{json, Value};
use std::collections::BTreeSet;

/// A backend call a dialog answer makes: `api.<method>(...args)`, in the JS order.
#[derive(Debug, Clone, PartialEq)]
pub struct Call {
    pub method: &'static str,
    pub args: Vec<Value>,
}

fn call(method: &'static str, args: Vec<Value>) -> Call {
    Call { method, args }
}

// ---- critlayout/kit.js: critModal ----

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CritSize {
    Md,
    Wide,
    Settings,
}

impl CritSize {
    /// (width, height); height 0 = as tall as the content.
    pub fn px(self) -> (u32, u32) {
        match self {
            CritSize::Md => (700, 0),
            CritSize::Wide => (1240, 0),
            CritSize::Settings => (880, 640),
        }
    }
}

/// Crit's modal head: an icon tile, a title with a line under it, actions, the close button.
#[derive(Debug, Clone, PartialEq)]
pub struct CritModal {
    pub title: String,
    pub sub: String,
    pub size: CritSize,
    pub has_face: bool,
}

impl CritModal {
    pub fn new(title: &str, sub: &str, size: CritSize, has_face: bool) -> Self {
        Self {
            title: title.into(),
            sub: sub.into(),
            size,
            has_face,
        }
    }
    pub fn set_sub(&mut self, text: &str) {
        self.sub = text.into();
    }
    /// The sub line is hidden when empty.
    pub fn sub_visible(&self) -> bool {
        !self.sub.is_empty()
    }
}

// ---- prismlayout/addinstance.js: the New Instance dialog ----

pub const NEW_INSTANCE_SOURCES: [&str; 5] = ["custom", "import", "curseforge", "modrinth", "more"];
pub const MEMORY_MB: u32 = 4096;

#[derive(Debug, Clone, PartialEq)]
pub enum NewInstanceOutcome {
    /// The group name is not plain: an error toast, the dialog stays.
    BadGroup,
    /// A modpack page: VortexMC's own install flow takes over (hit, version).
    Pack,
    /// `create_instance` with the spec; then the page selects the new id.
    Create(Call),
}

pub struct NewInstance {
    pub name: String,
    pub group: String,
    pub source: &'static str,
    /// The shown page's spec (loader, version...), as the page built it.
    pub spec: Value,
}

impl NewInstance {
    pub fn new(group: &str) -> Self {
        Self {
            name: String::new(),
            group: group.into(),
            source: "custom",
            spec: json!({}),
        }
    }
    pub fn show(&mut self, source: &str) {
        if let Some(s) = NEW_INSTANCE_SOURCES.iter().find(|s| **s == source) {
            self.source = s;
        }
    }
    /// Sources 0..4 are Prism's; the rest sit under VortexMC's separator.
    pub fn vortex_group(source: &str) -> bool {
        source == "more"
    }
    pub fn ok(&self) -> NewInstanceOutcome {
        let group = self.group.trim();
        if !group.is_empty() && !name_ok(group) {
            return NewInstanceOutcome::BadGroup;
        }
        if matches!(self.source, "curseforge" | "modrinth") && self.spec.get("pack").is_some() {
            return NewInstanceOutcome::Pack;
        }
        let mut arg = json!({"name": self.name.trim(), "memory_mb": MEMORY_MB});
        if let Some(o) = self.spec.as_object() {
            for (k, v) in o {
                arg[k] = v.clone();
            }
        }
        NewInstanceOutcome::Create(call("create_instance", vec![arg]))
    }
}

// ---- prismlayout/browse.js: the download dialog and its review ----

pub const DOWNLOAD_SOURCES: [&str; 2] = ["modrinth", "curseforge"];

pub fn download_title_key(kind: &str) -> &'static str {
    match kind {
        "mod" => "prismlayout.download_mods",
        "resourcepack" => "prismlayout.download_resourcepacks",
        "shader" => "prismlayout.download_shaders",
        _ => "prismlayout.download_datapacks",
    }
}

#[derive(Default)]
pub struct DownloadDialog {
    pub picks: BTreeSet<String>,
}

impl DownloadDialog {
    pub fn toggle(&mut self, id: &str) {
        if !self.picks.remove(id) {
            self.picks.insert(id.into());
        }
    }
    /// "Review and confirm" wakes with the first pick.
    pub fn ok_enabled(&self) -> bool {
        !self.picks.is_empty()
    }
    pub fn count_text(&self) -> String {
        if self.picks.is_empty() {
            String::new()
        } else {
            t_with(
                "prismlayout.selected_count",
                &[("count", &self.picks.len().to_string())],
            )
        }
    }
}

/// Prism's ReviewMessageBox: OK answers true, Cancel, Esc and the X answer false.
pub fn confirm_download(lines: &[(&str, &str)]) -> (Vec<String>, impl Fn(usize) -> bool) {
    let rows = lines
        .iter()
        .map(|(title, version)| format!("{title} {version}"))
        .collect();
    (rows, |button| button == 0)
}

// ---- prismlayout/gpages.js: Java downloader and offline account ----

pub const JAVA_MAJORS: [u32; 5] = [25, 21, 17, 16, 8];

/// OK closes and calls `install_java(major)`; a failure is the page's toast.
pub fn java_download(major: Option<u32>) -> Call {
    call("install_java", vec![json!(major.unwrap_or(JAVA_MAJORS[0]))])
}

#[derive(Debug, PartialEq)]
pub enum OfflineAnswer {
    /// Empty name: focus the field, no call.
    Focus,
    Call(Call),
}

/// Offline account: the backend checks the name; its message replaces the note on failure.
pub fn offline_ok(name: &str) -> OfflineAnswer {
    let v = name.trim();
    if v.is_empty() {
        OfflineAnswer::Focus
    } else {
        OfflineAnswer::Call(call("add_offline_account", vec![json!(v)]))
    }
}

pub fn offline_name_max() -> usize {
    16
}

// ---- about_layout (prism, xmcl) and the news dialog ----

/// The layout's credits: one paragraph per line; Close is the only action.
pub fn about_layout(layout: &str) -> Vec<String> {
    let n = if layout == "xmcllayout" { 2 } else { 3 };
    (1..=n)
        .map(|i| t(&format!("{layout}.credit_{i}")))
        .collect()
}

#[derive(Debug, PartialEq)]
pub struct News {
    pub heading: String,
    pub date: Option<String>,
    /// (section title, items)
    pub sections: Vec<(String, Vec<String>)>,
    /// Shown instead when there are no sections or the call failed.
    pub empty: Option<String>,
}

pub fn news(version: &str, notes: Option<&Value>) -> News {
    let heading = t_with("prismlayout.news_line", &[("version", version)]);
    let sections: Vec<(String, Vec<String>)> = notes
        .and_then(|n| n.get("sections"))
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .map(|s| {
                    let items = s["items"]
                        .as_array()
                        .map(|i| {
                            i.iter()
                                .filter_map(|x| x.as_str().map(String::from))
                                .collect()
                        })
                        .unwrap_or_default();
                    (s["title"].as_str().unwrap_or("").to_owned(), items)
                })
                .collect()
        })
        .unwrap_or_default();
    News {
        heading,
        date: notes
            .and_then(|n| n["date"].as_str())
            .filter(|d| !d.is_empty())
            .map(String::from),
        empty: sections.is_empty().then(|| t("prismlayout.no_news")),
        sections,
    }
}

/// "Open what's new" closes the dialog and goes here.
pub const NEWS_WHATS_NEW: &str = "#/?focus=updates";

// ---- prismlayout/main.js: rename an instance, rename a group ----

/// askName for a rename: nothing when cancelled, empty or unchanged.
pub fn rename_answer(current: &str, answer: Option<String>) -> Option<String> {
    answer.filter(|n| !n.is_empty() && n != current)
}

pub fn rename_instance(id: &str, current: &str, answer: Option<String>) -> Option<Call> {
    rename_answer(current, answer)
        .map(|name| call("update_instance", vec![json!(id), json!({ "name": name })]))
}

/// Groups are Prism's own state (not the backend's): the rename moves the ids and keeps the collapsed flag.
pub fn rename_group(
    groups: &mut Vec<(String, Vec<String>)>,
    collapsed: &mut [String],
    from: &str,
    to: &str,
) -> bool {
    if to.is_empty() || to == from || !name_ok(to) {
        return false;
    }
    let Some(at) = groups.iter().position(|(n, _)| n == from) else {
        return false;
    };
    let (_, ids) = groups.remove(at);
    match groups.iter_mut().find(|(n, _)| n == to) {
        Some((_, mine)) => mine.extend(ids),
        None => groups.push((to.into(), ids)),
    }
    for c in collapsed.iter_mut() {
        if c == from {
            *c = to.into();
        }
    }
    true
}

/// Prism's "Change group" (state.js): the same plain-name check as the name dialog, but an empty name is allowed (no group).
/// None: not a plain name.
pub fn change_group(input: &str) -> Option<String> {
    let name: String = input.trim().chars().take(NAME_MAX).collect();
    if name.is_empty() || name_ok(&name) {
        Some(name)
    } else {
        None
    }
}

// ---- prismlayout/misc.js: remove the loader ----

pub fn remove_loader(loader_name: &str) -> Confirm {
    Confirm::new(
        &t_with(
            "prismlayout.remove_loader_title",
            &[("loader", loader_name)],
        ),
        &t("prismlayout.remove_loader_body"),
        &t("prismlayout.remove"),
        true,
    )
}

/// Confirmed: `set_instance_loader(id, "", "")`, then the page reloads the instance.
pub fn remove_loader_call(id: &str) -> Call {
    call("set_instance_loader", vec![json!(id), json!(""), json!("")])
}

// ---- prismlayout/resources.js: shader preset name, update dialog ----

pub fn preset_save(name: Option<String>, instance: &str) -> Option<Call> {
    let mut d = NameDialog::new(&name.unwrap_or_default());
    match d.save() {
        NameResult::Saved(n) => Some(call("save_shader_preset", vec![json!(instance), json!(n)])),
        NameResult::Invalid => None,
    }
}

/// Prism's ResourceUpdateDialog: every box starts checked; OK answers the checked paths, in list order.
pub struct UpdateDialog {
    pub found: Vec<(String, bool)>,
}

impl UpdateDialog {
    pub fn new(paths: &[&str]) -> Self {
        Self {
            found: paths.iter().map(|p| ((*p).into(), true)).collect(),
        }
    }
    pub fn toggle(&mut self, i: usize) {
        if let Some(f) = self.found.get_mut(i) {
            f.1 = !f.1;
        }
    }
    pub fn ok(&self) -> Vec<String> {
        self.found
            .iter()
            .filter(|f| f.1)
            .map(|f| f.0.clone())
            .collect()
    }
}

// ---- prismlayout/saves.js: backups dialog, delete a backup, remove a server ----

/// One backup row: (name, type word key, created, size) come from the list; the label depends on kind.
pub fn backup_name(kind: &str, world: &str, label: &str) -> String {
    if kind == "world" {
        if world.is_empty() { label } else { world }.into()
    } else {
        t_with("instance_backups.label_whole_instance", &[("label", label)])
    }
}

pub fn backup_list_call(instance: &str) -> Call {
    call("list_backups", vec![json!(instance)])
}

pub fn backup_restore_call(instance: &str, id: &str) -> Call {
    call("restore_backup", vec![json!(instance), json!(id)])
}

pub fn delete_backup(label: &str, when: &str) -> Confirm {
    let label = if label.is_empty() {
        t("instance_backups.this_backup")
    } else {
        label.into()
    };
    Confirm::new(
        &t("instance_backups.delete_this_backup"),
        &t_with(
            "instance_backups.label_from_when_will_be_removed",
            &[("label", &label), ("when", when)],
        ),
        &t("common.delete"),
        true,
    )
}

pub fn delete_backup_call(instance: &str, id: &str) -> Call {
    call("delete_backup", vec![json!(instance), json!(id)])
}

pub fn remove_server(name: &str, address: &str) -> Confirm {
    let shown = if name.is_empty() { address } else { name };
    Confirm::new(
        &t_with("common.remove_name", &[("name", shown)]),
        &t("instance_servers.it_is_taken_out_of_this"),
        &t("common.remove"),
        true,
    )
}

pub fn remove_server_call(instance: &str, index: u64) -> Call {
    call("remove_server", vec![json!(instance), json!(index)])
}

// ---- xmcllayout/tasks.js: Task Manager ----

#[derive(Debug, Clone, PartialEq)]
pub struct TaskRow {
    pub id: String,
    pub running: bool,
    pub finished: bool,
    pub started: f64,
    pub rate: Option<String>,
}

/// Rows the player has not cleared, newest first.
pub fn shown_tasks(all: &[TaskRow], cleared: &BTreeSet<String>) -> Vec<TaskRow> {
    let mut v: Vec<TaskRow> = all
        .iter()
        .filter(|x| !cleared.contains(&x.id))
        .cloned()
        .collect();
    v.sort_by(|a, b| b.started.total_cmp(&a.started));
    v
}

/// "3 tasks are running · 1.2 MB/s", or the idle line.
pub fn status_line(list: &[TaskRow]) -> String {
    let live: Vec<&TaskRow> = list.iter().filter(|x| x.running).collect();
    if live.is_empty() {
        return t("xmcllayout.no_tasks_running");
    }
    let count = t_with(
        "xmcllayout.tasks_running",
        &[("count", &live.len().to_string())],
    );
    match live.iter().find_map(|x| x.rate.clone()) {
        Some(r) => format!("{count} · {r}"),
        None => count,
    }
}

/// "Clear finished": every finished task id is hidden; the tasks stay in the store. Returns whether the button shows.
pub fn clear_finished(all: &[TaskRow], cleared: &mut BTreeSet<String>) {
    cleared.extend(all.iter().filter(|x| x.finished).map(|x| x.id.clone()));
}

pub fn clear_visible(all: &[TaskRow]) -> bool {
    all.iter().any(|x| x.finished)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crit_modal_sizes_and_sub_line() {
        assert_eq!(CritSize::Md.px(), (700, 0));
        assert_eq!(CritSize::Wide.px().0, 1240);
        assert_eq!(CritSize::Settings.px(), (880, 640));
        let mut m = CritModal::new("T", "", CritSize::Md, true);
        assert!(!m.sub_visible());
        m.set_sub("s");
        assert!(m.sub_visible());
    }

    #[test]
    fn new_instance_checks_the_group_and_builds_create_instance() {
        let mut d = NewInstance::new("");
        d.name = "  Pack ".into();
        d.spec = json!({"mc_version": "1.21", "loader": "fabric"});
        match d.ok() {
            NewInstanceOutcome::Create(c) => {
                assert_eq!(c.method, "create_instance");
                assert_eq!(
                    c.args[0],
                    json!({"name": "Pack", "memory_mb": 4096, "mc_version": "1.21", "loader": "fabric"})
                );
            }
            o => panic!("{o:?}"),
        }
        d.group = "a<b".into();
        assert_eq!(d.ok(), NewInstanceOutcome::BadGroup);
        d.group = "ok".into();
        d.show("modrinth");
        d.spec = json!({"pack": {}});
        assert_eq!(d.ok(), NewInstanceOutcome::Pack);
        assert!(NewInstance::vortex_group("more") && !NewInstance::vortex_group("custom"));
    }

    #[test]
    fn download_dialog_wakes_with_a_pick_and_review_answers_only_on_ok() {
        let mut d = DownloadDialog::default();
        assert!(!d.ok_enabled() && d.count_text().is_empty());
        d.toggle("a");
        assert!(d.ok_enabled() && !d.count_text().is_empty());
        d.toggle("a");
        assert!(!d.ok_enabled());
        assert_eq!(download_title_key("shader"), "prismlayout.download_shaders");
        let (rows, answer) = confirm_download(&[("Sodium", "1.0")]);
        assert_eq!(rows, vec!["Sodium 1.0"]);
        assert!(answer(0) && !answer(1));
    }

    #[test]
    fn java_and_offline_dialogs_make_the_js_calls() {
        assert_eq!(java_download(None).args, vec![json!(25)]);
        assert_eq!(java_download(Some(8)).method, "install_java");
        assert_eq!(offline_ok("  "), OfflineAnswer::Focus);
        assert_eq!(
            offline_ok(" Steve "),
            OfflineAnswer::Call(call("add_offline_account", vec![json!("Steve")]))
        );
    }

    #[test]
    fn about_news_and_fallbacks() {
        assert_eq!(about_layout("prismlayout").len(), 3);
        assert_eq!(about_layout("xmcllayout").len(), 2);
        let n = news(
            "1.1.0",
            Some(
                &json!({"date": "2026-01-01", "sections": [{"title": "New", "items": ["a", "b"]}]}),
            ),
        );
        assert_eq!(
            n.sections,
            vec![("New".to_owned(), vec!["a".to_owned(), "b".to_owned()])]
        );
        assert!(n.empty.is_none() && n.date.as_deref() == Some("2026-01-01"));
        assert!(news("1", None).empty.is_some());
        assert!(news("1", Some(&json!({"sections": []}))).empty.is_some());
    }

    #[test]
    fn renames_skip_empty_unchanged_and_merge_groups() {
        assert_eq!(
            rename_instance("i", "A", Some("B".into())).unwrap().args,
            vec![json!("i"), json!({"name": "B"})]
        );
        assert!(rename_instance("i", "A", Some("A".into())).is_none());
        assert!(rename_instance("i", "A", None).is_none());
        let mut g = vec![
            ("a".to_owned(), vec!["1".to_owned()]),
            ("b".to_owned(), vec!["2".to_owned()]),
        ];
        let mut c = vec!["a".to_owned()];
        assert!(rename_group(&mut g, &mut c, "a", "b"));
        assert_eq!(
            g,
            vec![("b".to_owned(), vec!["2".to_owned(), "1".to_owned()])]
        );
        assert_eq!(c, vec!["b".to_owned()]);
        assert!(!rename_group(&mut g, &mut c, "b", "x<y"));
        assert_eq!(change_group("  "), Some(String::new()));
        assert_eq!(change_group("a{"), None);
    }

    #[test]
    fn destructive_confirms_default_to_cancel_and_call_in_order() {
        for c in [
            remove_loader("Fabric"),
            delete_backup("", "now"),
            remove_server("", "host"),
        ] {
            assert!(c.danger && c.initial() == 0 && !c.answer_for(0) && c.answer_for(1));
        }
        assert_eq!(
            remove_loader_call("i").args,
            vec![json!("i"), json!(""), json!("")]
        );
        assert_eq!(delete_backup_call("i", "b").method, "delete_backup");
        assert_eq!(
            backup_restore_call("i", "b").args,
            vec![json!("i"), json!("b")]
        );
        assert_eq!(remove_server_call("i", 2).args, vec![json!("i"), json!(2)]);
        assert_eq!(backup_list_call("i").method, "list_backups");
        assert_eq!(backup_name("world", "", "L"), "L");
        assert_eq!(backup_name("world", "W", "L"), "W");
    }

    #[test]
    fn preset_name_and_update_boxes() {
        assert_eq!(
            preset_save(Some("Mine".into()), "i").unwrap().method,
            "save_shader_preset"
        );
        assert!(preset_save(Some("a://b".into()), "i").is_none());
        assert!(preset_save(None, "i").is_none());
        let mut u = UpdateDialog::new(&["a", "b", "c"]);
        u.toggle(1);
        assert_eq!(u.ok(), vec!["a", "c"]);
    }

    #[test]
    fn task_manager_lists_newest_first_and_clears_only_finished() {
        let row = |id: &str, running, finished, started| TaskRow {
            id: id.into(),
            running,
            finished,
            started,
            rate: running.then(|| "1 MB/s".into()),
        };
        let all = vec![
            row("a", false, true, 1.0),
            row("b", true, false, 3.0),
            row("c", false, false, 2.0),
        ];
        let mut cleared = BTreeSet::new();
        assert_eq!(
            shown_tasks(&all, &cleared)
                .iter()
                .map(|r| r.id.as_str())
                .collect::<Vec<_>>(),
            ["b", "c", "a"]
        );
        assert!(clear_visible(&all));
        clear_finished(&all, &mut cleared);
        assert_eq!(shown_tasks(&all, &cleared).len(), 2);
        assert!(status_line(&all).ends_with("1 MB/s"));
        assert_eq!(status_line(&[]), t("xmcllayout.no_tasks_running"));
    }
}
