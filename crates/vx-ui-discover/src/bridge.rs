use crate::{
    choose_version, is_installed_hit, pack_version_rows, parse_instances, parse_release_versions,
    parse_search_for_target, Filters, Instance, ResultItem, SearchResults,
};
use serde_json::{json, Value};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use vx_ui_bridge::{ApiError, Bridge};
use vx_ui_core::upgrade_in_event_loop;

pub fn spawn_installed<T: slint::ComponentHandle + 'static>(
    bridge: &Bridge,
    weak: slint::Weak<T>,
    instance_id: String,
    done: impl FnOnce(T, Result<Value, ApiError>) + Send + 'static,
) {
    bridge.spawn(
        "list_installed_content",
        vec![json!(instance_id)],
        move |result| {
            upgrade_in_event_loop(weak, move |ui| done(ui, result));
        },
    );
}
/// Loads the instance list and the Minecraft version list separately. A failed version manifest must not hide the
/// local instances, so `versions` is None when it could not be read and the page keeps its built-in list.
pub fn spawn_bootstrap<T: slint::ComponentHandle + 'static>(
    bridge: &Bridge,
    weak: slint::Weak<T>,
    done: impl FnOnce(T, Result<Vec<Instance>, ApiError>, Option<Vec<String>>) + Send + 'static,
) {
    let (b1, b2) = (bridge.clone(), bridge.clone());
    std::thread::Builder::new()
        .name("vx-discover-bootstrap".into())
        .spawn(move || {
            let instances = b1
                .call("list_instances", vec![])
                .map(|i| parse_instances(&i));
            let versions = b2
                .call("list_versions", vec![json!(false)])
                .ok()
                .map(|v| parse_release_versions(&v));
            upgrade_in_event_loop(weak, move |ui| done(ui, instances, versions));
        })
        .ok();
}

pub fn spawn_categories<T: slint::ComponentHandle + 'static>(
    bridge: &Bridge,
    weak: slint::Weak<T>,
    kind: String,
    done: impl FnOnce(T, Result<Value, ApiError>) + Send + 'static,
) {
    // The raw `[{slug, name, sources}]` list: the menu shows the names for one source, and a pick sends the slug.
    bridge.spawn(
        "list_content_categories",
        vec![json!(kind)],
        move |result| {
            upgrade_in_event_loop(weak, move |ui| done(ui, result));
        },
    );
}

/// Arguments of `list_content_versions` for one project. Install and the pack picker both ask with these, so the
/// picked build is always one of the builds the install chooses from.
pub fn content_versions_args(
    source: &str,
    project_id: &str,
    kind: &str,
    mc_version: &str,
    loader: &str,
) -> Vec<Value> {
    vec![
        json!(source),
        json!(project_id),
        json!(kind),
        json!(mc_version),
        json!(loader),
        json!(false),
    ]
}

/// Arguments of `fetch_modpack`: the source, the project id and the build to download.
pub fn fetch_modpack_args(source: &str, project_id: &str, version_id: &str) -> Vec<Value> {
    vec![json!(source), json!(project_id), json!(version_id)]
}

/// Options for `install_modpack` from Discover: the pack's own name, and the person's confirmations. Each flag is true
/// only when the person ticked that box in the review dialog (see `review.rs`).
pub fn modpack_install_options(accept_skipped: bool, accept_programs: bool) -> Value {
    json!({"name": "", "optional": [], "accept_skipped": accept_skipped, "accept_programs": accept_programs})
}

/// True when a modpack review has nothing that needs a confirmation: every file can be installed automatically and
/// the pack ships no programs or scripts. Same rule as the Modpacks page's gate, and the backend checks it again.
pub fn modpack_review_is_clear(review: &Value) -> bool {
    review["skipped"].as_array().is_none_or(Vec::is_empty)
        && review["program_count"].as_i64().unwrap_or(0) == 0
}

/// Install one hit using the picked build (`selected_version`), else the newest downloadable build for `mc_version`.
/// Modpacks go through the modpack backend (download, review, then a new instance); Horizon content uses its
/// registry's batch installer.
#[allow(clippy::too_many_arguments)]
pub fn spawn_install<T: slint::ComponentHandle + 'static>(
    bridge: &Bridge,
    weak: slint::Weak<T>,
    instance_id: String,
    hit: ResultItem,
    kind: String,
    mc_version: String,
    loader: String,
    selected_version: String,
    force: bool,
    done: impl FnOnce(T, Result<Value, ApiError>) + Send + 'static,
) {
    let b = bridge.clone();
    std::thread::Builder::new()
        .name("vx-discover-install".into())
        .spawn(move || {
            let result = install_hit(
                &b,
                &instance_id,
                &hit,
                &kind,
                &mc_version,
                &loader,
                &selected_version,
                force,
            );
            upgrade_in_event_loop(weak, move |ui| done(ui, result));
        })
        .ok();
}

