//! Shared test bits: services wired on a temp home with a fake Mojang manifest, and a raw zip writer that can lie
//! (wrong sizes, link attributes, encrypted flag, hostile names) in ways no zip library will.
#![allow(dead_code)]
use serde_json::{json, Value};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use vx_content::content::modrinth::Modrinth;
use vx_content::content::store::ContentStore;
use vx_core::context::AppContext;
use vx_game::instances::{CreateSpec, Instances};
use vx_game::launch::mojang::Mojang;
use vx_import::files::PackFiles;
use vx_import::importers::Importers;
use vx_import::zipimport::InstanceImport;

pub struct Env {
    pub _home: tempfile::TempDir,
    pub ctx: Arc<AppContext>,
    pub instances: Arc<Instances>,
    pub mojang: Arc<Mojang>,
    pub files: Arc<PackFiles>,
    pub zip: Arc<InstanceImport>,
    pub importers: Arc<Importers>,
    pub places: Arc<std::sync::Mutex<Vec<(String, PathBuf)>>>,
    pub store: Arc<ContentStore>,
    /// what the importers believe is free on the disk
    pub free: Arc<std::sync::atomic::AtomicU64>,
}

pub fn manifest(ids: &[&str]) -> Value {
    json!({"latest": {"release": "1.21.1", "snapshot": "24w40a"},
        "versions": ids.iter().map(|i| json!({"id": i, "type": "release", "url": "http://127.0.0.1:1/x.json", "releaseTime": "2024-01-01T00:00:00+00:00"})).collect::<Vec<_>>()})
}

impl Env {
    pub fn new() -> Self {
        Self::build("http://127.0.0.1:1/v2", |_| {})
    }

    pub fn build(modrinth_base: &str, configure: impl FnOnce(&mut Importers)) -> Self {
        let home = tempfile::tempdir().unwrap();
        let ctx = AppContext::create(Some(home.path().join("home"))).unwrap();
        let net = vx_net::Net::new(
            &ctx,
            Arc::new(vx_core::audit::AuditLog::new(ctx.paths.audit_file())),
        );
        std::fs::create_dir_all(ctx.paths.cache_dir()).unwrap();
        std::fs::write(
            ctx.paths.cache_dir().join("version_manifest_v2.json"),
            manifest(&["1.21.1", "1.20.1", "1.16.5", "1.12.2"]).to_string(),
        )
        .unwrap();
        let mojang = Arc::new(Mojang::new(ctx.paths.clone(), net.downloader.clone(), None));
        let instances = Arc::new(Instances::new(ctx.paths.instances_dir()));
        let paths = Arc::new(ctx.paths.clone());
        let files = Arc::new(PackFiles::new(paths.tmp_dir()));
        let mut zip = InstanceImport::new(
            paths.clone(),
            instances.clone(),
            mojang.clone(),
            files.clone(),
        );
        zip.audit = Some(Arc::new(vx_core::audit::AuditLog::new(
            ctx.paths.audit_file(),
        )));
        let store = Arc::new(ContentStore::new(instances.clone()));
        // nothing listens here: a lookup fails fast, which is the failed-lookup path
        let modrinth = Arc::new(Modrinth::new(net.api_cache.clone(), modrinth_base));
        let mut importers = Importers::new(
            paths,
            instances.clone(),
            mojang.clone(),
            store.clone(),
            modrinth,
            None,
        );
        let free = Arc::new(std::sync::atomic::AtomicU64::new(u64::MAX / 2));
        let f = free.clone();
        importers.free_bytes = Box::new(move |_| Some(f.load(std::sync::atomic::Ordering::SeqCst)));
        let places: Arc<std::sync::Mutex<Vec<(String, PathBuf)>>> = Arc::default();
        let p = places.clone();
        importers.places = Box::new(move || p.lock().unwrap().clone());
        importers.audit = Some(Arc::new(vx_core::audit::AuditLog::new(
            ctx.paths.audit_file(),
        )));
        configure(&mut importers);
        Env {
            _home: home,
            ctx,
            instances,
            mojang,
            files,
            zip: Arc::new(zip),
            importers: Arc::new(importers),
            places,
            store,
            free,
        }
    }

    /// Ids of every instance folder on disk (what "nothing was created" is measured by).
    pub fn instance_dirs(&self) -> Vec<String> {
        let mut v: Vec<String> = std::fs::read_dir(self.ctx.paths.instances_dir())
            .map(|rd| {
                rd.flatten()
                    .map(|e| e.file_name().to_string_lossy().into_owned())
                    .collect()
            })
            .unwrap_or_default();
        v.sort();
        v
    }

    pub fn tmp_leftovers(&self) -> Vec<String> {
        std::fs::read_dir(self.ctx.paths.tmp_dir())
            .map(|rd| {
                rd.flatten()
                    .map(|e| e.file_name().to_string_lossy().into_owned())
                    .filter(|n| n.starts_with("import-"))
                    .collect()
            })
            .unwrap_or_default()
    }

