//! Builds a modded game: fetch, stage, compile, install (horizon_pipeline.py). Only `native` may call this, after the
//! trust gate. Everything lands under `<data>/horizon/native/`. The base build and its prepared resources are read,
//! never written: a failed or cancelled build leaves a `.partial` that is deleted, and the base still plays. Crates
//! download first, then every compile runs with Cargo offline.

use crate::build::{hooks_in, locked_crates_only, Plan, HOOKS_FILE, MIXINS_DEFAULT, RECORD};
use crate::buildenv::{
    parse_progress, require_room, run_tool, scrubbed_env, tree_bytes, LogSink, ToolRun,
    MAX_BUILD_BYTES, MAX_STEP_SECONDS,
};
use crate::bundle::{unpack_native, MIXIN};
use crate::profiles::{cargo_for, culprits, MAX_TRIES};
use crate::toolchain::{Toolchain, ToolchainManager, VERSION};
use crate::{list_dir, name_of, Span, EXE};
use regex::Regex;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex};
use vx_core::fsutil::{write_bytes, write_json};
use vx_core::security::{hash_file, safe_extract};
use vx_core::{VxError, VxResult};
use vx_net::downloader::{Downloader, Item};

pub const HORIZON_REPO: &str = "horizon-rust/horizon";
pub const MIXINS_REPO: &str = "horizon-rust/horizon-mixins";
pub const ARCHIVE: &str = "https://codeload.github.com/{repo}/tar.gz/{commit}";
pub const FEATURES: &str = "horizon-client/mods";
pub const SPARE_BUILDS: usize = 3;
pub const MAX_TARGET_BYTES: u64 = 30 * 1024 * 1024 * 1024;
static PIN_LINE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"(?m)^(\s*horizon_revision\s*=\s*)"[0-9a-f]{40}""#).unwrap());

fn own_files() -> HashSet<String> {
    [
        format!("horizon-client{EXE}"),
        "Horizon.app".into(),
        RECORD.into(),
        "native-data".into(),
        ".installed".into(),
        "vortexmc-build.json".into(),
    ]
    .into_iter()
    .collect()
}

#[derive(Debug, Clone)]
pub struct Layout {
    pub root: PathBuf,
}

macro_rules! dirs {
    ($($n:ident),*) => { impl Layout { $(pub fn $n(&self) -> PathBuf { self.root.join(stringify!($n)) })* } };
}
dirs!(rust, cargo, source, tools, stage, target, versions, tmp, home, inputs, incoming);

impl Layout {
    pub fn fresh(&self) -> PathBuf {
        self.root.join("stage.new")
    }
    pub fn log(&self) -> PathBuf {
        self.root.join("build.log")
    }
}

/// Cargo reads .cargo/config.toml in every folder above where it starts, whatever CARGO_HOME says: start at the root.
pub fn anchor(path: &Path) -> PathBuf {
    vx_core::security::resolve(path)
        .ancestors()
        .last()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("/"))
}

/// Only changed files are written: Cargo goes by file times, so unchanged crates stay compiled.
pub fn sync(source: &Path, target: &Path) -> VxResult<()> {
    std::fs::create_dir_all(target).map_err(|e| crate::fs_err(&e, target))?;
    let mut wanted = HashSet::new();
    copy_changed(source, target, Path::new(""), &mut wanted)?;
    remove_extra(source, target, Path::new(""), &wanted);
    Ok(())
}

fn copy_changed(
    src_root: &Path,
    dst_root: &Path,
    rel: &Path,
    wanted: &mut HashSet<PathBuf>,
) -> VxResult<()> {
    let folder = src_root.join(rel);
    std::fs::create_dir_all(dst_root.join(rel)).map_err(|e| crate::fs_err(&e, dst_root))?;
    for p in list_dir(&folder) {
        let r = rel.join(name_of(&p));
        let meta = match std::fs::symlink_metadata(&p) {
            Ok(m) => m,
            Err(_) => continue,
        };
        if meta.is_dir() {
            copy_changed(src_root, dst_root, &r, wanted)?;
            continue;
        }
        wanted.insert(r.clone());
        if meta.file_type().is_symlink() {
            continue;
        }
        let dst = dst_root.join(&r);
        let same = std::fs::metadata(&dst).is_ok_and(|d| d.is_file() && d.len() == meta.len())
            && std::fs::read(&dst).ok() == std::fs::read(&p).ok();
        if !same {
            std::fs::copy(&p, &dst).map_err(|e| crate::fs_err(&e, &p))?;
        }
    }
    Ok(())
}

