//! services/packs.py + pack_engines.py (Java part): the Packs page: turning resource packs on and off, their order, the
//! active shader pack, removing with Undo. The list in options.txt runs from lowest to highest priority, as the game
//! keeps it; the UI shows it the other way up and the bridge speaks in the UI's order. The game drops a pack it finds
//! incompatible unless it is also named in `incompatibleResourcePacks`, so turning one on writes both lists.

use super::formats::uses_file_prefix;
use super::scan::{PackScan, RESOURCE_DIR, SHADER_DIR};
use crate::content::snapshots::Snapshots;
use crate::content::store::ContentStore;
use crate::textconfig::*;
use crate::trash::Trash;
use regex::Regex;
use serde_json::{json, Value};
use std::path::Path;
use std::sync::{Arc, LazyLock};
use vx_core::audit::AuditLog;
use vx_core::fsutil::{read_json, write_json};
use vx_core::security::safe_join;
use vx_core::{VxError, VxResult};
use vx_game::instances::Instances;

pub const OPTIONS: &str = "options.txt";
pub const SELECTED: &str = "resourcePacks";
pub const FLAGGED: &str = "incompatibleResourcePacks";
pub const PREFIX: &str = "file/";
pub const BUILT_IN: &str = "vanilla";
pub const TRASH_PREFIX: &str = "trash-";
pub const SCOPE: &str = "packs";
const SIDECAR: &str = "packs.json";
pub const BACKUPS: &str = ".vortex/backups";
const IRIS_FILE: &str = "config/iris.properties";
const OPTIFINE_FILE: &str = "optionsshaders.txt";
const HORIZON_FILE: &str = "horizon-graphics.txt";
const HORIZON_KEY: &str = "pickedShaderPack";
const OPTIFINE_NONE: [&str; 3] = ["", "OFF", "(internal)"];
static IRIS_JAR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^iris[-_ ]").unwrap());
static OPTIFINE_JAR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)optifine").unwrap());
static OPTIFABRIC_JAR: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)optifabric|optiforge").unwrap());

pub fn plain(entry: &str) -> &str {
    entry.strip_prefix(PREFIX).unwrap_or(entry)
}

/// The new list: built-ins and entries for packs that are not here stay where they were, ours take the place of the old ones.
pub fn compose(
    selected: &[String],
    names_low_first: &[String],
    on_disk: &std::collections::HashSet<String>,
    prefix: &str,
) -> Vec<String> {
    let managed: Vec<usize> = selected
        .iter()
        .enumerate()
        .filter(|(_, s)| on_disk.contains(plain(s)))
        .map(|(i, _)| i)
        .collect();
    let (before, after): (Vec<String>, Vec<String>) = match managed.first() {
        None => (selected.to_vec(), vec![]),
        Some(&f) => (
            selected[..f].to_vec(),
            selected[f..]
                .iter()
                .filter(|s| !on_disk.contains(plain(s)))
                .cloned()
                .collect(),
        ),
    };
    [
        before,
        names_low_first
            .iter()
            .map(|n| format!("{prefix}{n}"))
            .collect(),
        after,
    ]
    .concat()
}

pub struct Packs {
    pub scan: Arc<PackScan>,
    store: Arc<ContentStore>,
    snaps: Arc<Snapshots>,
    trash: Arc<Trash>,
    audit: Arc<AuditLog>,
    pub is_active: Arc<dyn Fn(&str) -> bool + Send + Sync>,
    pub(super) instances: Arc<Instances>,
    mods: Arc<crate::mods::manager::Mods>,
}