/// Installs a reviewed modpack (see `install_modpack_handle`) on a worker thread, then calls `done` on the UI thread.
pub fn spawn_install_handle<T: slint::ComponentHandle + 'static>(
    bridge: &Bridge,
    weak: slint::Weak<T>,
    handle: String,
    accept: (bool, bool),
    done: impl FnOnce(T, Result<Value, ApiError>) + Send + 'static,
) {
    let b = bridge.clone();
    std::thread::Builder::new()
        .name("vx-discover-install-review".into())
        .spawn(move || {
            let result = install_modpack_handle(&b, &handle, accept.0, accept.1);
            upgrade_in_event_loop(weak, move |ui| done(ui, result));
        })
        .ok();
}

#[allow(clippy::too_many_arguments)]
fn install_hit(
    b: &Bridge,
    instance_id: &str,
    hit: &ResultItem,
    kind: &str,
    mc_version: &str,
    loader: &str,
    selected_version: &str,
    force: bool,
) -> Result<Value, ApiError> {
    // Last guard before anything is downloaded: the instance's own listing is read fresh, so a mod installed since the
    // page last looked is not installed twice. A failed listing does not block the install; the backend plan still runs.
    if kind != "modpack" {
        if let Ok(listing) = b.call("list_installed_content", vec![json!(instance_id)]) {
            if is_installed_hit(&listing, &hit.source, &hit.id, &hit.title) {
                return Err(ApiError {
                    code: "already_installed".into(),
                    message: "Already installed in this instance.".into(),
                    details: json!({"source": hit.source, "project_id": hit.id}),
                });
            }
        }
    }
    if hit.source == "horizon" {
        return b.call(
            "horizon_registry_install",
            vec![json!(instance_id), json!([hit.id])],
        );
    }
    let versions = b.call(
        "list_content_versions",
        content_versions_args(&hit.source, &hit.id, kind, mc_version, loader),
    )?;
    let list = versions.as_array().cloned().unwrap_or_default();
    let Some(version_id) = choose_version(&list, selected_version, mc_version) else {
        return Err(ApiError {
            code: "no_version".into(),
            message: "No downloadable version is available for this project.".into(),
            details: versions,
        });
    };
    if kind == "modpack" {
        return install_modpack(b, &hit.source, &hit.id, &version_id);
    }
    let world = if kind == "datapack" {
        datapack_world(b, instance_id)?
    } else {
        String::new()
    };
    let args = vec![
        json!(instance_id),
        json!(hit.source),
        json!(hit.id),
        json!(kind),
        json!(version_id),
        json!(world),
    ];
    let plan = b.call("plan_content_install", args.clone())?;
    if plan.get("ok").and_then(Value::as_bool) != Some(true) {
        return Err(ApiError {
            code: "install_blocked".into(),
            message: "This project cannot be installed for the selected instance.".into(),
            details: plan,
        });
    }
    if needs_confirmation(&plan, force) {
        return Err(ApiError {
            code: "needs_confirm".into(),
            message: "This install has warnings to confirm.".into(),
            details: json!({"problems": plan["problems"]}),
        });
    }
    let mut install_args = args;
    install_args.push(json!(force));
    // The call only starts the install task. The card stays "Installing" until the task ends, so a failure shows.
    let task = b.call("install_content", install_args)?;
    wait_task(b, &task, "The install did not finish.")?;
    Ok(task)
}

/// True when the plan has warnings the person has not confirmed yet. `force` is the confirmed (Install anyway) install.
pub fn needs_confirmation(plan: &Value, force: bool) -> bool {
    !force
        && plan["problems"]
            .as_array()
            .is_some_and(|p| p.iter().any(|p| p["level"] == "warning"))
}

/// The messages of the plan's problems, for the confirm dialog. Empty messages are dropped.
pub fn problem_messages(details: &Value) -> Vec<String> {
    details["problems"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|p| p["message"].as_str())
        .filter(|m| !m.is_empty())
        .map(str::to_owned)
        .collect()
}

