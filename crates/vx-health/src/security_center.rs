//! security_center.py: the Security & privacy page's backend: live protection status, clearing caches and stored tokens.
//! Status is not a list of promises: each protection is exercised when the page asks (a hostile URL is refused by the
//! allowlist, a fake token is removed by the redactor, `../` is refused by the path check).

use crate::cache::TABLES as HEALTH_TABLES;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::Arc;
use vx_core::audit::AuditLog;
use vx_core::config::microsoft_login_enabled;
use vx_core::context::AppContext;
use vx_core::security::{redact_text, safe_relative};
use vx_core::{VxError, VxResult};
use vx_game::accounts::sessions::AccountSessions;
use vx_net::hosts::{url_allowed, ALLOWED_HOSTS};

const TMP_MAX_AGE: f64 = 3600.0;
const SIGN_IN_TYPES: [&str; 2] = ["microsoft", "elyby"];

fn item(key: &str, label: &str, state: &str, detail: &str) -> Value {
    json!({"id": key, "label": label, "state": state, "detail": detail})
}

pub struct SecurityCenter {
    pub ctx: Arc<AppContext>,
    pub audit: Arc<AuditLog>,
    pub sessions: Option<Arc<AccountSessions>>,
}

impl SecurityCenter {
    pub fn status(&self) -> Value {
        let p = &self.ctx.paths;
        let hosts_ok = !url_allowed("http://modrinth.com/x")
            && !url_allowed("https://example.invalid/x")
            && url_allowed("https://cdn.modrinth.com/x");
        let redacts = !redact_text("access_token=abcdef123456", &[]).contains("abcdef123456");
        let paths_ok = safe_relative("../x").is_err() && safe_relative("C:/x").is_err();
        let ok = |b: bool| if b { "ok" } else { "bad" };
        let items = vec![
            item("hashes", "Downloads are hash-checked", if p.staging_dir().exists() { "ok" } else { "warn" },
                "Every file is downloaded into a staging folder, compared with the hash the site published, and only then moved into place. A mismatch deletes it."),
            item("hosts", "Trusted download sites only", ok(hosts_ok), &format!("Downloads must use HTTPS and come from one of {} sites ({} and others). Other addresses are refused.", ALLOWED_HOSTS.len(), ALLOWED_HOSTS.iter().take(6).copied().collect::<Vec<_>>().join(", "))),
            item("paths", "Archives and paths are checked", ok(paths_ok), "Modpacks, backups and imports are refused if they try to leave their folder, contain links, unpack to too much data or are compressed suspiciously well."),
            // the id is kept from the web interface; the native one has no page or script engine to protect
            item("csp", "No web page inside", "ok", "The interface is drawn by the app itself, with no web page and no script engine. Text from the web is only ever shown as text."),
            item("redaction", "Logs hide secrets", ok(redacts), "Tokens, keys, e-mail addresses and your user name inside file paths are masked in the launcher log and in anything you export."),
            self.keys(),
            self.updates(),
        ];
        let worst = if items.iter().any(|i| i["state"] == "bad") {
            "bad"
        } else if items.iter().any(|i| i["state"] == "warn") {
            "warn"
        } else {
            "ok"
        };
        json!({"items": items, "worst": worst, "privacy": ["VortexMC sends no telemetry and no analytics.",
            "It contacts only the sites it needs: Mojang, Modrinth, CurseForge, Adoptium, the loaders' own sites and GitHub for updates.",
            "Discord presence is off unless you turn it on, and then shows only what you chose.",
            "Diagnostics are written to a file on this computer. Nothing is uploaded."], "stats": self.stats()})
    }

    /// Python's `sessions.vault`: None while Microsoft sign-in is switched off (the keychain is then not even opened).
    fn vault(&self) -> Option<Arc<vx_game::accounts::vault::TokenVault>> {
        self.sessions
            .as_ref()
            .filter(|_| microsoft_login_enabled())
            .map(|s| s.ely.vault())
    }

    fn keys(&self) -> Value {
        let vault = self.vault();
        if !microsoft_login_enabled() && vault.is_none() {
            return item("keys", "Sign-in tokens", "off", "Microsoft sign-in is switched off and no Ely.by account is signed in, so no sign-in tokens are stored. Offline profiles hold no secrets.");
        }
        let kind = vault.map_or("memory", |v| v.kind());
        if kind == "keychain" {
            item(
                "keys",
                "Sign-in tokens",
                "ok",
                "Tokens are kept in your system keychain, and nowhere else.",
            )
        } else {
            item("keys", "Sign-in tokens", "warn", "No system keychain is usable, so sign-ins are kept in memory and end when the launcher closes.")
        }
    }

    fn updates(&self) -> Value {
        use vx_core::release_info::{UPDATE_PUBLIC_KEY, UPDATE_REPO};
        if UPDATE_PUBLIC_KEY.is_empty() || UPDATE_REPO.is_empty() {
            return item("updates", "Verified updates", "off", "Update checks are not set up in this build. Updates are never installed without a valid signature and a newer version.");
        }
        item("updates", "Verified updates", "ok", "Updates are installed only when their signature and hash match and the version is newer.")
    }

