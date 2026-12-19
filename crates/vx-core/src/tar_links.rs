//! Link checks for tar archives (`security::safe_extract`). A symlink or hard link is refused when the place it reaches
//! leaves the extraction root. Links that earlier entries of the same archive create are followed, as the filesystem
//! would follow them, and a later symlink that would change where an earlier `..` leads is refused.

use std::collections::HashMap;

/// A path relative to the extraction root, one component per entry.
type Rel = Vec<String>;

/// The symlinks of one archive so far.
#[derive(Default)]
pub struct LinkMap {
    /// Symlink path -> the place it reaches (already followed through earlier links).
    links: HashMap<Rel, Rel>,
    /// Places an earlier link stepped out of with `..`, as if they were directories.
    stepped: Vec<Rel>,
}

impl LinkMap {
    /// Checks a symlink (`hard` false) or hard link entry: `member` is the entry's path, `target` its link text.
    /// Returns false when the link leaves the root.
    pub fn check(&mut self, member: &str, hard: bool, target: &str) -> bool {
        if target.starts_with(['/', '\\']) || has_drive(target) {
            return false;
        }
        if hard {
            return self.walk(Vec::new(), target.split('/')).is_some();
        }
        let Some(at) = self.locate(member) else {
            return false;
        };
        // A symlink at a place an earlier `..` stepped through would change where that `..` leads.
        if self.stepped.iter().any(|s| s.starts_with(&at)) {
            return false;
        }
        let Some(dir) = at.split_last().map(|(_, dir)| dir.to_vec()) else {
            return false;
        };
        let Some(to) = self.walk(dir, target.split('/')) else {
            return false;
        };
        self.links.insert(at, to);
        true
    }

    /// False when a regular file or directory entry would replace a symlink of this archive. Such an archive is refused
    /// rather than guessed at.
    pub fn plain(&mut self, member: &str) -> bool {
        // The archive root itself (`./`, `/`) is a directory entry that replaces nothing.
        if member.split('/').all(|p| p.is_empty() || p == ".") {
            return true;
        }
        self.locate(member)
            .is_some_and(|at| !self.links.contains_key(&at))
    }

    /// The member's own place: its directories are followed through earlier links, its last name is not.
    fn locate(&mut self, member: &str) -> Option<Rel> {
        // Directory entries end in `/` (GNU tar writes `jdk/`); the trailing slash names no extra component.
        let parts: Vec<&str> = member.trim_end_matches('/').split('/').collect();
        let (name, dirs) = parts.split_last()?;
        if matches!(*name, "" | "." | "..") {
            return None;
        }
        let mut at = self.walk(Vec::new(), dirs.iter().copied())?;
        at.push((*name).to_string());
        Some(at)
    }

    /// The place `parts` reach from `start`, following earlier links. None when it leaves the root.
    fn walk<'a>(&mut self, mut at: Rel, parts: impl Iterator<Item = &'a str>) -> Option<Rel> {
        for part in parts {
            match part {
                "" | "." => {}
                ".." => {
                    if at.is_empty() {
                        return None;
                    }
                    self.stepped.push(at.clone());
                    at.pop();
                }
                name => {
                    at.push(name.to_string());
                    if let Some(to) = self.links.get(&at) {
                        at = to.clone();
                    }
                }
            }
        }
        Some(at)
    }
}

/// `C:` style prefixes, which a Windows path would treat as absolute.
fn has_drive(target: &str) -> bool {
    let b = target.as_bytes();
    b.len() >= 2 && b[0].is_ascii_alphabetic() && b[1] == b':'
}
