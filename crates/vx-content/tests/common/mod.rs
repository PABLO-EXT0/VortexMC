//! Shared test bits (worldfx.py / worldmovefx.py): a fake clock, worlds on disk, the services wired with fakes.
#![allow(dead_code, clippy::too_many_arguments)]
use flate2::{write::GzEncoder, Compression};
use serde_json::{json, Value};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use vx_content::backups::Backups;
use vx_content::world_transfer::WorldTransfer;
use vx_content::world_trash::WorldTrash;
use vx_content::worlds::Worlds;
use vx_core::audit::AuditLog;
use vx_core::events::EventBus;
use vx_core::nbt::{self, Compound, Tag};
use vx_core::paths::Paths;
use vx_core::tasks::Task;
use vx_game::instances::{CreateSpec, Instances};

pub const DAY: f64 = 86400.0;
pub const T0: f64 = 1_800_000_000.0;

#[derive(Clone)]
pub struct Clock(pub Arc<AtomicU64>);
impl Clock {
    pub fn new() -> Self {
        Clock(Arc::new(AtomicU64::new(T0.to_bits())))
    }
    pub fn now(&self) -> f64 {
        f64::from_bits(self.0.load(Ordering::SeqCst))
    }
    pub fn advance(&self, s: f64) {
        self.0.store((self.now() + s).to_bits(), Ordering::SeqCst)
    }
}

pub fn gz(data: &[u8]) -> Vec<u8> {
    let mut e = GzEncoder::new(Vec::new(), Compression::default());
    e.write_all(data).unwrap();
    e.finish().unwrap()
}

pub fn level(title: &str, version: &str, data_version: i32, modded: bool) -> Vec<u8> {
    let mut v = Compound::default();
    v.insert("Name", Tag::String(version.into()));
    v.insert("Id", Tag::Int(data_version));
    let mut d = Compound::default();
    d.insert("LevelName", Tag::String(title.into()));
    d.insert("LastPlayed", Tag::Long(1_700_000_000_000));
    d.insert("GameType", Tag::Int(0));
    d.insert("DataVersion", Tag::Int(data_version));
    d.insert("Version", Tag::Compound(v));
    if modded {
        d.insert("WasModded", Tag::Byte(1));
    }
    let mut root = Compound::default();
    root.insert("Data", Tag::Compound(d));
    gz(&nbt::dumps("", &root).unwrap())
}

pub struct Env {
    pub _tmp: tempfile::TempDir,
    pub paths: Arc<Paths>,
    pub cfg: Arc<Mutex<Value>>,
    pub clock: Clock,
    pub audit: Arc<AuditLog>,
    pub active: Arc<Mutex<Vec<String>>>,
    pub same: Arc<AtomicBool>,
    pub free: Arc<AtomicU64>,
    pub notices: Arc<Mutex<Vec<(String, String, String)>>>,
    pub jars: Arc<Mutex<std::collections::HashMap<String, PathBuf>>>,
    pub instances: Arc<Instances>,
    pub worlds: Arc<Worlds>,
    pub backups: Arc<Backups>,
    pub trash: Arc<WorldTrash>,
    pub transfer: WorldTransfer,
    pub a: Value,
    pub b: Value,
}

pub fn new_instance(i: &Instances, name: &str) -> Value {
    i.create(CreateSpec {
        name: &json!(name),
        mc_version: "1.21.4",
        memory_mb: &json!(4096),
        kind: "vanilla",
        loader: "",
        loader_version: "",
        channel: "nightly",
        fast: false,
    })
    .unwrap()
}

