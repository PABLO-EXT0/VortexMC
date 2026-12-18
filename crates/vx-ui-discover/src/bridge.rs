use crate::{
    choose_version, parse_categories, parse_instances, parse_release_versions,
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
pub fn spawn_bootstrap<T: slint::ComponentHandle + 'static>(
    bridge: &Bridge,
    weak: slint::Weak<T>,
    done: impl FnOnce(T, Result<(Vec<Instance>, Vec<String>), ApiError>) + Send + 'static,
) {
    let (b1, b2) = (bridge.clone(), bridge.clone());
    std::thread::Builder::new()
        .name("vx-discover-bootstrap".into())
        .spawn(move || {
            let instances = b1.call("list_instances", vec![]);
            let versions = b2.call("list_versions", vec![json!(false)]);
            let result = instances
                .and_then(|i| versions.map(|v| (parse_instances(&i), parse_release_versions(&v))));
            upgrade_in_event_loop(weak, move |ui| done(ui, result));
        })
        .ok();
}

pub fn spawn_categories<T: slint::ComponentHandle + 'static>(
    bridge: &Bridge,
    weak: slint::Weak<T>,
    kind: String,
    done: impl FnOnce(T, Result<Vec<String>, ApiError>) + Send + 'static,
) {
    bridge.spawn(
        "list_content_categories",
        vec![json!(kind)],
        move |result| {
            let result = result.map(|value| parse_categories(&value));
            upgrade_in_event_loop(weak, move |ui| done(ui, result));
        },
    );
}

/// Install one hit using the picked build (`selected_version`), else the newest downloadable build for `mc_version`.
/// Horizon content uses its registry's batch installer.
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
    done: impl FnOnce(T, Result<Value, ApiError>) + Send + 'static,
) {
    let b = bridge.clone();
    std::thread::Builder::new().name("vx-discover-install".into()).spawn(move || {
        #[allow(clippy::redundant_closure_call)]
        let result = (|| -> Result<Value, ApiError> { if hit.source == "horizon" {
            b.call("horizon_registry_install", vec![json!(instance_id), json!([hit.id])])
        } else {
            let versions = b.call("list_content_versions", vec![json!(hit.source), json!(hit.id), json!(kind), json!(mc_version), json!(loader), json!(false)])?;
            let list = versions.as_array().cloned().unwrap_or_default();
            match choose_version(&list, &selected_version, &mc_version) {
                None => Err(ApiError { code: "no_version".into(), message: "No downloadable version is available for this project.".into(), details: versions }),
                Some(version_id) => {
                    let args = vec![json!(instance_id), json!(hit.source), json!(hit.id), json!(kind), json!(version_id), json!("")];
                    let plan = b.call("plan_content_install", args.clone())?;
                    if plan.get("ok").and_then(Value::as_bool) != Some(true) {
                        Err(ApiError { code: "install_blocked".into(), message: "This project cannot be installed for the selected instance.".into(), details: plan })
                    } else {
                        let mut install_args = args;
                        install_args.push(json!(false));
                        b.call("install_content", install_args)
                    }
                }
            }
        } })();
        upgrade_in_event_loop(weak, move |ui| done(ui, result));
    }).ok();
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