fn remove_extra(src_root: &Path, dst_root: &Path, rel: &Path, wanted: &HashSet<PathBuf>) {
    let folder = dst_root.join(rel);
    for p in list_dir(&folder) {
        let r = rel.join(name_of(&p));
        match std::fs::symlink_metadata(&p) {
            Ok(m) if m.is_dir() => {
                if src_root.join(&r).is_dir() {
                    remove_extra(src_root, dst_root, &r, wanted);
                } else {
                    crate::rmtree(&p);
                }
            }
            Ok(_) if !wanted.contains(&r) => {
                let _ = std::fs::remove_file(&p);
            }
            _ => {}
        }
    }
}

/// A mod on the hook points was tested on another commit: horizon-mixins refuses it unless its pin names this one.
pub fn repin(bundle: &Path, commit: &str) -> VxResult<()> {
    let manifest = bundle.join(MIXIN);
    let text = std::fs::read_to_string(&manifest).map_err(|e| crate::fs_err(&e, &manifest))?;
    let out = PIN_LINE.replace_all(&text, |c: &regex::Captures| {
        format!("{}\"{commit}\"", &c[1])
    });
    write_bytes(&manifest, out.as_bytes())
}

type CommitTree = Box<dyn Fn(&str, &str, &Path) -> VxResult<PathBuf> + Send + Sync>;

pub struct Builder {
    pub at: Layout,
    pub dl: Arc<Downloader>,
    pub toolchains: Arc<ToolchainManager>,
    pub archive_url: String,
    /// tests put unpacked sources in place instead of downloading GitHub's archives
    #[doc(hidden)]
    pub commit_tree_hook: Mutex<Option<CommitTree>>,
}

/// The pax global header's `comment` (what `git archive` writes) and the first member's top folder.
pub fn archive_identity(archive: &Path) -> Result<(String, String), String> {
    let f = std::fs::File::open(archive).map_err(|e| e.to_string())?;
    let mut t = tar::Archive::new(flate2::read::GzDecoder::new(f));
    let mut said = String::new();
    for entry in t.entries().map_err(|e| e.to_string())? {
        let mut entry = entry.map_err(|e| e.to_string())?;
        if entry.header().entry_type() == tar::EntryType::XGlobalHeader {
            let mut body = Vec::new();
            entry.read_to_end(&mut body).map_err(|e| e.to_string())?;
            for (k, v) in pax_records(&body) {
                if k == "comment" {
                    said = v;
                }
            }
            continue;
        }
        let name = entry
            .path()
            .map_err(|e| e.to_string())?
            .to_string_lossy()
            .replace('\\', "/");
        let top = name.split('/').next().unwrap_or("").to_string();
        return Ok((said, top));
    }
    Ok((said, String::new()))
}

/// `<len> <key>=<value>\n` records.
fn pax_records(body: &[u8]) -> Vec<(String, String)> {
    let (mut out, mut at) = (Vec::new(), 0usize);
    while at < body.len() {
        let Some(sp) = body[at..].iter().position(|b| *b == b' ') else {
            break;
        };
        let Ok(len) = std::str::from_utf8(&body[at..at + sp])
            .unwrap_or("x")
            .parse::<usize>()
        else {
            break;
        };
        if len == 0 || at + len > body.len() {
            break;
        }
        let rec = String::from_utf8_lossy(&body[at + sp + 1..at + len])
            .trim_end_matches('\n')
            .to_string();
        if let Some((k, v)) = rec.split_once('=') {
            out.push((k.into(), v.into()));
        }
        at += len;
    }
    out
}

impl Builder {
    pub fn new(root: PathBuf, dl: Arc<Downloader>, toolchains: Arc<ToolchainManager>) -> Self {
        Self {
            at: Layout { root },
            dl,
            toolchains,
            archive_url: ARCHIVE.into(),
            commit_tree_hook: Mutex::new(None),
        }
    }

