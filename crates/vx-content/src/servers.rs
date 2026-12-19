//! services/servers.py: the server list of an instance, `minecraft/servers.dat` (uncompressed NBT). Editing happens
//! only while the game is stopped; the old file is kept as servers.dat_old and the new one moved into place whole.

use crate::server_ping::{parse_address, ping_many_for, MAX_FAVICON, MAX_SERVERS};
use crate::worlds::{tag_truthy, IsActive};
use crate::{clean_text, printable};
use base64::Engine;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use vx_core::nbt::{self, Compound, Tag};
use vx_core::{VxError, VxResult};
use vx_game::instances::Instances;

pub const MAX_FILE: u64 = 4 * 1024 * 1024;
/// How many entries `list` shows. Edits still keep every entry in the file, so none are lost.
const LIST_CAP: usize = MAX_SERVERS * 4;

/// A servers.dat that is a symlink is followed: its target is read and written. A dangling link is an error,
/// never an empty list (an empty list written over it would replace the link).
fn resolve(path: &Path) -> VxResult<PathBuf> {
    match std::fs::symlink_metadata(path) {
        Ok(m) if m.file_type().is_symlink() => std::fs::canonicalize(path).map_err(|_| {
            VxError::validation("servers.dat is a link to a file that does not exist")
        }),
        _ => Ok(path.to_path_buf()),
    }
}

/// Every compound entry of a server list file (missing file: none). Nothing is dropped, so a write keeps them all.
fn read_list(path: &Path) -> VxResult<(String, Compound, Entries)> {
    let md = std::fs::symlink_metadata(path);
    if !md.as_ref().is_ok_and(|m| m.is_file()) {
        return Ok((String::new(), Compound::default(), vec![]));
    }
    if md.unwrap().len() > MAX_FILE {
        return Err(VxError::validation("servers.dat is too large"));
    }
    let bytes = std::fs::read(path)
        .map_err(|e| VxError::fs(format!("Could not read the server list: {e}")))?;
    let (name, root) = nbt::loads(&bytes)?;
    let entries: Entries = match root.get("servers") {
        Some(Tag::List(_, l)) => l
            .iter()
            .filter(|t| matches!(t, Tag::Compound(_)))
            .cloned()
            .collect(),
        _ => vec![],
    };
    Ok((name, root, entries))
}

/// Writes the whole list to a temporary file, keeps the previous file as servers.dat_old, then renames into place.
fn write_list(path: &Path, name: &str, mut root: Compound, entries: Entries) -> VxResult<()> {
    root.insert("servers", Tag::List(10, entries));
    let tmp = path.with_file_name("servers.dat_new");
    let fail = |e: std::io::Error| VxError::fs(format!("Could not save the server list: {e}"));
    let r = (|| -> std::io::Result<()> {
        if let Some(p) = path.parent() {
            std::fs::create_dir_all(p)?;
        }
        std::fs::write(
            &tmp,
            nbt::dumps(name, &root).map_err(|e| std::io::Error::other(e.message))?,
        )?;
        if path.is_file() {
            std::fs::copy(path, path.with_file_name("servers.dat_old"))?;
        }
        std::fs::rename(&tmp, path)
    })();
    let _ = std::fs::remove_file(&tmp);
    r.map_err(fail)
}

pub fn clean_name(v: &Value) -> VxResult<String> {
    let name = v
        .as_str()
        .map(|s| {
            s.chars()
                .filter(|c| printable(*c))
                .collect::<String>()
                .trim()
                .to_string()
        })
        .unwrap_or_default();
    if name.is_empty() || name.chars().count() > 64 {
        return Err(VxError::validation(
            "Give the server a name of up to 64 characters",
        ));
    }
    Ok(name)
}

