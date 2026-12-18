//! The install task. It resolves the add-on and its required dependencies, downloads and hash-checks every file into a
//! staging folder, and only then moves them in and removes the older version of the same project. A failed download
//! leaves the folder as it was. A downgrade is the same path: the older jar goes in and the newer one is removed.

use super::files::{self, fs_err};
use super::record::{self, Record};
use super::{Addons, Target};
use serde_json::{json, Value};
use std::collections::HashSet;
use std::path::Path;
use vx_content::content::source::Source;
use vx_content::content::types::{check_ref, pick_best, version_compatible};
use vx_core::fsutil::replace_file;
use vx_core::tasks::Task;
use vx_core::{VxError, VxResult};
use vx_net::downloader::{Item, RunOpts};

/// The most files one install may bring: the add-on and its dependencies.
const MAX_FILES: usize = 64;

/// One file to install: the add-on itself, or a dependency it needs.
struct Planned {
    project_id: String,
    title: String,
    version_id: String,
    version_number: String,
    file_name: String,
    url: String,
    size: Option<u64>,
    /// Modrinth's sha1 for the file. The normalized version carries only sha1 (vx-content's shape).
    sha1: Option<String>,
    dependency: bool,
    /// The version's dependency list, as Modrinth's normalized shape gives it.
    deps: Vec<Value>,
}

fn title_of(project: &Value, project_id: &str) -> String {
    project["title"]
        .as_str()
        .filter(|s| !s.is_empty())
        .unwrap_or(project_id)
        .to_string()
}

fn stamp() -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!("{}-{nanos}", std::process::id())
}

impl Addons {
    /// Installs `project_id` (its version `version_id`, or the newest that fits) with its required dependencies.
    /// Returns what was installed and what it replaced.
    pub fn install(
        &self,
        id: &str,
        project_id: &str,
        version_id: Option<&str>,
        task: &Task,
    ) -> VxResult<Value> {
        let t = self.target(id)?;
        self.check_stopped(id)?;
        let pid = check_ref(&json!(project_id), "project id")?;
        let vid = version_id
            .map(|v| check_ref(&json!(v), "version id"))
            .transpose()?;
        let loaders = super::loaders(&t.spec);
        let mc = t.manifest.mc_version.clone();

        task.update(Some(0.02), Some("Looking up the add-on"), Some("resolve"));
        task.check_cancelled()?;
        let records = record::load(&t.dir)?;
        let mut plan = vec![self.top_level(&t, &pid, vid.as_deref(), &mc, &loaders, &records)?];
        self.plan_dependencies(&t, &mc, &loaders, &records, &mut plan)?;
        check_plan(self, &plan)?;

        self.ensure_folder(&t)?;
        let stage = t.dir.join(format!(".addon-stage-{}", stamp()));
        std::fs::create_dir_all(&stage).map_err(|e| fs_err(e, &stage))?;
        let result = self.download_and_install(&t, &pid, &plan, &stage, &records, task);
        let _ = std::fs::remove_dir_all(&stage);
        result
    }

    /// The add-on the person asked for. Fabric projects that do not run on a server are refused.
    fn top_level(
        &self,
        t: &Target,
        pid: &str,
        vid: Option<&str>,
        mc: &str,
        loaders: &[String],
        records: &[Record],
    ) -> VxResult<Planned> {
        let project = self.project(pid)?;
        let title = title_of(&project, pid);
        if t.spec.require_server_side && project["server_side"].as_str() == Some("unsupported") {
            return Err(VxError::validation(format!(
                "{title} does not run on a server"
            )));
        }
        let version = match vid {
            Some(v) => {
                let ver = self.modrinth.version(pid, v)?;
                if ver["project_id"].as_str() != Some(pid) {
                    return Err(VxError::validation(
                        "That version belongs to a different project",
                    ));
                }
                if !version_compatible(&ver, mc, loaders) {
                    return Err(VxError::validation(format!(
                        "That version is not made for Minecraft {mc} with {}",
                        loaders.join(", ")
                    )));
                }
                ver
            }
            None => {
                let versions = self.modrinth.versions(pid, mc, loaders)?;
                pick_best(&versions, mc, loaders).ok_or_else(|| {
                    VxError::validation(format!("{title} has no version for Minecraft {mc}"))
                })?
            }
        };
        let planned = planned(&version, pid, &title, false)?;
        // A file of the same name that the launcher did not install would be overwritten: refuse instead.
        let target = t.folder.join(&planned.file_name);
        let present = target.is_file() || files::off_path(&target).is_file();
        let ours = records
            .iter()
            .any(|r| r.project_id == pid && r.file_name == planned.file_name);
        if present && !ours {
            return Err(VxError::validation(format!(
                "{} is already in the folder and the launcher did not install it: move it away first",
                planned.file_name
            )));
        }
        Ok(planned)
    }

