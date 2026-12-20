//! The board's saved servers (home_servers.json: the ones added for quick joining), their pings, the instances a
//! server can be joined with, Join itself, and the console snippet of the hosted server the board features.

use super::with;
use serde_json::{json, Value};
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};
use std::cell::RefCell;
use vx_ui_bridge::Bridge;
use vx_ui_servers::{glue, ServerRow};
use vx_ui_slint::{AppWindow, JoinInstance, SavedServer, ServersState};

/// The console lines the hosted server's snippet keeps.
const SNIPPET_LINES: usize = 4;

/// The snippet's own cursor: the server it follows, the sequence it has read to, and the last lines.
#[derive(Default)]
struct Snippet {
    server: String,
    since: u64,
    lines: Vec<String>,
    busy: bool,
}

thread_local! {
    static SNIPPET: RefCell<Snippet> = RefCell::new(Snippet::default());
}

fn model<T: Clone + 'static>(rows: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(rows))
}

/// The index of the server the board features: the first live one, else the first, else -1 (none hosted).
pub(super) fn focus_index(rows: &[ServerRow]) -> i32 {
    if let Some(i) = rows.iter().position(|r| r.state.is_live()) {
        return i as i32;
    }
    if rows.is_empty() {
        -1
    } else {
        0
    }
}

/// A stable hash of the id (FNV-1a), so a saved server keeps its banner tint.
fn seed(id: &str) -> i32 {
    let mut h: u32 = 2_166_136_261;
    for b in id.bytes() {
        h ^= u32::from(b);
        h = h.wrapping_mul(16_777_619);
    }
    (h & 0x7fff_ffff) as i32
}

/// Signal bars from the round trip: 4 under 50 ms, down to 1 over 200 ms, none without an answer.
fn bars_for(ms: Option<i64>) -> i32 {
    match ms {
        Some(m) if m <= 50 => 4,
        Some(m) if m <= 100 => 3,
        Some(m) if m <= 200 => 2,
        Some(_) => 1,
        None => 0,
    }
}

/// A saved server from its home_servers.json entry, not pinged yet.
fn saved_row(item: &Value) -> Option<SavedServer> {
    let id = item["id"].as_str()?;
    Some(SavedServer {
        id: id.into(),
        name: item["name"].as_str().unwrap_or(id).into(),
        address: item["address"].as_str().unwrap_or("").into(),
        motd: "".into(),
        version: "".into(),
        status: "checking".into(),
        online: "".into(),
        max: "".into(),
        latency_ms: 0,
        bars: 0,
        seed: seed(id),
    })
}

/// Reloads the saved servers, pings them, and reads the instances to join with. Runs when the page is shown.
pub(super) fn reload(ui: &AppWindow, bridge: &Bridge) {
    load_instances(ui, bridge);
    let b = bridge.clone();
    glue::call(
        bridge,
        "list_home_servers",
        vec![],
        ui.as_weak(),
        move |ui, result| {
            let Ok(list) = result else {
                return;
            };
            let rows: Vec<SavedServer> = list
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(saved_row)
                .collect();
            let s = ui.global::<ServersState>();
            let n = rows.len() as i32;
            s.set_saved(model(rows));
            let sel = s.get_saved_selected();
            if n == 0 {
                s.set_saved_selected(-1);
            } else if sel < 0 || sel >= n {
                s.set_saved_selected(0);
            }
            if n > 0 {
                ping(&ui, &b);
            }
        },
    );
}

/// Reads the instances a server can be joined with (the Quick join choice).
fn load_instances(ui: &AppWindow, bridge: &Bridge) {
    glue::call(
        bridge,
        "list_instances",
        vec![],
        ui.as_weak(),
        move |ui, result| {
            let Ok(reply) = result else {
                return;
            };
            let items: Vec<JoinInstance> = reply["instances"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|i| {
                    let id = i["id"].as_str()?;
                    Some(JoinInstance {
                        id: id.into(),
                        name: i["name"].as_str().unwrap_or(id).into(),
                    })
                })
                .collect();
            let s = ui.global::<ServersState>();
            let n = items.len() as i32;
            s.set_join_instances(model(items));
            let idx = s.get_join_index();
            if idx < 0 || idx >= n {
                s.set_join_index(0);
            }
        },
    );
}

/// Pings every saved server and fills in its status, round trip, motd, version and players.
pub(super) fn ping(ui: &AppWindow, bridge: &Bridge) {
    glue::call(
        bridge,
        "ping_home_servers",
        vec![],
        ui.as_weak(),
        move |ui, result| {
            let s = ui.global::<ServersState>();
            let reply = result.ok();
            let mut rows: Vec<SavedServer> = s.get_saved().iter().collect();
            for row in rows.iter_mut() {
                let Some(r) = reply.as_ref().map(|rep| &rep[row.id.as_str()]) else {
                    row.status = "offline".into();
                    continue;
                };
                let ok = r["ok"].as_bool().unwrap_or(false);
                let ms = r["latency_ms"].as_i64();
                row.status = if ok { "online" } else { "offline" }.into();
                row.latency_ms = ms.unwrap_or(0) as i32;
                row.bars = if ok { bars_for(ms) } else { 0 };
                row.motd = r["motd"].as_str().unwrap_or("").into();
                row.version = r["version"].as_str().unwrap_or("").into();
                row.online = r["online"]
                    .as_i64()
                    .map(|n| n.to_string())
                    .unwrap_or_default()
                    .into();
                row.max = r["max"]
                    .as_i64()
                    .map(|n| n.to_string())
                    .unwrap_or_default()
                    .into();
            }
            s.set_saved(model(rows));
        },
    );
}