pub fn address(v: &Value) -> VxResult<String> {
    let (host, port) = parse_address(v)?;
    let v6 = host.contains(':');
    Ok(if v6 && port != 25565 {
        format!("[{host}]:{port}")
    } else if v6 {
        format!("[{host}]")
    } else if port == 25565 {
        host
    } else {
        format!("{host}:{port}")
    })
}

fn icon(v: Option<&Tag>) -> String {
    let Some(Tag::String(s)) = v else {
        return String::new();
    };
    if s.len() > MAX_FAVICON * 2 {
        return String::new();
    }
    match base64::engine::general_purpose::STANDARD.decode(s) {
        Ok(raw) if raw.len() <= MAX_FAVICON && raw.starts_with(b"\x89PNG\r\n\x1a\n") => {
            format!("data:image/png;base64,{s}")
        }
        _ => String::new(),
    }
}

pub struct Servers {
    instances: Arc<Instances>,
    is_active: IsActive,
    // Each change reads the whole list and writes it back, so two changes must not overlap.
    edit: Mutex<()>,
}

type Entries = Vec<Tag>;

impl Servers {
    pub fn new(instances: Arc<Instances>, is_active: IsActive) -> Self {
        Self {
            instances,
            is_active,
            edit: Mutex::new(()),
        }
    }

    pub fn file(&self, id: &str) -> VxResult<PathBuf> {
        if self.instances.get(id)?["type"] == "horizon" {
            return Err(VxError::validation(
                "Horizon has its own server list, so VortexMC does not edit it here.",
            ));
        }
        Ok(self.instances.game_dir(id)?.join("servers.dat"))
    }

    fn read(&self, id: &str) -> VxResult<(String, Compound, Entries)> {
        read_list(&resolve(&self.file(id)?)?)
    }

    pub fn list(&self, id: &str) -> VxResult<Vec<Value>> {
        let (_, _, entries) = self.read(id)?;
        Ok(entries.iter().take(LIST_CAP).enumerate().map(|(i, e)| {
            let Tag::Compound(c) = e else { unreachable!() };
            let name = match c.get("name") { Some(Tag::String(s)) => clean_text(s, 64), _ => String::new() };
            let ip = match c.get("ip") { Some(Tag::String(s)) => s.chars().take(260).collect(), _ => String::new() };
            json!({"index": i, "name": name, "address": ip, "hidden": tag_truthy(c.get("hidden")), "icon": icon(c.get("icon"))})
        }).collect())
    }

    fn write(&self, id: &str, name: &str, root: Compound, entries: Entries) -> VxResult<()> {
        if (self.is_active)(id) {
            return Err(VxError::validation(
                "Stop the game first. It rewrites the server list when it exits.",
            ));
        }
        write_list(&resolve(&self.file(id)?)?, name, root, entries)
    }

    fn entry(entries: &mut Entries, index: i64) -> VxResult<&mut Compound> {
        if index < 0 || index as usize >= entries.len() {
            return Err(VxError::validation("That server is no longer in the list"));
        }
        match &mut entries[index as usize] {
            Tag::Compound(c) => Ok(c),
            _ => unreachable!(),
        }
    }

    pub fn add(&self, id: &str, name: &Value, addr: &Value) -> VxResult<Vec<Value>> {
        let _edit = self.edit.lock().unwrap_or_else(|e| e.into_inner());
        let (rn, root, mut entries) = self.read(id)?;
        if entries.len() >= MAX_SERVERS {
            return Err(VxError::validation(format!(
                "The list can hold {MAX_SERVERS} servers"
            )));
        }
        let mut c = Compound::default();
        c.insert("name", Tag::String(clean_name(name)?));
        c.insert("ip", Tag::String(address(addr)?));
        entries.push(Tag::Compound(c));
        self.write(id, &rn, root, entries)?;
        self.list(id)
    }

