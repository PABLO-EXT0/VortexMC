//! What the Downloads panel talks to (services/download_center.py): interrupted downloads, resume, pause, dismiss.

use crate::downloader::{is_valid, Downloader, Item, RunOpts};
use crate::queue::{DownloadQueue, Row};
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use vx_core::audit::AuditLog;
use vx_core::events::EventBus;
use vx_core::tasks::TaskManager;
use vx_core::{VxError, VxResult};

pub const AUTO_DELAY: Duration = Duration::from_secs(4);

pub type Settings = Arc<dyn Fn() -> Value + Send + Sync>;

pub struct DownloadCenter {
    pub queue: Arc<DownloadQueue>,
    pub dl: Arc<Downloader>,
    tasks: TaskManager,
    bus: EventBus,
    settings: Settings,
    audit: Option<Arc<AuditLog>>,
    timer: Mutex<Option<Arc<std::sync::atomic::AtomicBool>>>,
}

impl DownloadCenter {
    pub fn new(
        queue: Arc<DownloadQueue>,
        dl: Arc<Downloader>,
        tasks: TaskManager,
        bus: EventBus,
        settings: Settings,
        audit: Option<Arc<AuditLog>>,
    ) -> Arc<Self> {
        Arc::new(Self {
            queue,
            dl,
            tasks,
            bus,
            settings,
            audit,
            timer: Mutex::new(None),
        })
    }

    pub fn startup(self: &Arc<Self>, delay: Duration) -> Value {
        let n = self.queue.interrupt_all();
        let swept = self.dl.sweep_staging();
        if n > 0 {
            tracing::info!("{n} unfinished download(s) from the last run");
        }
        let mut view = self.view();
        if view["resumable"].as_i64().unwrap_or(0) > 0 && (self.settings)()["resume"] == "auto" {
            let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
            *self.timer.lock().unwrap() = Some(stop.clone());
            let me = self.clone();
            std::thread::spawn(move || {
                std::thread::sleep(delay);
                if !stop.load(std::sync::atomic::Ordering::SeqCst) {
                    if let Err(e) = me.resume(None) {
                        tracing::error!("Could not resume downloads: {}", e.message);
                    }
                }
            });
        } else if n > 0 {
            self.bus.emit("downloads", view.clone());
        }
        view["interrupted"] = json!(n);
        view["swept"] = json!(swept);
        view
    }

    pub fn stop(&self) {
        if let Some(t) = self.timer.lock().unwrap().take() {
            t.store(true, std::sync::atomic::Ordering::SeqCst);
        }
    }

    pub fn view(&self) -> Value {
        let idle: Vec<Value> = self
            .queue
            .groups()
            .into_iter()
            .filter(|g| {
                ["interrupted", "paused", "error"].contains(&g["state"].as_str().unwrap_or(""))
            })
            .collect();
        let resumable = idle.iter().filter(|g| g["resumable"] == true).count();
        let policy = (self.settings)()
            .get("resume")
            .cloned()
            .unwrap_or(json!("ask"));
        // files that failed, for the "Retry failed" button: the total, and up to 20 names with their reasons
        let failed: Vec<Row> = self
            .queue
            .rows()
            .into_iter()
            .filter(|r| r.state == "error")
            .collect();
        let errors: Vec<Value> = failed
            .iter()
            .take(20)
            .map(|r| json!({"group": r.group, "name": file_name(&r.path), "error": r.error}))
            .collect();
        json!({"groups": idle, "resumable": resumable, "policy": policy,
            "failed_count": failed.len(), "errors": errors})
    }

    /// Downloads currently running through the task manager, with byte progress for the header panel.
    pub fn live(&self) -> Value {
        Value::Array(self.tasks.list().into_iter().filter(|t| t["state"] == "running" && t["public"]["download"] == true).map(|t| {
            json!({"id":t["id"],"name":t["name"],"icon":t["public"]["icon"],"percent":t["public"]["percent"],
                "bytes_done":t["public"]["bytes_done"],"bytes_total":t["public"]["bytes_total"]})
        }).collect())
    }

    pub fn pause_all(&self) -> VxResult<usize> {
        let rows = self.tasks.list();
        let mut count = 0;
        for row in rows {
            if row["state"] == "running"
                && row["public"]["download"] == true
                && self.pause(row["id"].as_str().unwrap_or(""))?
            {
                count += 1;
            }
        }
        Ok(count)
    }

    pub fn resume_all(self: &Arc<Self>) -> VxResult<Value> {
        self.resume(None)
    }

    fn items(&self, group: Option<&str>, include: &[&str]) -> Vec<Item> {
        self.queue
            .resumable(group, include)
            .into_iter()
            .map(to_item)
            .collect()
    }

    /// Failed files, whether or not they could resume on their own (a failed file is simply downloaded again).
    fn failed_items(&self, group: Option<&str>) -> Vec<Item> {
        self.queue
            .rows()
            .into_iter()
            .filter(|r| r.state == "error" && group.is_none_or(|g| r.group == g))
            .map(to_item)
            .collect()
    }