/// Adds a saved server, then reloads the board.
pub(super) fn add(ui: &AppWindow, bridge: &Bridge, name: String, address: String) {
    let b = bridge.clone();
    glue::call(
        bridge,
        "add_home_server",
        vec![json!(name), json!(address)],
        ui.as_weak(),
        move |ui, result| match result {
            Ok(_) => {
                ui.global::<ServersState>()
                    .set_notice("Saved the server.".into());
                reload(&ui, &b);
            }
            Err(e) => ui.global::<ServersState>().set_notice(e.message.into()),
        },
    );
}

/// Removes a saved server, then reloads the board.
pub(super) fn remove(ui: &AppWindow, bridge: &Bridge, id: String) {
    let b = bridge.clone();
    glue::call(
        bridge,
        "remove_home_server",
        vec![json!(id)],
        ui.as_weak(),
        move |ui, result| match result {
            Ok(_) => reload(&ui, &b),
            Err(e) => ui.global::<ServersState>().set_notice(e.message.into()),
        },
    );
}

/// Join: starts the instance straight onto the server's address (quick play).
pub(super) fn join(ui: &AppWindow, bridge: &Bridge, address: String, instance: String) {
    ui.global::<ServersState>()
        .set_notice(format!("Starting the game to join {address}…").into());
    let shown = address.clone();
    glue::call(
        bridge,
        "launch_instance",
        vec![json!(instance), json!(false), Value::Null, json!(address)],
        ui.as_weak(),
        move |ui, result| {
            let text = match result {
                Ok(_) => format!("Launching to {shown}."),
                Err(e) => e.message,
            };
            ui.global::<ServersState>().set_notice(text.into());
        },
    );
}

/// Every 2 seconds on the list: the last lines of the first live hosted server's console, for its board tile.
pub(super) fn poll_snippet(ui: &AppWindow, bridge: &Bridge) {
    let target = with(|p| {
        p.servers
            .iter()
            .find(|r| r.state.is_live())
            .map(|r| r.id.clone())
    });
    let Some(id) = target else {
        SNIPPET.with(|s| *s.borrow_mut() = Snippet::default());
        ui.global::<ServersState>()
            .set_hosted_snippet(model(Vec::<SharedString>::new()));
        return;
    };
    let since = SNIPPET.with(|s| {
        let mut s = s.borrow_mut();
        if s.server != id {
            *s = Snippet {
                server: id.clone(),
                ..Snippet::default()
            };
        }
        if s.busy {
            return None;
        }
        s.busy = true;
        Some(s.since)
    });
    let Some(since) = since else {
        return;
    };
    let key = id.clone();
    glue::call(
        bridge,
        "server_console",
        vec![json!(id), json!(since)],
        ui.as_weak(),
        move |ui, result| {
            let Ok(reply) = result else {
                SNIPPET.with(|s| s.borrow_mut().busy = false);
                return;
            };
            let seq = reply["seq"].as_u64().unwrap_or(since);
            let lines: Vec<String> = reply["lines"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|l| l["text"].as_str().map(str::to_string))
                .collect();
            let shown = SNIPPET.with(|s| {
                let mut s = s.borrow_mut();
                s.busy = false;
                if s.server != key {
                    return None;
                }
                if seq < s.since {
                    s.lines.clear();
                }
                s.since = seq;
                s.lines.extend(lines);
                let keep = s.lines.len().saturating_sub(SNIPPET_LINES);
                s.lines.drain(..keep);
                Some(s.lines.clone())
            });
            if let Some(shown) = shown {
                let rows: Vec<SharedString> = shown.into_iter().map(SharedString::from).collect();
                ui.global::<ServersState>().set_hosted_snippet(model(rows));
            }
        },
    );
}

/// Wires the board's callbacks: ping, add, remove and Join.
pub(super) fn attach(ui: &AppWindow, bridge: &Bridge) {
    let s = ui.global::<ServersState>();
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_saved_ping(move || {
        if let Some(ui) = w.upgrade() {
            ping(&ui, &b);
        }
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_saved_add(move |name, address| {
        if let Some(ui) = w.upgrade() {
            add(&ui, &b, name.to_string(), address.to_string());
        }
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_saved_remove(move |id| {
        if let Some(ui) = w.upgrade() {
            remove(&ui, &b, id.to_string());
        }
    });
    let (w, b) = (ui.as_weak(), bridge.clone());
    s.on_join_requested(move |address, instance| {
        if let Some(ui) = w.upgrade() {
            join(&ui, &b, address.to_string(), instance.to_string());
        }
    });
}