    pub fn existing_instance(&self, name: &str) -> Value {
        self.instances
            .create(CreateSpec {
                name: &json!(name),
                mc_version: "1.21.1",
                memory_mb: &json!(4096),
                kind: "vanilla",
                loader: "",
                loader_version: "",
                channel: "nightly",
                fast: false,
            })
            .unwrap()
    }
}

pub fn put(root: &Path, rel: &str, data: &[u8]) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, data).unwrap();
}

/// One entry of a raw zip. Defaults: stored, honest sizes and CRC.
#[derive(Clone)]
pub struct E {
    pub name: Vec<u8>,
    pub data: Vec<u8>,
    pub method: u16,
    pub flags: u16,
    pub ext_attr: u32,
    pub size: Option<u32>,
    pub csize: Option<u32>,
    pub crc: Option<u32>,
}

pub fn e(name: &str, data: &[u8]) -> E {
    E {
        name: name.as_bytes().to_vec(),
        data: data.to_vec(),
        method: 0,
        flags: 0,
        ext_attr: 0o100644 << 16,
        size: None,
        csize: None,
        crc: None,
    }
}

impl E {
    pub fn link(mut self) -> Self {
        self.ext_attr = 0o120777 << 16;
        self
    }
    pub fn flags(mut self, f: u16) -> Self {
        self.flags = f;
        self
    }
    pub fn declared(mut self, size: u32, csize: u32) -> Self {
        self.size = Some(size);
        self.csize = Some(csize);
        self
    }
    pub fn bad_crc(mut self) -> Self {
        self.crc = Some(0xdead_beef);
        self
    }
    pub fn deflated(mut self) -> Self {
        let mut enc = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::best());
        enc.write_all(&self.data).unwrap();
        let packed = enc.finish().unwrap();
        self.crc = Some(crc(&self.data));
        self.size = Some(self.data.len() as u32);
        self.data = packed;
        self.method = 8;
        self
    }
}

pub fn crc(data: &[u8]) -> u32 {
    let mut c = flate2::Crc::new();
    c.update(data);
    c.sum()
}

/// A complete zip file from raw entries.
pub fn raw_zip(entries: &[E]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut central = Vec::new();
    for en in entries {
        let offset = out.len() as u32;
        let honest_crc = if en.method == 0 { crc(&en.data) } else { 0 };
        let crc_v = en.crc.unwrap_or(honest_crc);
        let csize = en.csize.unwrap_or(en.data.len() as u32);
        let size = en.size.unwrap_or(en.data.len() as u32);
        let mut local = Vec::new();
        local.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        local.extend_from_slice(&20u16.to_le_bytes());
        local.extend_from_slice(&en.flags.to_le_bytes());
        local.extend_from_slice(&en.method.to_le_bytes());
        local.extend_from_slice(&0u16.to_le_bytes());
        local.extend_from_slice(&0x21u16.to_le_bytes());
        local.extend_from_slice(&crc_v.to_le_bytes());
        local.extend_from_slice(&(en.data.len() as u32).to_le_bytes());
        local.extend_from_slice(&(en.data.len() as u32).to_le_bytes());
        local.extend_from_slice(&(en.name.len() as u16).to_le_bytes());
        local.extend_from_slice(&0u16.to_le_bytes());
        local.extend_from_slice(&en.name);
        out.extend_from_slice(&local);
        out.extend_from_slice(&en.data);
        central.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        central.extend_from_slice(&((3u16 << 8) | 20).to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&en.flags.to_le_bytes());
        central.extend_from_slice(&en.method.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0x21u16.to_le_bytes());
        central.extend_from_slice(&crc_v.to_le_bytes());
        central.extend_from_slice(&csize.to_le_bytes());
        central.extend_from_slice(&size.to_le_bytes());
        central.extend_from_slice(&(en.name.len() as u16).to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&en.ext_attr.to_le_bytes());
        central.extend_from_slice(&offset.to_le_bytes());
        central.extend_from_slice(&en.name);
    }
    let cd_offset = out.len() as u32;
    out.extend_from_slice(&central);
    out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&(central.len() as u32).to_le_bytes());
    out.extend_from_slice(&cd_offset.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out
}

pub fn good_instance() -> Vec<E> {
    vec![
        e(
            "instance.json",
            json!({"name": "Backup", "mc_version": "1.21.1", "loader": "", "memory_mb": 3072})
                .to_string()
                .as_bytes(),
        ),
        e("minecraft/mods/a.jar", b"PK-not-really-a-jar"),
        e("minecraft/options.txt", b"fov:90\n"),
        e("minecraft/saves/World/level.dat", b"lvl"),
    ]
}