impl Packs {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        scan: Arc<PackScan>,
        store: Arc<ContentStore>,
        snaps: Arc<Snapshots>,
        trash: Arc<Trash>,
        audit: Arc<AuditLog>,
        is_active: Arc<dyn Fn(&str) -> bool + Send + Sync>,
        instances: Arc<Instances>,
        mods: Arc<crate::mods::manager::Mods>,
    ) -> Arc<Self> {
        let me = Arc::new(Self {
            scan,
            store,
            snaps,
            trash: trash.clone(),
            audit,
            is_active,
            instances,
            mods,
        });
        let m2 = me.clone();
        trash.restorers.lock().unwrap().insert(
            "pack".into(),
            Box::new(move |meta, target, renamed| m2.restored(meta, target, renamed)),
        );
        me
    }

    fn options(&self, game: &Path) -> VxResult<(String, Vec<String>, Vec<String>)> {
        let text = read_text(&safe_join(game, OPTIONS)?, Enc::Utf8)?;
        let (s, f) = (
            parse_list(get_option(&text, SELECTED).as_deref())?,
            parse_list(get_option(&text, FLAGGED).as_deref())?,
        );
        Ok((text, s, f))
    }

    pub(super) fn idle(&self, id: &str) -> VxResult<()> {
        if (self.is_active)(id) {
            Err(VxError::validation(
                "Stop the game first: it rewrites its settings when it closes",
            ))
        } else {
            Ok(())
        }
    }

    fn prefix(instance: &Value) -> &'static str {
        if instance["type"] == "horizon"
            || uses_file_prefix(instance["mc_version"].as_str().unwrap_or(""))
        {
            PREFIX
        } else {
            ""
        }
    }

    fn write(
        &self,
        game: &Path,
        text: &str,
        selected: &[String],
        flagged: &[String],
    ) -> VxResult<()> {
        let mut new = set_option(text, SELECTED, &render_list(selected))?;
        if !flagged.is_empty() || get_option(text, FLAGGED).is_some() {
            new = set_option(&new, FLAGGED, &render_list(flagged))?
        }
        write_text(
            &safe_join(game, OPTIONS)?,
            &new,
            &safe_join(game, BACKUPS)?,
            Enc::Utf8,
        )
    }

    fn base(selected: &[String], prefix: &str) -> Vec<String> {
        if !selected.is_empty() {
            selected.to_vec()
        } else if !prefix.is_empty() {
            vec![BUILT_IN.into()]
        } else {
            vec![]
        }
    }

    // --- shader engines (pack_engines.py, Java instances) ---
    pub fn detect(&self, instance: &Value) -> VxResult<Value> {
        if instance["type"] == "horizon" {
            return Ok(json!({"engine": "horizon", "state": "ready", "offer": "none"}));
        }
        let rows = self.mods.scan(
            instance["id"].as_str().unwrap(),
            instance["loader"].as_str().unwrap_or(""),
        )?;
        for (engine, jar) in [("iris", &*IRIS_JAR), ("optifine", &*OPTIFINE_JAR)] {
            for m in &rows {
                let file = m["file"].as_str().unwrap_or("");
                if engine == "optifine" && OPTIFABRIC_JAR.is_match(file) {
                    continue;
                }
                if m["mod_id"] == engine || jar.is_match(file) {
                    return Ok(
                        json!({"engine": engine, "state": if m["enabled"] == true { "ready" } else { "off" }, "offer": "none"}),
                    );
                }
            }
        }
        Ok(json!({"engine": "", "state": "missing", "offer": Self::offer(instance)}))
    }

    pub fn offer(instance: &Value) -> &'static str {
        let loader = instance["loader"].as_str().unwrap_or("");
        let key = crate::world_facts::version_key(instance["mc_version"].as_str().unwrap_or(""));
        if loader.is_empty() {
            "loader"
        } else if ["fabric", "quilt", "neoforge"].contains(&loader)
            && key.is_none_or(|k| k >= (1, 16, 5))
        {
            "iris"
        } else {
            "optifine"
        }
    }

    pub fn active(&self, instance: &Value, engine: &str) -> VxResult<String> {
        let game = self.scan.game(instance["id"].as_str().unwrap())?;
        Ok(match engine {
            "iris" => {
                let t = read_text(&safe_join(&game, IRIS_FILE)?, Enc::Latin1)?;
                if get_prop(&t, "enableShaders").as_deref() == Some("false") {
                    String::new()
                } else {
                    get_prop(&t, "shaderPack").unwrap_or_default()
                }
            }
            "optifine" => {
                let n = get_prop(
                    &read_text(&safe_join(&game, OPTIFINE_FILE)?, Enc::Latin1)?,
                    "shaderPack",
                )
                .unwrap_or_default();
                if OPTIFINE_NONE.contains(&n.as_str()) {
                    String::new()
                } else {
                    n
                }
            }
            "horizon" => get_option(
                &read_text(&safe_join(&game, HORIZON_FILE)?, Enc::Utf8)?,
                HORIZON_KEY,
            )
            .unwrap_or_default()
            .trim()
            .to_string(),
            _ => String::new(),
        })
    }

    pub fn set_active(&self, instance: &Value, engine: &str, name: &str) -> VxResult<()> {
        let game = self.scan.game(instance["id"].as_str().unwrap())?;
        let backups = safe_join(&game, BACKUPS)?;
        match engine {
            "iris" => {
                let path = safe_join(&game, IRIS_FILE)?;
                let mut t = read_text(&path, Enc::Latin1)?;
                if !name.is_empty() {
                    t = set_prop(&t, "shaderPack", name)
                }
                write_text(
                    &path,
                    &set_prop(
                        &t,
                        "enableShaders",
                        if name.is_empty() { "false" } else { "true" },
                    ),
                    &backups,
                    Enc::Latin1,
                )
            }
            "optifine" => {
                let path = safe_join(&game, OPTIFINE_FILE)?;
                write_text(
                    &path,
                    &set_prop(
                        &read_text(&path, Enc::Latin1)?,
                        "shaderPack",
                        if name.is_empty() { "OFF" } else { name },
                    ),
                    &backups,
                    Enc::Latin1,
                )
            }
            "horizon" => {
                let path = safe_join(&game, HORIZON_FILE)?;
                write_text(
                    &path,
                    &set_option(&read_text(&path, Enc::Utf8)?, HORIZON_KEY, name)?,
                    &backups,
                    Enc::Utf8,
                )
            }
            _ => Err(VxError::validation(
                "This instance has nothing that can run shader packs yet",
            )),
        }
    }

    // --- reading ---
    pub fn view(&self, instance_id: &str) -> VxResult<Value> {
        let instance = self.instances.get(instance_id)?;
        let game = self.scan.game(instance_id)?;
        let (_, selected, _) = self.options(&game)?;
        let mut rows = self.scan.resource(&instance)?;
        let names: Vec<&str> = selected.iter().map(|s| plain(s)).collect();
        for r in &mut rows {
            let pos = names
                .iter()
                .position(|n| *n == r["file"].as_str().unwrap_or(""));
            r["enabled"] = json!(pos.is_some());
            r["rank"] = json!(pos.map(|p| p as i64).unwrap_or(-1));
        }
        // highest priority on top, as the game shows them
        rows.sort_by_key(|r| {
            if r["enabled"] == true {
                (0, -r["rank"].as_i64().unwrap(), String::new())
            } else {
                (1, 0, r["title"].as_str().unwrap_or("").to_lowercase())
            }
        });
        for r in &mut rows {
            r.as_object_mut().unwrap().remove("rank");
        }
        let engine = self.detect(&instance)?;
        let active = match engine["engine"].as_str().filter(|e| !e.is_empty()) {
            Some(e) => self.active(&instance, e)?,
            None => String::new(),
        };
        let mut shaders = self.scan.shaders(&instance)?;
        for s in &mut shaders {
            s["active"] = json!(s["file"] == active.as_str());
        }
        let current = self
            .scan
            .formats
            .of(instance["mc_version"].as_str().unwrap_or(""));
        let history: Vec<Value> = self
            .snaps
            .list(instance_id)?
            .into_iter()
            .filter(|c| c["scope"] == SCOPE)
            .take(5)
            .collect();
        Ok(
            json!({"type": instance["type"].as_str().unwrap_or(""), "mc_version": instance["mc_version"], "loader": instance["loader"].as_str().unwrap_or(""),
            "format": current.map(|c| json!(c.0)).unwrap_or(Value::Null), "resource": rows, "engine": engine, "active": active,
            "active_listed": shaders.iter().any(|s| s["active"] == true), "shader": shaders,
            "presets": Self::preset_list(&game)?, "previous": Self::can_restore(&game)?, "history": history}),
        )
    }

    // --- resource packs ---
    pub fn set_enabled(&self, instance_id: &str, pack_id: &Value, on: bool) -> VxResult<bool> {
        let instance = self.instances.get(instance_id)?;
        self.idle(instance_id)?;
        self.scan.path_of(instance_id, pack_id, RESOURCE_DIR)?;
        let rows = self.scan.resource(&instance)?;
        let Some(row) = rows.iter().find(|r| r["id"] == *pack_id) else {
            return Err(VxError::validation("That is not a resource pack"));
        };
        if on && !row["problem"].as_str().unwrap_or("").is_empty() {
            return Err(VxError::validation(row["problem"].as_str().unwrap()));
        }
        let game = self.scan.game(instance_id)?;
        let (text, selected, mut flagged) = self.options(&game)?;
        let prefix = Self::prefix(&instance);
        let file = row["file"].as_str().unwrap().to_string();
        let disk: std::collections::HashSet<String> = rows
            .iter()
            .map(|r| r["file"].as_str().unwrap().to_string())
            .collect();
        let mut order: Vec<String> = selected
            .iter()
            .map(|s| plain(s).to_string())
            .filter(|s| disk.contains(s) && *s != file)
            .collect();
        if on {
            order.push(file.clone())
        } // new packs go on top
        let new = compose(&Self::base(&selected, prefix), &order, &disk, prefix);
        flagged.retain(|f| plain(f) != file);
        if on && (row["compat"] == "old" || row["compat"] == "new") {
            flagged.push(format!("{prefix}{file}"))
        }
        self.write(&game, &text, &new, &flagged)?;
        Ok(on)
    }

    /// Every turned-on pack, highest priority first. Anything else is refused: the UI's list may be stale.
    pub fn reorder(&self, instance_id: &str, ids_top_first: &[String]) -> VxResult<()> {
        let instance = self.instances.get(instance_id)?;
        self.idle(instance_id)?;
        let game = self.scan.game(instance_id)?;
        let (text, selected, flagged) = self.options(&game)?;
        let rows = self.scan.resource(&instance)?;
        let disk: std::collections::HashSet<String> = rows
            .iter()
            .map(|r| r["file"].as_str().unwrap().to_string())
            .collect();
        let mut now: Vec<String> = selected
            .iter()
            .map(|s| plain(s).to_string())
            .filter(|s| disk.contains(s))
            .collect();
        let wanted: Vec<String> = ids_top_first
            .iter()
            .map(|i| {
                i.split_once('/')
                    .map(|x| x.1.to_string())
                    .unwrap_or_default()
            })
            .collect();
        let mut sorted = wanted.clone();
        sorted.sort();
        now.sort();
        if sorted != now {
            return Err(VxError::validation(
                "The list changed. Open it again and retry.",
            ));
        }
        let rev: Vec<String> = wanted.into_iter().rev().collect();
        self.write(
            &game,
            &text,
            &compose(&selected, &rev, &disk, Self::prefix(&instance)),
            &flagged,
        )
    }

    /// `pack_id` "" turns shaders off.
    pub fn set_active_shader(&self, instance_id: &str, pack_id: &str) -> VxResult<String> {
        let instance = self.instances.get(instance_id)?;
        self.idle(instance_id)?;
        let engine = self.detect(&instance)?["engine"]
            .as_str()
            .unwrap_or("")
            .to_string();
        let mut name = String::new();
        if !pack_id.is_empty() {
            let rows = self.scan.shaders(&instance)?;
            let Some(row) = rows.iter().find(|s| s["id"] == pack_id) else {
                return Err(VxError::validation(
                    "That is not a shader pack in this instance",
                ));
            };
            if !row["problem"].as_str().unwrap_or("").is_empty() {
                return Err(VxError::validation(row["problem"].as_str().unwrap()));
            }
            name = row["file"].as_str().unwrap().to_string();
        }
        self.set_active(&instance, &engine, &name)?;
        Ok(name)
    }

    /// To the trash, out of the lists. Returns the id `undo` takes.
    pub fn remove(&self, instance_id: &str, pack_id: &Value) -> VxResult<String> {
        let instance = self.instances.get(instance_id)?;
        self.idle(instance_id)?;
        let folder = if pack_id.as_str().is_some_and(|s| s.starts_with(SHADER_DIR)) {
            SHADER_DIR
        } else {
            RESOURCE_DIR
        };
        let path = self.scan.path_of(instance_id, pack_id, folder)?;
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        let game = self.scan.game(instance_id)?;
        let engine = self.detect(&instance)?["engine"]
            .as_str()
            .unwrap_or("")
            .to_string();
        let active =
            folder == SHADER_DIR && !engine.is_empty() && self.active(&instance, &engine)? == name;
        let (text, selected, flagged) = self.options(&game)?;
        let position = if folder == RESOURCE_DIR {
            selected
                .iter()
                .position(|s| plain(s) == name)
                .map(|p| p as i64)
                .unwrap_or(-1)
        } else {
            -1
        };
        let pid = pack_id.as_str().unwrap();
        let extra = json!({"path": pid, "entry": self.store.read(instance_id)?.get(pid).cloned().unwrap_or(Value::Null), "position": position, "active": active});
        let item = self
            .trash
            .put("pack", &path, &name, instance_id, Some(&extra))?;
        self.store
            .put(instance_id, &serde_json::Map::new(), &[pid.to_string()])?;
        if position >= 0 {
            self.write(
                &game,
                &text,
                &selected
                    .iter()
                    .filter(|s| plain(s) != name)
                    .cloned()
                    .collect::<Vec<_>>(),
                &flagged
                    .iter()
                    .filter(|f| plain(f) != name)
                    .cloned()
                    .collect::<Vec<_>>(),
            )?;
        }
        if active {
            self.set_active(&instance, &engine, "")?
        }
        self.audit.record(
            "pack_removed",
            &[("instance", json!(instance_id)), ("pack", json!(name))],
        );
        Ok(format!("{TRASH_PREFIX}{}", item["id"].as_str().unwrap()))
    }

    /// Back from the trash: its source, its place in the list, and whether it was the active shader.
    fn restored(&self, meta: &Value, target: &Path, renamed: bool) {
        let (extra, iid) = (&meta["extra"], meta["instance_id"].as_str().unwrap_or(""));
        if renamed || iid.is_empty() || !extra.is_object() {
            return;
        }
        if extra["entry"].is_object() {
            if let Some(rel) = extra["path"].as_str() {
                let mut m = serde_json::Map::new();
                m.insert(rel.into(), extra["entry"].clone());
                let _ = self.store.put(iid, &m, &[]);
            }
        }
        let Ok(instance) = self.instances.get(iid) else {
            return;
        };
        let tname = target.file_name().unwrap().to_string_lossy().to_string();
        if let Some(pos) = extra["position"].as_i64().filter(|p| *p >= 0) {
            if let Ok(game) = self.scan.game(iid) {
                if let Ok((text, mut selected, flagged)) = self.options(&game) {
                    let entry = format!("{}{tname}", Self::prefix(&instance));
                    if !selected.contains(&entry) {
                        selected.insert((pos as usize).min(selected.len()), entry);
                        let _ = self.write(&game, &text, &selected, &flagged);
                    }
                }
            }
        }
        if extra["active"] == true {
            if let Ok(d) = self.detect(&instance) {
                let _ = self.set_active(&instance, d["engine"].as_str().unwrap_or(""), &tname);
            }
        }
    }

    pub fn undo(&self, instance_id: &str, change_id: &str) -> VxResult<String> {
        let instance = self.instances.get(instance_id)?;
        self.idle(instance_id)?;
        if let Some(id) = change_id.strip_prefix(TRASH_PREFIX) {
            return Ok(self.trash.restore(&json!(id), "ask")?["label"]
                .as_str()
                .unwrap_or("")
                .to_string());
        }
        if !change_id
            .replace('-', "")
            .chars()
            .all(char::is_alphanumeric)
        {
            return Err(VxError::validation("Bad change id"));
        }
        let side = read_json(&self.snaps.root(instance_id)?.join(change_id).join(SIDECAR));
        let label = self.snaps.undo(instance_id, change_id)?;
        for r in side
            .as_ref()
            .and_then(|s| s["renames"].as_array())
            .into_iter()
            .flatten()
        {
            if let (Some(old), Some(new)) = (r["old"].as_str(), r["new"].as_str()) {
                self.rename(&instance, new, old, r["shader"] == true)?;
            }
        }
        Ok(label)
    }

    // --- a file changed its name ---
    /// An update or a version switch brought a new file name: everything that names the pack follows it.
    pub fn rename(&self, instance: &Value, old: &str, new: &str, shader: bool) -> VxResult<()> {
        let game = self.scan.game(instance["id"].as_str().unwrap_or(""))?;
        if shader {
            let engine = self.detect(instance)?["engine"]
                .as_str()
                .unwrap_or("")
                .to_string();
            if !engine.is_empty() && self.active(instance, &engine)? == old {
                self.set_active(instance, &engine, new)?;
            }
            let (before, after) = (
                safe_join(&game, &format!("shaderpacks/{old}.txt"))?,
                safe_join(&game, &format!("shaderpacks/{new}.txt"))?,
            );
            if before.is_file() && !after.exists() {
                let _ = std::fs::copy(&before, &after);
            }
            return Self::presets_renamed(&game, old, new);
        }
        let (text, selected, flagged) = self.options(&game)?;
        let swap = |items: &[String]| -> Vec<String> {
            items
                .iter()
                .map(|s| {
                    if plain(s) == old {
                        s.replace(old, new)
                    } else {
                        s.clone()
                    }
                })
                .collect()
        };
        if swap(&selected) != selected || swap(&flagged) != flagged {
            self.write(&game, &text, &swap(&selected), &swap(&flagged))?;
        }
        Ok(())
    }

    /// Remember which file names an update changed, so undo can put them back.
    pub fn note_renames(&self, change_dir: &Path, renames: &[Value]) -> VxResult<()> {
        std::fs::create_dir_all(change_dir).map_err(|e| VxError::fs(e.to_string()))?;
        write_json(
            &change_dir.join(SIDECAR),
            &json!({"renames": renames}),
            false,
        )
    }
}
