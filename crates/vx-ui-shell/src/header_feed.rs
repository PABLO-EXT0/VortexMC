//! Header feedback from the backend: the download ring while transfers run, the pulse when a download finishes,
//! and the bell's wiggle when a notification arrives. Each event is turned into Chrome properties on the UI thread.

use slint::ComponentHandle;
use std::collections::HashMap;
use std::sync::Mutex;
use vx_ui_bridge::Bridge;
use vx_ui_core::upgrade_in_event_loop;
use vx_ui_downloads::{is_download, ring_fraction};
use vx_ui_notifications::Arrivals;
use vx_ui_slint::{AppWindow, Chrome};

/// One running task the header knows about: whether it is a download, and its progress when reported.
#[derive(Clone, Copy)]
struct Running {
    download: bool,
    progress: Option<f64>,
}

#[derive(Default)]
struct Feed {
    tasks: HashMap<String, Running>,
    arrivals: Arrivals,
}

/// Subscribes to the task and notification events for the header. Call once, with the UI not yet shown.
pub fn attach(bridge: &Bridge, ui: slint::Weak<AppWindow>) {
    let feed = std::sync::Arc::new(Mutex::new(Feed::default()));
    let (tasks_ui, tasks_feed) = (ui.clone(), feed.clone());
    bridge.on("task", move |t| {
        // Sub-steps of a task carry no state of their own; the taskbar ignores them the same way.
        if !t.is_object() || vx_core::bridge::truthy(&t["step"]) {
            return;
        }
        let name = t["name"].as_str().unwrap_or("");
        let id = t["id"].as_str().unwrap_or("").to_string();
        let done = t["state"] == "done";
        let (ring, pulse) = {
            let mut f = tasks_feed.lock().unwrap_or_else(|e| e.into_inner());
            if t["state"] == "running" {
                let download = is_download(name);
                let progress = t["progress"].as_f64();
                f.tasks.insert(id, Running { download, progress });
            } else {
                f.tasks.remove(&id);
            }
            let running: Vec<Option<f64>> = f
                .tasks
                .values()
                .filter(|r| r.download)
                .map(|r| r.progress)
                .collect();
            (ring_fraction(&running), done && is_download(name))
        };
        upgrade_in_event_loop(tasks_ui.clone(), move |ui| {
            let chrome = ui.global::<Chrome>();
            chrome.set_download_progress(ring);
            if pulse {
                chrome.set_download_done_serial(chrome.get_download_done_serial().wrapping_add(1));
            }
        });
    });
    let notes_ui = ui;
    bridge.on("notifications", move |view| {
        let unread = view["unread"].as_u64().unwrap_or(0);
        let arrived = feed
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .arrivals
            .observe(unread);
        upgrade_in_event_loop(notes_ui.clone(), move |ui| {
            let chrome = ui.global::<Chrome>();
            chrome.set_has_unread(unread > 0);
            if arrived {
                chrome.set_notify_serial(chrome.get_notify_serial().wrapping_add(1));
            }
        });
    });
}