    /// Adds the required dependencies, breadth first. Ones already recorded, or whose file is already in the folder,
    /// are skipped.
    fn plan_dependencies(
        &self,
        t: &Target,
        mc: &str,
        loaders: &[String],
        records: &[Record],
        plan: &mut Vec<Planned>,
    ) -> VxResult<()> {
        let mut seen: HashSet<String> = plan.iter().map(|p| p.project_id.clone()).collect();
        let mut i = 0;
        while i < plan.len() {
            let deps: Vec<Value> = plan[i].deps.clone();
            for d in deps
                .iter()
                .filter(|d| d["type"].as_str() == Some("required"))
            {
                let (dep_pid, version) = self.dependency_version(d, mc, loaders)?;
                if !seen.insert(dep_pid.clone()) || records.iter().any(|r| r.project_id == dep_pid)
                {
                    continue;
                }
                let title = title_of(&self.project(&dep_pid)?, &dep_pid);
                let dep = planned(&version, &dep_pid, &title, true)?;
                let target = t.folder.join(&dep.file_name);
                if target.is_file() || files::off_path(&target).is_file() {
                    continue;
                }
                if plan.len() >= MAX_FILES {
                    return Err(VxError::validation(
                        "This add-on needs too many others to install at once",
                    ));
                }
                plan.push(dep);
            }
            i += 1;
        }
        Ok(())
    }

    /// The version a required dependency names, or the newest that fits when it names only the project.
    fn dependency_version(
        &self,
        d: &Value,
        mc: &str,
        loaders: &[String],
    ) -> VxResult<(String, Value)> {
        let vid = d["version_id"].as_str().unwrap_or("");
        if !vid.is_empty() {
            let ver = self.modrinth.version("", vid)?;
            let pid = ver["project_id"].as_str().unwrap_or("").to_string();
            check_ref(&json!(pid), "project id")?;
            return Ok((pid, ver));
        }
        let pid = check_ref(&d["project_id"], "project id")?;
        let versions = self.modrinth.versions(&pid, mc, loaders)?;
        let ver = pick_best(&versions, mc, loaders).ok_or_else(|| {
            VxError::validation(format!(
                "A required add-on has no version for Minecraft {mc}"
            ))
        })?;
        Ok((pid, ver))
    }