    pub fn env(
        &self,
        chain: &Toolchain,
        network: bool,
        extra: &[(&str, String)],
    ) -> VxResult<HashMap<String, String>> {
        for f in [self.at.home(), self.at.tmp()] {
            std::fs::create_dir_all(&f).map_err(|e| crate::fs_err(&e, &f))?;
        }
        Ok(scrubbed_env(
            &self.at.home(),
            &self.at.tmp(),
            &self.at.cargo(),
            chain,
            network,
            None,
            extra,
        ))
    }

    /// GitHub's archive of one commit, unpacked once. The archive itself must say it is that commit: its top folder
    /// and the id `git archive` writes in its header. Links are dropped.
    pub fn commit_tree(
        &self,
        repo: &str,
        commit: &str,
        folder: &Path,
        task: &Span,
    ) -> VxResult<PathBuf> {
        if let Some(h) = self.commit_tree_hook.lock().unwrap().as_ref() {
            return h(repo, commit, folder);
        }
        let done = folder.join(".vortex-commit");
        if std::fs::read(&done).is_ok_and(|b| String::from_utf8_lossy(&b).trim() == commit) {
            return Ok(folder.to_path_buf());
        }
        let archive = self.at.tmp().join(format!("{commit}.tar.gz"));
        let partial = folder
            .parent()
            .unwrap_or(folder)
            .join(format!(".{}.partial", name_of(folder)));
        crate::rmtree(&partial);
        std::fs::create_dir_all(&partial).map_err(|e| crate::fs_err(&e, &partial))?;
        let url = self
            .archive_url
            .replace("{repo}", repo)
            .replace("{commit}", commit);
        let label = repo.split('/').nth(1).unwrap_or(repo).to_string();
        self.dl.run(
            &[Item::new(url, &archive)],
            Some(task.task),
            task.run_opts(&label, 0.0, 1.0, true),
        )?;
        task.check_cancelled()?;
        let (said, top) = archive_identity(&archive)
            .map_err(|e| VxError::error(format!("The source of {repo} could not be read: {e}")))?;
        if said != commit || !top.ends_with(&format!("-{commit}")) {
            let _ = std::fs::remove_file(&archive);
            return Err(VxError::validation(format!(
                "GitHub's archive of {repo} is not commit {}, so it was refused.",
                crate::cut(commit, 7)
            )));
        }
        safe_extract(&archive, &partial)?;
        let _ = std::fs::remove_file(&archive);
        let tree = partial.join(&top);
        drop_links(&tree);
        write_bytes(&tree.join(".vortex-commit"), commit.as_bytes())?;
        write_bytes(&tree.join(".horizon-revision"), commit.as_bytes())?;
        crate::rmtree(folder);
        std::fs::rename(&tree, folder).map_err(|e| crate::fs_err(&e, &tree))?;
        crate::rmtree(&partial);
        Ok(folder.to_path_buf())
    }

    /// horizon-mixins at the commit the mods name, built once. It runs only on the mods' manifests and source.
    pub fn mixin_tool(
        &self,
        chain: &Toolchain,
        revision: &str,
        task: &Span,
        sink: &LogSink,
    ) -> VxResult<PathBuf> {
        let short = crate::cut(revision, 12);
        let root = self.at.tools().join(&short);
        let binary = root.join("bin").join(format!("horizon-mixins{EXE}"));
        if binary.is_file() {
            return Ok(binary);
        }
        let source = self.commit_tree(
            crate::pipeline::MIXINS_REPO,
            revision,
            &self.at.tools().join(format!("src-{short}")),
            task,
        )?;
        task.update(None, Some("Building horizon-mixins"));
        let env = self.env(
            chain,
            true,
            &[(
                "CARGO_TARGET_DIR",
                self.at
                    .tools()
                    .join("target")
                    .to_string_lossy()
                    .into_owned(),
            )],
        )?;
        let s = |p: &Path| p.to_string_lossy().into_owned();
        run_tool(
            &[
                s(&chain.cargo()),
                "install".into(),
                "--locked".into(),
                "--path".into(),
                s(&source.join("crates").join("horizon-mixins-cli")),
                "--root".into(),
                s(&root),
            ],
            task,
            self.tool_run(
                "Building horizon-mixins",
                &env,
                &anchor(&source),
                sink,
                None,
            ),
        )?;
        if !binary.is_file() {
            return Err(VxError::error("horizon-mixins did not build"));
        }
        Ok(binary)
    }