    pub fn stats(&self) -> Value {
        json!({"cache_bytes": self.cache_bytes(), "audit_entries": self.audit.tail(5000).len(), "tokens": self.token_count(), "microsoft_login": microsoft_login_enabled()})
    }

    fn db_files(&self) -> Vec<(PathBuf, Vec<&'static str>)> {
        vec![
            (self.ctx.paths.db_file(), vec!["api_cache"]),
            (
                self.ctx.paths.root.join("health.db"),
                HEALTH_TABLES.to_vec(),
            ),
        ]
    }

    fn cache_bytes(&self) -> u64 {
        self.db_files()
            .iter()
            .filter_map(|(d, _)| std::fs::metadata(d).ok())
            .map(|m| m.len())
            .sum()
    }

    /// Empty the web-answer and compatibility-check caches and remove old temp files. Downloads in progress, instances,
    /// worlds and settings are not touched.
    pub fn clear_caches(&self) -> Value {
        let before = self.cache_bytes();
        for (db, tables) in self.db_files() {
            if !db.is_file() {
                continue;
            }
            let r = (|| -> rusqlite::Result<()> {
                let con = rusqlite::Connection::open(&db)?;
                con.busy_timeout(std::time::Duration::from_secs(5))?;
                for t in &tables {
                    con.execute(&format!("DELETE FROM {t}"), [])?;
                }
                con.execute_batch("VACUUM")
            })();
            if let Err(e) = r {
                tracing::warn!("Could not clear {}: {e}", db.display())
            }
        }
        let removed = self.sweep_tmp();
        let freed = before.saturating_sub(self.cache_bytes());
        self.audit.record(
            "clear_caches",
            &[("freed", json!(freed)), ("temp_files", json!(removed))],
        );
        json!({"freed": freed, "temp_files": removed})
    }

    fn sweep_tmp(&self) -> usize {
        let (tmp, staging) = (self.ctx.paths.tmp_dir(), self.ctx.paths.staging_dir());
        let Ok(rd) = std::fs::read_dir(&tmp) else {
            return 0;
        };
        let mut n = 0;
        for e in rd.flatten() {
            let p = e.path();
            let Ok(md) = std::fs::symlink_metadata(&p) else {
                continue;
            };
            let importing = e.file_name().to_string_lossy().starts_with("import-");
            if p == staging || importing || md.file_type().is_symlink() {
                continue;
            }
            let age = md
                .modified()
                .ok()
                .and_then(|t| t.elapsed().ok())
                .map(|d| d.as_secs_f64())
                .unwrap_or(0.0);
            if age < TMP_MAX_AGE {
                continue;
            }
            if (if md.is_dir() {
                std::fs::remove_dir_all(&p)
            } else {
                std::fs::remove_file(&p)
            })
            .is_ok()
            {
                n += 1
            }
        }
        n
    }

    fn signed_in_accounts(&self) -> Vec<Value> {
        let Some(s) = &self.sessions else {
            return vec![];
        };
        s.accounts.list()["accounts"]
            .as_array()
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .filter(|a| SIGN_IN_TYPES.contains(&a["type"].as_str().unwrap_or("")))
            .collect()
    }

    fn token_count(&self) -> usize {
        match self.vault() {
            None => usize::from(self.ctx.paths.root.join("tokens.json").is_file()),
            Some(v) => self
                .signed_in_accounts()
                .iter()
                .filter(|a| {
                    v.get(a["id"].as_str().unwrap_or(""))
                        .ok()
                        .flatten()
                        .is_some()
                })
                .count(),
        }
    }

    /// Forget every stored sign-in token. The accounts stay listed and ask for a new sign-in when they are used.
    pub fn clear_tokens(&self) -> VxResult<Value> {
        let mut n = 0;
        let mut failed = 0;
        if let (Some(s), Some(v)) = (&self.sessions, self.vault()) {
            for a in self.signed_in_accounts() {
                let id = a["id"].as_str().unwrap_or("");
                let held = v.get(id).ok().flatten().is_some();
                match s.sign_out(id) {
                    Ok(_) if held => n += 1,
                    Ok(_) => {}
                    Err(e) => {
                        tracing::warn!("Could not sign out {id}: {e}");
                        failed += 1
                    }
                }
            }
        } else {
            let leftover = self.ctx.paths.root.join("tokens.json");
            if leftover.is_file() {
                std::fs::remove_file(&leftover).map_err(|e| {
                    VxError::validation(format!("Could not remove the token file: {e}"))
                })?;
                n = 1;
            }
        }
        self.audit.record("clear_tokens", &[("count", json!(n))]);
        if failed > 0 {
            return Err(VxError::validation(format!(
                "Could not sign out {failed} account(s); {n} cleared"
            )));
        }
        Ok(json!({"cleared": n}))
    }
}
