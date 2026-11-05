"""The compatibility checker: builds what the rules need, runs them, remembers the answer, gates launches.

`check` is the fast path (cached by file hash, local files only, no network): it runs before every launch and when a
page opens. The background scan (`refresh_async`) adds what needs the network (Modrinth's incompatible dependencies)
and re-runs the check when that changes the answer. Findings the person ignored (with a reason) are listed apart
and never count towards the badge or the launch gate.
"""
from __future__ import annotations

import logging
import threading
import time
from pathlib import Path

from ..core.errors import NotFoundError, ValidationError, VortexError
from ..core.events import EventBus
from ..core.fsutil import read_json, write_json
from ..core.osutil import total_memory_mb
from .content_store import ContentStore
from .crash import Crashes
from .health_cache import HealthCache
from .health_remote import Remote
from .health_rules import RANK, RULES_VERSION, Ctx, per_mod_check, run_all
from .health_rules.java import required_java
from .health_scan import ModIndex
from .instances import Instances
from .java_detect import probe
from .repair import Repair

log = logging.getLogger(__name__)

MAX_IGNORED = 200
BACKGROUND = 2


class LaunchBlocked(VortexError):
    code = "launch_blocked"


def summarize(findings: list[dict], checked: float) -> dict:
    counts = {s: sum(1 for f in findings if f["severity"] == s) for s in ("red", "amber", "blue")}
    worst = next((s for s in ("red", "amber", "blue") if counts[s]), "")
    return {"worst": worst, "counts": counts, "checked": checked}