    fn tool_run<'a>(
        &'a self,
        what: &'a str,
        env: &'a HashMap<String, String>,
        cwd: &'a Path,
        sink: &'a LogSink,
        on_line: Option<&'a (dyn Fn(&str) + Sync)>,
    ) -> ToolRun<'a> {
        ToolRun {
            what,
            env,
            cwd,
            sink,
            watch: &self.at.root,
            on_line,
            max_seconds: MAX_STEP_SECONDS,
            max_bytes: MAX_BUILD_BYTES,
        }
    }

    /// Each file is copied, hashed again, and unpacked from that copy. The mod the player confirmed is what compiles,
    /// even if the file in the instance folder changes while this runs.
    pub fn take_mods(&self, plan: &Plan, mods: &[Value]) -> VxResult<()> {
        for f in [self.at.incoming(), self.at.inputs()] {
            crate::rmtree(&f);
            std::fs::create_dir_all(&f).map_err(|e| crate::fs_err(&e, &f))?;
        }
        for m in mods {
            let id = crate::pystr(&m["id"]);
            let copy = self.at.inputs().join(format!("{id}.hnmod"));
            let src = PathBuf::from(crate::pystr(&m["path"]));
            std::fs::copy(&src, &copy).map_err(|e| crate::fs_err(&e, &src))?;
            if hash_file(&copy, "sha256").map_err(|e| crate::fs_err(&e, &copy))?
                != crate::pystr(&m["sha256"])
            {
                return Err(VxError::validation(format!(
                    "{id} changed after you confirmed it. Review the mods again."
                )));
            }
            let work = self.at.inputs().join(&id);
            unpack_native(&copy, &work)?;
            let bundle = self.at.incoming().join(&id);
            let from = work.join("mixins").join(&id);
            std::fs::rename(&from, &bundle).map_err(|e| crate::fs_err(&e, &from))?;
            repin(&bundle, &plan.commit)?;
        }
        Ok(())
    }

    fn toml_of(path: &Path) -> Option<Value> {
        let text = std::fs::read_to_string(path).ok()?;
        crate::bundle::toml_value(text.as_bytes(), "").ok()
    }

    /// Does this Horizon revision define `[profile.fast]`? Without it there is only `release`.
    pub fn has_fast(stage: &Path) -> bool {
        Self::toml_of(&stage.join("Cargo.toml"))
            .is_some_and(|d| d["profile"].is_object() && d["profile"].get("fast").is_some())
    }

    pub fn has_mods_feature(stage: &Path) -> bool {
        Self::toml_of(
            &stage
                .join("crates")
                .join("horizon-client")
                .join("Cargo.toml"),
        )
        .is_some_and(|d| {
            d["features"]
                .as_object()
                .is_some_and(|f| f.contains_key("mods"))
        })
    }

    pub fn compile_command(
        &self,
        chain: &Toolchain,
        stage: &Path,
        profile: &str,
        configs: &[String],
    ) -> Vec<String> {
        let s = |p: &Path| p.to_string_lossy().into_owned();
        let mut command = vec![
            s(&chain.cargo()),
            "build".into(),
            "--locked".into(),
            "--offline".into(),
        ];
        let config = stage.join(".cargo").join("config.toml");
        if config.is_file() {
            command.extend(["--config".into(), s(&config)]);
        }
        command.extend(configs.iter().cloned());
        command.extend([
            "--manifest-path".into(),
            s(&stage.join("Cargo.toml")),
            "--profile".into(),
            profile.into(),
        ]);
        if Self::has_mods_feature(stage) {
            command.extend(["--features".into(), FEATURES.into()]);
        }
        command.extend([
            "-p".into(),
            "horizon-client".into(),
            "--bin".into(),
            "horizon-client".into(),
        ]);
        command
    }

    /// The whole path. On any failure the partial version is gone and nothing else changed.
    pub fn build(
        &self,
        plan: &Plan,
        base_dir: &Path,
        base: &Value,
        task: &Span,
        sink: &LogSink,
    ) -> VxResult<PathBuf> {
        let started = std::time::Instant::now();
        require_room(&self.at.root, plan.estimate["bytes"].as_u64().unwrap_or(0))?;
        task.step(Some(0.08), Some("Getting Rust"), "rust");
        let chain = self.toolchains.install(&task.sub(0.08, 0.25))?;
        task.step(
            Some(0.25),
            Some(&format!("Getting Horizon {}", crate::cut(&plan.commit, 7))),
            "source",
        );
        let source = self.commit_tree(
            HORIZON_REPO,
            &plan.commit,
            &self.at.source().join(&plan.commit),
            &task.sub(0.25, 0.33),
        )?;
        self.check_hooks(&source, plan)?;
        task.step(Some(0.33), Some("Getting horizon-mixins"), "tool");
        let mixins = if plan.mixins.is_empty() {
            MIXINS_DEFAULT
        } else {
            &plan.mixins
        };
        let tool = self.mixin_tool(&chain, mixins, &task.sub(0.33, 0.4), sink)?;
        task.step(Some(0.4), Some("Downloading Horizon's crates"), "crates");
        let s = |p: &Path| p.to_string_lossy().into_owned();
        let env = self.env(&chain, true, &[])?;
        run_tool(
            &[
                s(&chain.cargo()),
                "fetch".into(),
                "--locked".into(),
                "--manifest-path".into(),
                s(&source.join("Cargo.toml")),
            ],
            task,
            self.tool_run(
                "Downloading Horizon's crates",
                &env,
                &anchor(&source),
                sink,
                None,
            ),
        )?;
        let (mut mods, mut left): (Vec<Value>, Vec<Value>) = (plan.mods.clone(), vec![]);
        let foreign: HashSet<String> = plan
            .foreign
            .iter()
            .map(|f| crate::pystr(&f["id"]))
            .collect();
        let mut folder = String::new();
        for attempt in 0..MAX_TRIES {
            match self.apply_and_compile(plan, &source, &chain, &tool, &mods, task, sink) {
                Ok(f) => {
                    folder = f;
                    break;
                }
                Err(e) if e.code == "cancelled" || e.code == "build_refused" => return Err(e),
                Err(e) => {
                    let out = if plan.isolate && attempt < MAX_TRIES - 1 {
                        let mut text = vec![e.message.clone()];
                        text.extend(sink.lines());
                        culprits(&text.join("\n"), &mods, &foreign)
                    } else {
                        vec![]
                    };
                    if out.is_empty() {
                        return Err(e);
                    }
                    let names = out
                        .iter()
                        .map(|o| crate::pystr(&o["id"]))
                        .collect::<Vec<_>>()
                        .join(", ");
                    sink.write(&format!("Leaving out {names} and trying again."));
                    task.step(
                        Some(0.48),
                        Some(&format!("Leaving out {names} and trying again")),
                        "mixins",
                    );
                    for o in &out {
                        for m in mods.iter().filter(|m| m["id"] == o["id"]) {
                            let mut m = m.clone();
                            m["reason"] = o["reason"].clone();
                            left.push(m);
                        }
                    }
                    let gone: HashSet<String> =
                        out.iter().map(|o| crate::pystr(&o["id"])).collect();
                    mods.retain(|m| !gone.contains(&crate::pystr(&m["id"])));
                }
            }
        }
        task.step(Some(0.97), Some("Installing the modded game"), "install");
        let binary = self
            .at
            .target()
            .join(&folder)
            .join(format!("horizon-client{EXE}"));
        if !binary.is_file() {
            return Err(VxError::error("The build finished without a game program"));
        }
        let seconds = started.elapsed().as_secs_f64().round() as i64;
        self.install(
            plan, &binary, base_dir, base, &mods, &left, &folder, seconds,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn apply_and_compile(
        &self,
        plan: &Plan,
        source: &Path,
        chain: &Toolchain,
        tool: &Path,
        mods: &[Value],
        task: &Span,
        sink: &LogSink,
    ) -> VxResult<String> {
        let s = |p: &Path| p.to_string_lossy().into_owned();
        task.step(Some(0.48), Some("Applying the mods"), "mixins");
        self.take_mods(plan, mods)?;
        crate::rmtree(&self.at.fresh());
        let env = self.env(chain, false, &[])?;
        run_tool(
            &[
                s(tool),
                "apply".into(),
                "--workspace".into(),
                s(source),
                "--mods".into(),
                s(&self.at.incoming()),
                "--out".into(),
                s(&self.at.fresh()),
            ],
            task,
            self.tool_run("Applying the mods", &env, &anchor(source), sink, None),
        )?;
        sync(&self.at.fresh(), &self.at.stage())?;
        crate::rmtree(&self.at.fresh());
        if plan.crates {
            let read = |p: PathBuf| std::fs::read_to_string(&p).map_err(|e| crate::fs_err(&e, &p));
            let extra = locked_crates_only(
                &read(source.join("Cargo.lock"))?,
                &read(self.at.stage().join("Cargo.lock"))?,
            )?;
            if !extra.is_empty() {
                return Err(VxError::validation(format!(
                    "A mod's crate needs packages Horizon does not ship: {}",
                    extra.iter().take(8).cloned().collect::<Vec<_>>().join(", ")
                )));
            }
        }
        let (folder, configs) = cargo_for(&plan.profile, Self::has_fast(&self.at.stage()));
        self.compile(chain, folder, &configs, task, sink)?;
        Ok(folder.to_string())
    }

    fn check_hooks(&self, source: &Path, plan: &Plan) -> VxResult<()> {
        if plan.hooks == 0 {
            return Ok(());
        }
        let have = std::fs::read_to_string(source.join(HOOKS_FILE))
            .ok()
            .and_then(|t| hooks_in(&t));
        if let Some(have) = have.filter(|h| *h < plan.hooks) {
            return Err(VxError::error(format!(
                "These mods need Horizon's hook points version {}; commit {} has {have}. Update Horizon first.",
                plan.hooks,
                crate::cut(&plan.commit, 7)
            )));
        }
        Ok(())
    }

    fn compile(
        &self,
        chain: &Toolchain,
        profile: &str,
        configs: &[String],
        task: &Span,
        sink: &LogSink,
    ) -> VxResult<()> {
        let seen = Mutex::new((String::new(), 0u64, 0u64));
        let line = |text: &str| {
            let Some((krate, counts)) = parse_progress(text) else {
                return;
            };
            let mut s = seen.lock().unwrap();
            if let Some(c) = krate {
                s.0 = c;
            }
            if let Some((d, t)) = counts {
                s.1 = d;
                s.2 = t;
            }
            let fraction = (s.2 > 0).then(|| 0.5 + 0.47 * s.1 as f64 / s.2 as f64);
            let counted = if s.2 > 0 {
                format!(" ({} of {})", s.1, s.2)
            } else {
                String::new()
            };
            let name = if s.0.is_empty() {
                "the game".to_string()
            } else {
                s.0.clone()
            };
            task.update(fraction, Some(&format!("Compiling {name}{counted}")));
        };
        task.step(Some(0.5), Some("Compiling the game"), "compile");
        let env = self.env(
            chain,
            false,
            &[(
                "CARGO_TARGET_DIR",
                self.at.target().to_string_lossy().into_owned(),
            )],
        )?;
        let command = self.compile_command(chain, &self.at.stage(), profile, configs);
        run_tool(
            &command,
            task,
            self.tool_run(
                "Compiling the game",
                &env,
                &anchor(&self.at.stage()),
                sink,
                Some(&line),
            ),
        )
    }

    /// A new version beside the base: its programs copied, the built game in place of its own, the record last.
    #[allow(clippy::too_many_arguments)]
    pub fn install(
        &self,
        plan: &Plan,
        binary: &Path,
        base_dir: &Path,
        base: &Value,
        mods: &[Value],
        left: &[Value],
        cargo_profile: &str,
        seconds: i64,
    ) -> VxResult<PathBuf> {
        let versions = self.at.versions();
        let (partial, final_) = (
            versions.join(format!(".{}.partial", plan.version)),
            versions.join(&plan.version),
        );
        crate::rmtree(&partial);
        std::fs::create_dir_all(&partial).map_err(|e| crate::fs_err(&e, &partial))?;
        let own = own_files();
        let r = (|| {
            for item in list_dir(base_dir) {
                let n = name_of(&item);
                if own.contains(&n) {
                    continue;
                }
                if item.is_dir() {
                    crate::runtime::copy_tree(&item, &partial.join(&n), true)?;
                } else {
                    std::fs::copy(&item, partial.join(&n)).map_err(|e| crate::fs_err(&e, &item))?;
                }
            }
            std::fs::copy(binary, partial.join(name_of(binary)))
                .map_err(|e| crate::fs_err(&e, binary))?;
            let in_build: HashSet<String> = mods.iter().map(|m| crate::pystr(&m["id"])).collect();
            let pick = |m: &Value, keys: &[&str]| {
                Value::Object(
                    keys.iter()
                        .map(|k| (k.to_string(), m[*k].clone()))
                        .collect(),
                )
            };
            write_json(
                &partial.join(RECORD),
                &json!({
                    "base": base["id"], "base_title": base.get("title").cloned().unwrap_or(json!("")), "horizon": plan.commit,
                    "horizon_mixins": plan.mixins, "rust": VERSION, "profile": plan.profile, "cargo_profile": cargo_profile,
                    "target": "client", "hooks": if plan.hooks != 0 { json!(plan.hooks) } else { Value::Null },
                    "strategy": plan.strategy, "seconds": seconds, "first": plan.case == "first",
                    "foreign": plan.foreign.iter().filter(|f| in_build.contains(&crate::pystr(&f["id"]))).cloned().collect::<Vec<_>>(),
                    "mods": mods.iter().map(|m| pick(m, &["id", "version", "sha256"])).collect::<Vec<_>>(),
                    "left_out": left.iter().map(|m| pick(m, &["id", "version", "sha256", "reason"])).collect::<Vec<_>>(),
                }),
                false,
            )?;
            write_bytes(&partial.join(".installed"), b"")?;
            // the old build stays until the new one is in place
            let old = versions.join(format!(".{}.old", plan.version));
            crate::rmtree(&old);
            let moved = final_.exists();
            if moved {
                std::fs::rename(&final_, &old).map_err(|e| crate::fs_err(&e, &final_))?;
            }
            if let Err(e) = std::fs::rename(&partial, &final_) {
                if moved {
                    let _ = std::fs::rename(&old, &final_);
                }
                return Err(crate::fs_err(&e, &partial));
            }
            crate::rmtree(&old);
            Ok(())
        })();
        crate::rmtree(&partial);
        r.map(|_| final_)
    }

    /// Builds an instance plays stay, with the newest few, so turning a mod back on needs no compile.
    pub fn prune(&self, keep: &HashSet<String>) {
        let versions = self.at.versions();
        if !versions.is_dir() {
            return;
        }
        let mtime = |d: &Path| {
            std::fs::metadata(d.join(".installed"))
                .and_then(|m| m.modified())
                .map(|t| {
                    t.duration_since(std::time::UNIX_EPOCH)
                        .map(|d| d.as_secs_f64())
                        .unwrap_or(0.0)
                })
                .unwrap_or(0.0)
        };
        let mut spare: Vec<PathBuf> = list_dir(&versions)
            .into_iter()
            .filter(|d| d.is_dir() && !keep.contains(&name_of(d)) && !name_of(d).starts_with('.'))
            .collect();
        spare.sort_by(|a, b| {
            mtime(b)
                .partial_cmp(&mtime(a))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        for old in spare.iter().skip(SPARE_BUILDS) {
            crate::rmtree(old);
        }
        if self.at.target().is_dir() && tree_bytes(&self.at.target()) > MAX_TARGET_BYTES {
            tracing::info!("Clearing the compile cache: it is over its limit");
            crate::rmtree(&self.at.target());
        }
    }
}

fn drop_links(dir: &Path) {
    for p in list_dir(dir) {
        if crate::is_link(&p) {
            let _ = std::fs::remove_file(&p);
        } else if p.is_dir() {
            drop_links(&p);
        }
    }
}