/// The world a data pack from Discover goes into. The backend needs one, and Discover has no world picker yet, so it
/// is used only when the instance has exactly one world. Several worlds stop with a message instead of a guess.
fn datapack_world(b: &Bridge, instance_id: &str) -> Result<String, ApiError> {
    let listing = b.call("list_instance_worlds", vec![json!(instance_id)])?;
    let names: Vec<&str> = listing
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    match names.as_slice() {
        [only] => Ok((*only).to_string()),
        [] => Err(ApiError {
            code: "no_world".into(),
            message: "Create a world in the game first, then install this data pack.".into(),
            details: listing,
        }),
        _ => Err(ApiError {
            code: "pick_world".into(),
            message: "This instance has more than one world. Discover cannot pick the world for a data pack yet."
                .into(),
            details: listing,
        }),
    }
}

/// Download `version_id` of a modpack and review it, then create its instance. A pack whose review needs a
/// confirmation (skipped files or programs) is not installed here: the result is `needs_review`, with the handle and
/// the review, and the caller asks the person (see `review.rs`) and then calls `install_modpack_handle`.
fn install_modpack(
    b: &Bridge,
    source: &str,
    project_id: &str,
    version_id: &str,
) -> Result<Value, ApiError> {
    let got = b.call(
        "fetch_modpack",
        fetch_modpack_args(source, project_id, version_id),
    )?;
    let handle = got["handle"].as_str().unwrap_or("").to_string();
    let reviewed = wait_task(b, &got["task"], "The modpack could not be downloaded.")
        .and_then(|()| b.call("review_modpack", vec![json!(handle)]));
    match reviewed {
        Ok(review) if modpack_review_is_clear(&review) => {
            install_modpack_handle(b, &handle, false, false)
        }
        Ok(review) => Err(ApiError {
            code: "needs_review".into(),
            message: "This modpack needs your review before it installs.".into(),
            details: json!({"handle": handle, "review": review}),
        }),
        Err(e) => {
            discard_modpack(b, &handle);
            Err(e)
        }
    }
}

/// Install a reviewed modpack (its `handle` from `fetch_modpack`) into a new instance, with the person's explicit
/// confirmations. Each backend step is waited for; the result is the finished install (`{instance, task}`). A failure
/// discards the download.
pub fn install_modpack_handle(
    b: &Bridge,
    handle: &str,
    accept_skipped: bool,
    accept_programs: bool,
) -> Result<Value, ApiError> {
    let options = modpack_install_options(accept_skipped, accept_programs);
    let made = match b.call("install_modpack", vec![json!(handle), options]) {
        Ok(made) => made,
        Err(e) => {
            discard_modpack(b, handle);
            return Err(e);
        }
    };
    if let Err(e) = wait_task(b, &made["task"], "The modpack could not be installed.") {
        discard_modpack(b, handle);
        return Err(e);
    }
    Ok(made)
}

fn discard_modpack(b: &Bridge, handle: &str) {
    let _ = b.call("discard_modpack", vec![json!(handle)]); // already gone
}

/// Blocks until the task `task` (a `{id, ...}` value from the backend) finishes. Ok when it is done; otherwise the
/// task's own error, or `fallback` when it has none.
pub fn wait_task(b: &Bridge, task: &Value, fallback: &str) -> Result<(), ApiError> {
    let id = task["id"].as_str().unwrap_or("").to_string();
    loop {
        let tasks = b.call("list_tasks", vec![])?;
        let Some(now) = tasks
            .as_array()
            .into_iter()
            .flatten()
            .find(|t| t["id"].as_str() == Some(id.as_str()))
        else {
            return Err(ApiError {
                code: "task_missing".into(),
                message: fallback.into(),
                details: json!({}),
            });
        };
        match now["state"].as_str().unwrap_or("") {
            "done" => return Ok(()),
            "error" | "cancelled" => {
                let message = now["error"]
                    .as_str()
                    .filter(|e| !e.is_empty())
                    .unwrap_or(fallback)
                    .to_string();
                return Err(ApiError {
                    code: "task_failed".into(),
                    message,
                    details: now.clone(),
                });
            }
            _ => std::thread::sleep(std::time::Duration::from_millis(250)),
        }
    }
}