    /// Finish interrupted, paused and failed downloads as one task. Returns the task, or null if none can resume.
    pub fn resume(self: &Arc<Self>, group: Option<&str>) -> VxResult<Value> {
        if let Some(g) = group {
            if !self.queue.groups().iter().any(|x| x["group"] == g) {
                return Err(VxError::not_found("Those downloads are no longer listed"));
            }
        }
        let items = self.items(group, &["interrupted", "paused", "error"]);
        if items.is_empty() {
            if group.is_some() {
                return Err(VxError::validation(
                    "These downloads cannot continue on their own. Start the install again to finish them.",
                ));
            }
            return Ok(Value::Null);
        }
        if let Some(a) = &self.audit {
            a.record("resume_downloads", &[("files", json!(items.len()))]);
        }
        let me = self.clone();
        let task = self.tasks.start("Resuming downloads", true, move |t| {
            let mut todo = Vec::new();
            for item in items {
                if is_valid(&item, false) {
                    me.queue.finish(&item.dest); // it finished after all
                } else {
                    todo.push(item);
                }
            }
            t.update(
                None,
                Some(&format!(
                    "Resuming {} file{}",
                    todo.len(),
                    if todo.len() != 1 { "s" } else { "" }
                )),
                None,
            );
            if !todo.is_empty() {
                me.dl.run(
                    &todo,
                    Some(t),
                    RunOpts {
                        label: "Resuming",
                        owner: "Resumed downloads",
                        ..Default::default()
                    },
                )?;
            }
            me.bus.emit("downloads", me.view());
            Ok(json!(todo.len()))
        });
        self.bus.emit("downloads", self.view());
        Ok(task.to_value())
    }

    /// Download the failed files again, as one task. Files that finished since then are skipped. With no group, every
    /// group's failures are retried. Returns the task, or null when nothing has failed.
    pub fn retry_failed(self: &Arc<Self>, group: Option<&str>) -> VxResult<Value> {
        if let Some(g) = group {
            if !self.queue.groups().iter().any(|x| x["group"] == g) {
                return Err(VxError::not_found("Those downloads are no longer listed"));
            }
        }
        let items = self.failed_items(group);
        if items.is_empty() {
            if group.is_some() {
                return Err(VxError::validation("None of these downloads have failed."));
            }
            return Ok(Value::Null);
        }
        if let Some(a) = &self.audit {
            a.record("retry_downloads", &[("files", json!(items.len()))]);
        }
        let me = self.clone();
        let task = self.tasks.start("Retrying downloads", true, move |t| {
            let mut todo = Vec::new();
            for item in items {
                if is_valid(&item, false) {
                    me.queue.finish(&item.dest); // it finished after all
                } else {
                    todo.push(item);
                }
            }
            t.update(
                None,
                Some(&format!(
                    "Retrying {} file{}",
                    todo.len(),
                    if todo.len() != 1 { "s" } else { "" }
                )),
                None,
            );
            let (mut downloaded, mut failed) = (0, 0);
            if !todo.is_empty() {
                let report = me.dl.run_report(
                    &todo,
                    Some(t),
                    RunOpts {
                        label: "Retrying",
                        owner: "Retried downloads",
                        ..Default::default()
                    },
                )?;
                downloaded = report.downloaded;
                failed = report.failed.len();
            }
            me.bus.emit("downloads", me.view());
            Ok(json!({"retried": todo.len(), "downloaded": downloaded, "failed_count": failed}))
        });
        self.bus.emit("downloads", self.view());
        Ok(task.to_value())
    }

    /// Stop a running download task but keep what it has (a plain Cancel throws the partial files away).
    pub fn pause(&self, task_id: &str) -> VxResult<bool> {
        let ok = self.tasks.cancel(task_id, "pause")?;
        self.bus.emit("downloads", self.view());
        Ok(ok)
    }

    /// Forget a group of downloads and delete its partial files.
    pub fn dismiss(&self, group: &str) {
        for r in self.queue.rows() {
            if r.group == group {
                let _ = std::fs::remove_file(self.dl.part_path(&Item::new(r.url, r.path)));
            }
        }
        self.queue.forget(Some(group));
        self.bus.emit("downloads", self.view());
    }
}

fn to_item(r: Row) -> Item {
    let mut i = Item::new(r.url, r.path).with_mirrors(r.mirrors);
    i.size = r.size.map(|s| s as u64);
    match r.algo.as_deref() {
        Some("sha1") => i.sha1 = r.digest,
        Some("sha256") => i.sha256 = r.digest,
        Some("sha512") => i.sha512 = r.digest,
        Some("md5") => i.md5 = r.digest,
        _ => {}
    }
    i
}

fn file_name(path: &std::path::Path) -> String {
    path.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}