    pub fn update(&self, id: &str, index: i64, name: &Value, addr: &Value) -> VxResult<Vec<Value>> {
        let _edit = self.edit.lock().unwrap_or_else(|e| e.into_inner());
        let (rn, root, mut entries) = self.read(id)?;
        let e = Self::entry(&mut entries, index)?;
        e.insert("name", Tag::String(clean_name(name)?));
        e.insert("ip", Tag::String(address(addr)?));
        self.write(id, &rn, root, entries)?;
        self.list(id)
    }

    pub fn remove(&self, id: &str, index: i64) -> VxResult<Vec<Value>> {
        let _edit = self.edit.lock().unwrap_or_else(|e| e.into_inner());
        let (rn, root, mut entries) = self.read(id)?;
        Self::entry(&mut entries, index)?;
        entries.remove(index as usize);
        self.write(id, &rn, root, entries)?;
        self.list(id)
    }

    /// `{index: result}` for the chosen servers (all when None). Addresses are read from the file, never from the UI.
    pub fn ping(&self, id: &str, indices: Option<&[i64]>) -> VxResult<Vec<(i64, Value)>> {
        let rows = self.list(id)?;
        let chosen: Vec<&Value> = rows
            .iter()
            .filter(|r| indices.is_none_or(|i| i.contains(&r["index"].as_i64().unwrap())))
            .take(MAX_SERVERS)
            .collect();
        let addrs: Vec<String> = chosen
            .iter()
            .map(|r| r["address"].as_str().unwrap().to_string())
            .collect();
        // The instance's Minecraft version, for the "Needs ..." badge. Not set when the record has none.
        let mc = self.instances.get(id)?["mc_version"]
            .as_str()
            .map(str::to_string);
        Ok(chosen
            .iter()
            .map(|r| r["index"].as_i64().unwrap())
            .zip(ping_many_for(&addrs, mc.as_deref()))
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!(
            "vx-servers-{name}-{}",
            uuid::Uuid::new_v4().simple()
        ));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn entry(i: usize) -> Tag {
        let mut c = Compound::default();
        c.insert("name", Tag::String(format!("server {i}")));
        c.insert("ip", Tag::String(format!("host{i}.example:25565")));
        Tag::Compound(c)
    }

    #[test]
    fn edit_keeps_every_entry_past_the_cap() {
        let d = dir("cap");
        let path = d.join("servers.dat");
        let total = MAX_SERVERS * 4 + 40;
        write_list(
            &path,
            "",
            Compound::default(),
            (0..total).map(entry).collect(),
        )
        .unwrap();
        let (name, root, mut entries) = read_list(&path).unwrap();
        assert_eq!(entries.len(), total);
        // rename the last entry, then remove the first one: both edits must keep the entries past the cap
        let Tag::Compound(last) = &mut entries[total - 1] else {
            panic!()
        };
        last.insert("name", Tag::String("renamed".into()));
        entries.remove(0);
        write_list(&path, &name, root, entries).unwrap();
        let (_, _, entries) = read_list(&path).unwrap();
        assert_eq!(entries.len(), total - 1);
        let Tag::Compound(c) = &entries[total - 2] else {
            panic!()
        };
        assert_eq!(c.get("name"), Some(&Tag::String("renamed".into())));
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn symlinked_list_is_read_and_written_through() {
        let d = dir("link");
        let target = d.join("shared.dat");
        write_list(&target, "", Compound::default(), vec![entry(0)]).unwrap();
        let link = d.join("servers.dat");
        std::os::unix::fs::symlink(&target, &link).unwrap();
        let resolved = resolve(&link).unwrap();
        let (name, root, mut entries) = read_list(&resolved).unwrap();
        assert_eq!(entries.len(), 1);
        entries.push(entry(1));
        write_list(&resolved, &name, root, entries).unwrap();
        assert!(std::fs::symlink_metadata(&link)
            .unwrap()
            .file_type()
            .is_symlink());
        assert_eq!(read_list(&target).unwrap().2.len(), 2);
        std::fs::remove_dir_all(&d).unwrap();
    }
}