/// The picker's rows for one modpack: its downloadable builds for the active filters, as `pack_version_rows` shapes
/// them. Calls `done` on the UI thread.
pub fn spawn_pack_versions<T: slint::ComponentHandle + 'static>(
    bridge: &Bridge,
    weak: slint::Weak<T>,
    source: String,
    project_id: String,
    mc_version: String,
    loader: String,
    done: impl FnOnce(T, Result<Vec<(String, String)>, ApiError>) + Send + 'static,
) {
    bridge.spawn(
        "list_content_versions",
        content_versions_args(&source, &project_id, "modpack", &mc_version, &loader),
        move |result| {
            let result = result
                .map(|value| pack_version_rows(value.as_array().map(Vec::as_slice).unwrap_or(&[])));
            upgrade_in_event_loop(weak, move |ui| done(ui, result));
        },
    );
}

/// Reads the instance list again (after a modpack created one). Calls `done` on the UI thread.
pub fn spawn_instances<T: slint::ComponentHandle + 'static>(
    bridge: &Bridge,
    weak: slint::Weak<T>,
    done: impl FnOnce(T, Result<Vec<Instance>, ApiError>) + Send + 'static,
) {
    bridge.spawn("list_instances", vec![], move |result| {
        let result = result.map(|value| parse_instances(&value));
        upgrade_in_event_loop(weak, move |ui| done(ui, result));
    });
}

pub fn advance_page(filters: &mut Filters) -> Option<(&'static str, Vec<Value>)> {
    if filters.horizon() {
        return None;
    }
    filters.page = filters.page.saturating_add(1);
    Some(filters.search_call())
}
/// Bridges page searches to the view's UI-thread callback. `begin` invalidates older replies.
#[derive(Clone, Default)]
pub struct SearchGate(Arc<AtomicU64>);
impl SearchGate {
    pub fn begin(&self) -> u64 {
        self.0.fetch_add(1, Ordering::SeqCst) + 1
    }
    pub fn is_current(&self, token: u64) -> bool {
        self.0.load(Ordering::SeqCst) == token
    }
}

pub fn spawn_search<T: slint::ComponentHandle + 'static>(
    bridge: &Bridge,
    weak: slint::Weak<T>,
    filters: Filters,
    token: u64,
    gate: SearchGate,
    done: impl FnOnce(T, Result<SearchResults, ApiError>) + 'static + Send,
) {
    let (method, args) = filters.search_call();
    let horizon = filters.horizon();
    let (mc_version, loader) = (filters.mc_version.clone(), filters.loader.clone());
    bridge.spawn(method, args, move |result| {
        let parsed =
            result.map(|value| parse_search_for_target(&value, horizon, &mc_version, &loader));
        upgrade_in_event_loop(weak, move |ui| {
            if gate.is_current(token) {
                done(ui, parsed);
            }
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_warning_needs_confirmation_until_forced() {
        let plan = json!({"ok": true, "problems": [{"level": "warning", "message": "Conflicts with Sodium"}]});
        assert!(needs_confirmation(&plan, false));
        assert!(!needs_confirmation(&plan, true));
        assert!(!needs_confirmation(
            &json!({"ok": true, "problems": []}),
            false
        ));
        assert_eq!(
            problem_messages(&json!({"problems": [{"message": "A"}, {"message": ""}]})),
            vec!["A"]
        );
    }

    #[test]
    fn fetch_modpack_gets_source_project_and_build_in_that_order() {
        assert_eq!(
            fetch_modpack_args("curseforge", "123", "456"),
            vec![json!("curseforge"), json!("123"), json!("456")]
        );
    }

    #[test]
    fn version_listing_asks_for_the_active_filters_as_install_does() {
        assert_eq!(
            content_versions_args("modrinth", "abc", "modpack", "1.21.1", "fabric"),
            vec![
                json!("modrinth"),
                json!("abc"),
                json!("modpack"),
                json!("1.21.1"),
                json!("fabric"),
                json!(false)
            ]
        );
    }

    #[test]
    fn modpack_install_takes_the_pack_name_and_the_confirmations() {
        assert_eq!(
            modpack_install_options(false, false),
            json!({"name": "", "optional": [], "accept_skipped": false, "accept_programs": false})
        );
        assert_eq!(
            modpack_install_options(true, false),
            json!({"name": "", "optional": [], "accept_skipped": true, "accept_programs": false})
        );
    }

    #[test]
    fn a_review_needing_a_confirmation_is_not_clear() {
        assert!(modpack_review_is_clear(
            &json!({"skipped": [], "program_count": 0})
        ));
        assert!(modpack_review_is_clear(&json!({})));
        assert!(!modpack_review_is_clear(
            &json!({"skipped": [{"title": "x"}], "program_count": 0})
        ));
        assert!(!modpack_review_is_clear(
            &json!({"skipped": [], "program_count": 1})
        ));
    }
}