class Health:
    def __init__(self, instances: Instances, store: ContentStore, repair: Repair, crashes: Crashes, cache: HealthCache,
                 remote: Remote, bus: EventBus, index: ModIndex | None = None):
        self.instances, self.store, self.repair, self.crashes = instances, store, repair, crashes
        self.cache, self.remote, self.bus = cache, remote, bus
        self.index = index or ModIndex(cache)
        self.native_mods = None    # Horizon's native mods of a game folder, set in game.py
        self.horizon_facts = None  # Horizon's installed mods with what is known about them, set in game.py
        self._lock = threading.RLock()
        self._running: set[str] = set()
        self._probes: dict[tuple, dict | None] = {}
        self._last: dict[str, dict] = {}
        self.on_repair = None   # (instance_id, name, finding) -> None; the notification center

    # --- storage next to the instance ---
    def _file(self, instance_id: str) -> Path:
        return self.instances.game_dir(instance_id).parent / "health.json"

    def _state(self, instance_id: str) -> dict:
        data = read_json(self._file(instance_id))
        return data if isinstance(data, dict) else {"version": 1, "ignored": {}, "summary": None}

    def _save(self, instance_id: str, state: dict) -> None:
        try:
            write_json(self._file(instance_id), state)
        except VortexError as e:
            log.warning("Could not save health state: %s", e.message)

    # --- building what the rules need ---
    def _probe(self, path: str) -> dict | None:
        try:
            st = Path(path).stat()
        except OSError:
            return None
        key = (path, st.st_size, st.st_mtime_ns)
        if key not in self._probes:
            stored = self.cache.get_many("mod_checks", [f"java|{key}"]).get(f"java|{key}")
            if stored is None:
                stored = probe(Path(path)) or False
                self.cache.put_many("mod_checks", {f"java|{key}": stored})
            self._probes[key] = stored or None
        return self._probes[key]

    def _context(self, instance_id: str) -> Ctx:
        instance = self.instances.get(instance_id)
        game = self.instances.game_dir(instance_id)
        tracked = self.store.read(instance_id)
        mc, loader, lv = instance["mc_version"], instance.get("loader") or "", instance.get("loader_version") or ""
        horizon = instance.get("type") == "horizon"
        ctx = Ctx(instance=instance, game_dir=game, mc=mc, loader=loader, loader_version=lv,
                  mods=self.index.read(game / "mods", tracked), system_mb=total_memory_mb(),
                  crashes=self.crashes.history(instance_id), remote=self.remote.cached(tracked))
        if horizon:
            if self.native_mods:
                try:
                    ctx.native_mods = self.native_mods(game)
                except VortexError as e:
                    ctx.native_error = e.message
            if self.horizon_facts:
                try:
                    ctx.horizon_facts = self.horizon_facts(instance_id)
                except VortexError as e:
                    log.info("No Horizon mod facts for %s: %s", instance_id, e)
            return ctx
        ctx.version_meta, _ = self.repair.local_meta(instance)
        ctx.java_required = required_java(mc, ctx.version_meta)
        override = instance.get("java_path") or ""
        if override:
            ctx.java_info = self._probe(override)
            ctx.java_failed = ctx.java_info is None
        ctx.files = self.repair.local_state(instance)
        accepted = ctx.accepted
        keys = {m.path: f"{m.sha1}|{mc}|{loader}|{lv}|{RULES_VERSION}" for m in ctx.enabled if m.sha1}
        stored = self.cache.get_many("mod_checks", keys.values())
        fresh = {}
        for m in ctx.enabled:
            key = keys.get(m.path)
            if key in stored:
                ctx.per_mod[m.path] = stored[key]
            else:
                ctx.per_mod[m.path] = per_mod_check(m, mc, loader, lv, accepted)
                if key:
                    fresh[key] = ctx.per_mod[m.path]
        self.cache.put_many("mod_checks", fresh)
        return ctx

    # --- the check ---
    def check(self, instance_id: str, *, announce: bool = True) -> dict:
        ctx = self._context(instance_id)
        found = run_all(ctx)
        now = time.time()
        with self._lock:
            state = self._state(instance_id)
            ignored = state.get("ignored", {})
            shown = [f for f in found if f["id"] not in ignored]
            hidden = [{**f, "reason": ignored[f["id"]].get("reason", "")} for f in found if f["id"] in ignored]
            summary = summarize(shown, now)
            old = self._last.get(instance_id) or state.get("summary") or {}
            state["summary"] = summary
            self._save(instance_id, state)
            self._last[instance_id] = summary
        if announce and (old.get("worst"), old.get("counts")) != (summary["worst"], summary["counts"]):
            self.bus.emit("health", {"instance_id": instance_id, "summary": summary})
            self._suggest_repair(instance_id, shown)
        projects = {}
        for f in shown:
            for m in f["mods_involved"]:
                entry = next((x.entry for x in ctx.mods if x.path == m["path"]), {})
                if entry.get("project_id"):
                    key = f"{entry.get('source')}:{entry['project_id']}"
                    if key not in projects or RANK[f["severity"]] < RANK[projects[key]]:
                        projects[key] = f["severity"]
        return {"instance_id": instance_id, "findings": shown, "ignored": hidden, "summary": summary, "mods": len(ctx.enabled),
                "projects": projects, "last_crash": self.crashes.last(instance_id)}

    def _suggest_repair(self, instance_id: str, shown: list[dict]) -> None:
        damaged = next((f for f in shown if f["rule_id"] in ("files_damaged", "files_loader")), None)
        if damaged is None or self.on_repair is None:
            return
        try:
            self.on_repair(instance_id, self.instances.get(instance_id).get("name", ""), damaged)
        except Exception:
            log.exception("Could not announce the repair suggestion")

    def problems_by_mod(self, instance_id: str) -> dict[str, list[dict]]:
        """{mod path: [{id, severity, title}]}, worst first, for the marks in the mod list."""
        out: dict[str, list[dict]] = {}
        for f in self.check(instance_id, announce=False)["findings"]:
            for m in f["mods_involved"]:
                out.setdefault(m["path"], []).append({"id": f["id"], "severity": f["severity"], "title": f["title"]})
        for rows in out.values():
            rows.sort(key=lambda r: RANK[r["severity"]])
        return out

    # --- launch gate ---
    def gate(self, instance_id: str, confirmed: bool) -> dict:
        """Called before every launch. Red findings stop it until the person confirms; returns the summary otherwise."""
        report = self.check(instance_id)
        red = [f for f in report["findings"] if f["severity"] == "red"]
        if red and not confirmed:
            top = [{"id": f["id"], "title": f["title"], "detail": f["detail"], "evidence": f["evidence"]} for f in red[:6]]
            raise LaunchBlocked(f"{len(red)} problem{'s' if len(red) != 1 else ''} will probably stop the game from starting",
                                details={"findings": top, "total": len(red), "type": self.instances.get(instance_id).get("type", "")})
        if red:
            log.info("Launching %s despite %d red findings (confirmed)", instance_id, len(red))
        return report["summary"]

    # --- summaries for cards and the launch button ---
    def summaries(self, instance_ids: list[str]) -> dict[str, dict | None]:
        """Last known summary per instance, at once; instances never checked are scanned in the background."""
        out: dict[str, dict | None] = {}
        for iid in instance_ids:
            try:
                s = self._last.get(iid) or self._state(iid).get("summary")
            except VortexError:
                continue
            out[iid] = s
            if not s:
                self.refresh_async(iid)
        return out

    def refresh_async(self, instance_id: str) -> None:
        """Background scan: look up what needs the network, re-check, tell the UI if the answer changed."""
        with self._lock:
            if instance_id in self._running or len(self._running) >= BACKGROUND:
                return
            self._running.add(instance_id)

        def work() -> None:
            try:
                entries = self.store.read(instance_id)
                if self.remote.missing(entries):
                    self.remote.fill(entries)
                self.check(instance_id)
            except (VortexError, OSError) as e:
                log.info("Background health scan of %s stopped: %s", instance_id, e)
            except Exception:
                log.exception("Background health scan crashed")
            finally:
                with self._lock:
                    self._running.discard(instance_id)
        threading.Thread(target=work, name=f"health-{instance_id[:12]}", daemon=True).start()

    # --- ignoring ---
    def ignore(self, instance_id: str, finding_id: str, reason: str) -> dict:
        if not isinstance(reason, str) or not reason.strip():
            raise ValidationError("Say why you are ignoring it, so you remember later")
        report = self.check(instance_id, announce=False)
        found = next((f for f in report["findings"] if f["id"] == finding_id), None)
        if found is None:
            raise NotFoundError("That problem is already gone")
        with self._lock:
            state = self._state(instance_id)
            ignored = state.setdefault("ignored", {})
            if len(ignored) >= MAX_IGNORED:
                raise ValidationError("Too many ignored warnings. Un-ignore some first.")
            ignored[finding_id] = {"reason": reason.strip()[:200], "time": time.time(), "title": found["title"][:120]}
            self._save(instance_id, state)
        return self.check(instance_id)

    def unignore(self, instance_id: str, finding_id: str) -> dict:
        with self._lock:
            state = self._state(instance_id)
            state.get("ignored", {}).pop(finding_id, None)
            self._save(instance_id, state)
        return self.check(instance_id)

    def find(self, instance_id: str, finding_id: str, fix_index: int) -> tuple[dict, dict]:
        """(finding, fix) as the checker sees them now. The UI only ever names a finding and a fix number."""
        report = self.check(instance_id, announce=False)
        found = next((f for f in report["findings"] if f["id"] == finding_id), None)
        if found is None:
            raise NotFoundError("That problem is already gone. Check again.")
        if not isinstance(fix_index, int) or isinstance(fix_index, bool) or not 0 <= fix_index < len(found["fixes"]):
            raise ValidationError("Unknown fix")
        return found, found["fixes"][fix_index]