    fn download_and_install(
        &self,
        t: &Target,
        pid: &str,
        plan: &[Planned],
        stage: &Path,
        records: &[Record],
        task: &Task,
    ) -> VxResult<Value> {
        let items: Vec<Item> = plan
            .iter()
            .enumerate()
            .map(|(n, p)| Item {
                url: p.url.clone(),
                dest: stage.join(format!("{n}-{}", p.file_name)),
                size: p.size,
                sha1: p.sha1.clone(),
                ..Default::default()
            })
            .collect();
        task.update(Some(0.1), Some("Downloading add-ons"), Some("download"));
        self.downloader.run(
            &items,
            Some(task),
            RunOpts {
                label: "Downloading add-ons",
                span: (0.1, 0.9),
                thorough: true,
                ..Default::default()
            },
        )?;
        task.check_cancelled()?;
        task.update(Some(0.92), Some("Installing add-ons"), Some("install"));

        // Every file arrived and matched its hash. Now the move: the older build of this project is replaced, and
        // it keeps the disabled state it had.
        let old: Vec<&Record> = records.iter().filter(|r| r.project_id == pid).collect();
        let was_off = old.iter().any(|r| {
            let on = t.folder.join(&r.file_name);
            !on.is_file() && files::off_path(&on).is_file()
        });
        let mut kept: HashSet<String> = HashSet::new();
        for (n, p) in plan.iter().enumerate() {
            let target = t.folder.join(&p.file_name);
            let dest = if p.dependency || !was_off {
                target
            } else {
                files::off_path(&target)
            };
            replace_file(&stage.join(format!("{n}-{}", p.file_name)), &dest)
                .map_err(|e| fs_err(e, &dest))?;
            kept.insert(p.file_name.clone());
        }
        let mut replaced = Vec::new();
        for r in &old {
            if !kept.contains(&r.file_name) {
                files::remove_both(&t.folder.join(&r.file_name))?;
                replaced.push(r.file_name.clone());
            }
        }

        let mut list: Vec<Record> = records
            .iter()
            .filter(|r| r.project_id != pid && !kept.contains(&r.file_name))
            .cloned()
            .collect();
        let now = vx_core::now();
        let mut installed = Vec::new();
        for p in plan {
            list.push(Record {
                project_id: p.project_id.clone(),
                version_id: p.version_id.clone(),
                file_name: p.file_name.clone(),
                title: p.title.clone(),
                version_number: p.version_number.clone(),
                dependency: p.dependency,
                installed: now,
            });
            installed.push(json!({
                "project_id": p.project_id,
                "version_id": p.version_id,
                "file_name": p.file_name,
                "title": p.title,
                "version_number": p.version_number,
                "dependency": p.dependency,
            }));
        }
        record::save(&t.dir, &list)?;
        Ok(json!({"installed": installed, "replaced": replaced}))
    }
}

/// Turns a normalized Modrinth version into one file to install. Refuses a version with no file or a name that is not
/// a plain jar.
fn planned(version: &Value, project_id: &str, title: &str, dependency: bool) -> VxResult<Planned> {
    let file = &version["file"];
    if !file.is_object() {
        return Err(VxError::validation(format!(
            "{title} has no file for this version"
        )));
    }
    let file_name = file["name"].as_str().unwrap_or("");
    if !files::safe_jar_name(file_name) {
        return Err(VxError::validation(format!(
            "Modrinth sent a file name that is not a jar: {file_name}"
        )));
    }
    let url = file["url"].as_str().unwrap_or("").to_string();
    if url.is_empty() {
        return Err(VxError::validation(format!("{title} has no download link")));
    }
    Ok(Planned {
        project_id: project_id.to_string(),
        title: title.to_string(),
        version_id: version["id"].as_str().unwrap_or("").to_string(),
        version_number: version["number"].as_str().unwrap_or("").to_string(),
        file_name: file_name.to_string(),
        url,
        size: file["size"].as_u64(),
        sha1: file["sha1"].as_str().map(str::to_string),
        dependency,
        deps: version["deps"].as_array().cloned().unwrap_or_default(),
    })
}

/// Checks the whole plan before anything is downloaded: trusted links, no two files with one name.
fn check_plan(addons: &Addons, plan: &[Planned]) -> VxResult<()> {
    let mut names = HashSet::new();
    for p in plan {
        if !(addons.host_ok)(&p.url) {
            return Err(VxError::validation(format!(
                "Refusing to download {}: the link is not on a trusted download host.",
                p.file_name
            )));
        }
        if !names.insert(p.file_name.as_str()) {
            return Err(VxError::validation(format!(
                "Two add-ons would both be called {}",
                p.file_name
            )));
        }
    }
    Ok(())
}