impl Env {
    pub fn new() -> Self {
        let tmp = tempfile::tempdir().unwrap();
        let paths = Arc::new(Paths::new(tmp.path().join("home")));
        paths.ensure().unwrap();
        let cfg = Arc::new(Mutex::new(json!({"keep_days": 7, "max_gb": 50})));
        let clock = Clock::new();
        let audit = Arc::new(AuditLog::new(paths.audit_file()));
        let active: Arc<Mutex<Vec<String>>> = Arc::default();
        let same = Arc::new(AtomicBool::new(true));
        let free = Arc::new(AtomicU64::new(1 << 40));
        let notices: Arc<Mutex<Vec<(String, String, String)>>> = Arc::default();
        let jars: Arc<Mutex<std::collections::HashMap<String, PathBuf>>> = Arc::default();
        let instances = Arc::new(Instances::new(paths.instances_dir()));
        let act = |a: &Arc<Mutex<Vec<String>>>| -> Arc<dyn Fn(&str) -> bool + Send + Sync> {
            let a = a.clone();
            Arc::new(move |i: &str| a.lock().unwrap().iter().any(|x| x == i))
        };
        let worlds = Arc::new(Worlds::new(instances.clone(), act(&active)));
        let backups = Arc::new(Backups::new(
            paths.clone(),
            instances.clone(),
            worlds.clone(),
            act(&active),
        ));
        let c2 = cfg.clone();
        let mut t = WorldTrash::new(
            paths.clone(),
            instances.clone(),
            audit.clone(),
            move || c2.lock().unwrap().clone(),
            None,
            act(&active),
        );
        let (ck, sm) = (clock.clone(), same.clone());
        t.clock = Box::new(move || ck.now());
        t.same_volume = Box::new(move |_, _| sm.load(Ordering::SeqCst));
        let n2 = notices.clone();
        *t.notify.lock().unwrap() = Some(Box::new(move |title, _b, tone, key, _from| {
            n2.lock()
                .unwrap()
                .push((title.into(), tone.into(), key.into()))
        }));
        let trash = Arc::new(t);
        let j2 = jars.clone();
        let mut transfer = WorldTransfer::new(
            instances.clone(),
            worlds.clone(),
            trash.clone(),
            backups.clone(),
            audit.clone(),
            act(&active),
            move |mc| {
                j2.lock()
                    .unwrap()
                    .get(mc)
                    .cloned()
                    .ok_or_else(|| vx_core::VxError::not_found("no jar"))
            },
        );
        let (sm2, fr, ck2) = (same.clone(), free.clone(), clock.clone());
        transfer.same_volume = Box::new(move |_, _| sm2.load(Ordering::SeqCst));
        transfer.free_space = Box::new(move |_| fr.load(Ordering::SeqCst));
        transfer.clock = Box::new(move || ck2.now());
        let a = new_instance(&instances, "Alpha");
        let b = new_instance(&instances, "Beta");
        Env {
            _tmp: tmp,
            paths,
            cfg,
            clock,
            audit,
            active,
            same,
            free,
            notices,
            jars,
            instances,
            worlds,
            backups,
            trash,
            transfer,
            a,
            b,
        }
    }

    pub fn saves(&self, inst: &Value) -> PathBuf {
        self.instances
            .game_dir(inst["id"].as_str().unwrap())
            .unwrap()
            .join("saves")
    }

    pub fn world(
        &self,
        inst: &Value,
        folder: &str,
        size: usize,
        title: &str,
        version: &str,
        dv: i32,
        modded: bool,
    ) -> PathBuf {
        let w = self.saves(inst).join(folder);
        std::fs::create_dir_all(w.join("region")).unwrap();
        std::fs::write(w.join("level.dat"), level(title, version, dv, modded)).unwrap();
        std::fs::write(w.join("region").join("r.0.0.mca"), vec![1u8; size]).unwrap();
        std::fs::write(w.join("session.lock"), b"x").unwrap();
        w
    }

    pub fn w(&self, inst: &Value, folder: &str) -> PathBuf {
        self.world(inst, folder, 5000, "My World", "1.21.4", 4189, false)
    }

    pub fn id(inst: &Value) -> String {
        inst["id"].as_str().unwrap().to_string()
    }
    pub fn set_active(&self, id: &str) {
        self.active.lock().unwrap().push(id.to_string())
    }
    pub fn task(&self) -> Arc<Task> {
        Task::detached("t", EventBus::new())
    }
}

pub fn rd(p: &Path) -> Value {
    serde_json::from_slice(&std::fs::read(p).unwrap()).unwrap()
}
