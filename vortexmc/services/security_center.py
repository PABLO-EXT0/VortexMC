"""The Security & privacy page's backend: live protection status, clearing caches and stored tokens.

Status is not a list of promises: each protection is exercised when the page asks (a hostile URL is refused by the
allowlist, a fake token is removed by the redactor, `../` is refused by the path check), so a regression shows up as
a red line instead of staying silent.
"""
from __future__ import annotations

import importlib.util
import logging
import shutil
import sqlite3
import time
from pathlib import Path

from ..core.audit import AuditLog
from ..core.config import microsoft_login_enabled
from ..core.context import AppContext
from ..core.errors import ValidationError
from ..core.security import CSP, redact_text, safe_relative
from .download_hosts import ALLOWED_HOSTS, url_allowed
from .health_cache import TABLES as HEALTH_TABLES

log = logging.getLogger(__name__)

TMP_MAX_AGE = 3600


def _item(key: str, label: str, state: str, detail: str) -> dict:
    return {"id": key, "label": label, "state": state, "detail": detail}   # state: ok | warn | bad | off


def _refused(fn) -> bool:
    try:
        fn()
    except ValidationError:
        return True
    return False


class SecurityCenter:
    def __init__(self, ctx: AppContext, audit: AuditLog, sessions=None):
        self.ctx, self.audit, self.sessions = ctx, audit, sessions

    # --- status ---
    def status(self) -> dict:
        p = self.ctx.paths
        hosts_ok = not url_allowed("http://modrinth.com/x") and not url_allowed("https://example.invalid/x") and url_allowed("https://cdn.modrinth.com/x")
        redacts = "abcdef123456" not in redact_text("access_token=abcdef123456")
        paths_ok = _refused(lambda: safe_relative("../x")) and _refused(lambda: safe_relative("C:/x"))
        csp_ok = "script-src 'self'" in CSP and "unsafe-inline" not in CSP    # 'unsafe-eval' is pywebview's, see core/security.py
        items = [
            _item("hashes", "Downloads are hash-checked", "ok" if p.staging_dir.exists() else "warn",
                  "Every file is downloaded into a staging folder, compared with the hash the site published, and only then moved into place. A mismatch deletes it."),
            _item("hosts", "Trusted download sites only", "ok" if hosts_ok else "bad",
                  f"Downloads must use HTTPS and come from one of {len(ALLOWED_HOSTS)} sites ({', '.join(ALLOWED_HOSTS[:6])} and others). Other addresses are refused."),
            _item("paths", "Archives and paths are checked", "ok" if paths_ok else "bad",
                  "Modpacks, backups and imports are refused if they try to leave their folder, contain links, unpack to too much data or are compressed suspiciously well."),
            _item("csp", "The app page runs only its own code", "ok" if csp_ok else "bad",
                  "A strict content security policy blocks inline and remote scripts, frames and forms. Text from the web is never inserted as HTML."),
            _item("redaction", "Logs hide secrets", "ok" if redacts else "bad",
                  "Tokens, keys, e-mail addresses and your user name inside file paths are masked in the launcher log and in anything you export."),
            self._keys(),
            self._updates(),
        ]
        return {"items": items, "worst": "bad" if any(i["state"] == "bad" for i in items) else "warn" if any(i["state"] == "warn" for i in items) else "ok",
                "privacy": ["VortexMC sends no telemetry and no analytics.",
                            "It contacts only the sites it needs: Mojang, Modrinth, CurseForge, Adoptium, the loaders' own sites and GitHub for updates.",
                            "Discord presence is off unless you turn it on, and then shows only what you chose.",
                            "Diagnostics are written to a file on this computer. Nothing is uploaded."],
                "stats": self.stats()}

    def _keys(self) -> dict:
        if not microsoft_login_enabled():
            return _item("keys", "Sign-in tokens", "off", "Microsoft sign-in is switched off, so no sign-in tokens are stored. Offline profiles hold no secrets.")
        if importlib.util.find_spec("keyring") is None:
            return _item("keys", "Sign-in tokens", "warn", "No system keychain is installed, so tokens are kept in a file only your account can read.")
        kind = getattr(getattr(self.sessions, "vault", None), "kind", "keychain")
        return _item("keys", "Sign-in tokens", "ok" if kind == "keychain" else "warn",
                     "Tokens are kept in your system keychain." if kind == "keychain" else "The system keychain is not usable, so tokens are kept in a file only your account can read.")

    def _updates(self) -> dict:
        from ..release_info import UPDATE_PUBLIC_KEY, UPDATE_REPO
        if not (UPDATE_PUBLIC_KEY and UPDATE_REPO):
            return _item("updates", "Verified updates", "off", "Update checks are not set up in this build. Updates are never installed without a valid signature and a newer version.")
        return _item("updates", "Verified updates", "ok", "Updates are installed only when their signature and hash match and the version is newer.")

    def stats(self) -> dict:
        return {"cache_bytes": self._cache_bytes(), "audit_entries": len(self.audit.tail(5000)),
                "tokens": self._token_count(), "microsoft_login": microsoft_login_enabled()}

    # --- caches ---
    def _db_files(self) -> list[tuple[Path, tuple[str, ...]]]:
        return [(self.ctx.paths.db_file, ("api_cache",)), (self.ctx.paths.root / "health.db", HEALTH_TABLES)]

    def _cache_bytes(self) -> int:
        total = 0
        for db, _ in self._db_files():
            try:
                total += db.stat().st_size
            except OSError:
                pass
        return total

    def clear_caches(self) -> dict:
        """Empty the web-answer and compatibility-check caches and remove old temp files. Downloads in progress, instances,
        worlds and settings are not touched; everything cleared is fetched or computed again when needed."""
        before = self._cache_bytes()
        for db, tables in self._db_files():
            if not db.is_file():
                continue
            try:
                con = sqlite3.connect(db, timeout=5)
                try:
                    for t in tables:
                        con.execute(f"DELETE FROM {t}")
                    con.commit()
                    con.execute("VACUUM")
                finally:
                    con.close()
            except sqlite3.Error as e:
                log.warning("Could not clear %s: %s", db.name, e)
        removed = self._sweep_tmp()
        freed = max(0, before - self._cache_bytes())
        self.audit.record("clear_caches", freed=freed, temp_files=removed)
        return {"freed": freed, "temp_files": removed}

    def _sweep_tmp(self) -> int:
        tmp, staging, n = self.ctx.paths.tmp_dir, self.ctx.paths.staging_dir, 0
        if not tmp.is_dir():
            return 0
        for entry in tmp.iterdir():
            if entry == staging or entry.is_symlink():
                continue
            try:
                if time.time() - entry.stat().st_mtime < TMP_MAX_AGE:
                    continue
                if entry.is_dir():
                    shutil.rmtree(entry, ignore_errors=True)
                else:
                    entry.unlink()
                n += 1
            except OSError:
                continue
        return n

    # --- tokens ---
    def _token_count(self) -> int:
        vault = getattr(self.sessions, "vault", None)
        if vault is None:
            return 1 if (self.ctx.paths.root / "tokens.json").is_file() else 0
        try:
            accounts = self.sessions.accounts.list().get("accounts", [])
            return sum(1 for a in accounts if a.get("type") == "microsoft" and vault.get(a["id"]))
        except Exception:   # a locked keychain must not break the page
            return 0

    def clear_tokens(self) -> dict:
        """Forget every stored sign-in token. The accounts stay listed and ask for a new sign-in when they are used."""
        vault, n = getattr(self.sessions, "vault", None), 0
        if vault is not None:
            for a in self.sessions.accounts.list().get("accounts", []):
                if a.get("type") == "microsoft":
                    if vault.get(a["id"]):
                        n += 1
                    vault.delete(a["id"])
            self.sessions.publish()
        else:   # sign-in is off: only a file left from an earlier run can exist
            leftover = self.ctx.paths.root / "tokens.json"
            if leftover.is_file():
                try:
                    leftover.unlink()
                    n = 1
                except OSError as e:
                    raise ValidationError(f"Could not remove the token file: {e}") from e
        self.audit.record("clear_tokens", count=n)
        return {"cleared": n}
