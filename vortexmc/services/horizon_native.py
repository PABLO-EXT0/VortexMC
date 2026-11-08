"""Native mods for one Horizon instance, start to finish: what is installed, what state its build is in, the trust gate
in front of every build, and which program a launch should run. Reading a mod never runs it; only `start` compiles, and
only with a fresh token from `horizon_trust`.
"""
from __future__ import annotations

import logging
import shutil
import threading
import time
from pathlib import Path
from typing import Callable

from ..core.audit import AuditLog
from ..core.errors import TaskCancelled, ValidationError, VortexError
from ..core.fsutil import read_json, write_bytes, write_json
from ..core.paths import Paths
from ..core.tasks import SubTask, Task
from .downloader import Downloader
from .horizon import EXE, Horizon, HorizonSetup
from .horizon_build import (MIXINS_DEFAULT, VERSION, CommitMismatch, Plan, cache_key, estimate, foreign_mods, groups, mismatch_details, read_record,
                            record_matches, resolve_commit, resolve_mixins, version_name)
from .horizon_buildenv import BuildRefused, LogSink, free_bytes, is_admin
from .horizon_bundle import hooks_needed
from .horizon_buildcache import BuildCache
from .horizon_pipeline import Builder, HORIZON_REPO, MIXINS_REPO
from .horizon_profiles import DEFAULT_PROFILE, Options, clean_profile
from .horizon_registry import Registry
from .horizon_store import ModStore
from .horizon_toolchain import VERSION as RUST, ToolchainManager
from .horizon_trust import TrustGate, fingerprint
from .instances import Instances
from .net import fetch_json

log = logging.getLogger(__name__)

STATE = ".vortex/horizon-native.json"
COMMITS = "commits.json"
COMMIT_API = "https://api.github.com/repos/{repo}/commits/{ref}"
TRUST_SENTENCE = "This compiles and runs code from these mods on your computer."
STRONG_WARNING = ("Some of these mods are unsigned and did not come from Horizon's registry. Nobody has reviewed them. "
                  "Only continue if you trust their author and have read the source.")
REVIEWED_NOTE = "A listing is not an endorsement: the registry reviews a project once, and later releases are only machine-checked."
LOG_LINES = 200
LOOKUP_TRIES, LOOKUP_PAUSE = 3, 1.0
TRY_WARNING = ("These mods were made for other Horizon versions and will be built on a different one. Nobody has tested this combination: "
               "it may not build, or the game may crash. Mods that stop the build are left out when that option is on.")


class ChannelMismatch(VortexError):
    code = "channel_mismatch"


class HorizonNative(BuildCache):
    def __init__(self, paths: Paths, horizon: Horizon, instances: Instances, downloader: Downloader, audit: AuditLog,
                 is_active: Callable[[str], bool], *, registry: Registry | None = None, toolchains: ToolchainManager | None = None,
                 builder: Builder | None = None, gate: TrustGate | None = None, admin: Callable[[], bool] = is_admin,
                 commit_of: Callable[[str, str], dict] | None = None):
        self.root = horizon.root / "native"
        self.horizon, self.instances, self.audit, self.is_active = horizon, instances, audit, is_active
        self.registry = registry or Registry(horizon.root / "registry", downloader)
        self.toolchains = toolchains or ToolchainManager(self.root / "rust", downloader)
        self.builder = builder or Builder(self.root, downloader, self.toolchains)
        self.gate, self.admin = gate or TrustGate(), admin
        self.commit_of = commit_of or (lambda repo, ref: fetch_json(COMMIT_API.format(repo=repo, ref=ref))[0])
        self._lock = threading.Lock()
        self._sinks: dict[str, LogSink] = {}
        self._prereq_ok = False
        self.on_changed: Callable[[str], None] | None = None   # (instance_id): a build ended, so the instance's health may have changed (game.py)
        self.keep_sets: Callable[[str], list[set[str]]] = lambda _: []   # set ids of an instance's saved mod sets, from `Sets`

    # --- helpers ---
    def _instance(self, instance_id: str) -> tuple[dict, ModStore]:
        instance = self.instances.get(instance_id)
        if instance.get("type") != "horizon":
            raise ValidationError("Native mods are for Horizon instances")
        return instance, ModStore(self.instances.folder(instance_id))

    def store(self, instance_id: str) -> ModStore:
        return self._instance(instance_id)[1]

    def mod_store(self, instance_id: str) -> ModStore:
        """For anything that adds a mod or builds one. Nightly plays unmodified, so it stops here."""
        instance, store = self._instance(instance_id)
        if instance.get("horizon_channel") != "native":
            raise ChannelMismatch("Nightly instances play unmodified Horizon, so mods cannot be added. Use Convert to Native to get a modded copy.")
        return store

    def base_of(self, instance_id: str) -> dict:
        instance, store = self._instance(instance_id)
        return self._base(instance, store)

    def _base(self, instance: dict, store: ModStore) -> dict:
        """The official build a Native instance sits on: pinned once built, moved only by `set_base`."""
        pinned = self._read_state(store).get("base")
        if isinstance(pinned, str) and any(b["id"] == pinned for b in self.horizon.builds()):
            return self.horizon.build(pinned)
        return self.horizon.build("")

    def set_base(self, instance_id: str, build_id: str) -> None:
        store = self.mod_store(instance_id)
        self._write_state(store, {**self._read_state(store), "base": build_id})

    @staticmethod
    def _read_state(store: ModStore) -> dict:
        data = read_json(store.game_dir / STATE)
        return data if isinstance(data, dict) else {}

    @staticmethod
    def _write_state(store: ModStore, data: dict) -> None:
        path = store.game_dir / STATE
        path.parent.mkdir(parents=True, exist_ok=True)
        write_json(path, data)

    def _version_dir(self, name: object) -> Path | None:
        return self.builder.at.versions / name if isinstance(name, str) and VERSION.match(name) else None

    def _commit_fact(self, repo: str, ref: str) -> dict:
        """A commit's full id and date. Kept, so a rebuild needs no network."""
        path = self.root / COMMITS
        known = read_json(path)
        known = known if isinstance(known, dict) else {}
        key = f"{repo}@{ref}"
        if isinstance(known.get(key), dict):
            return known[key]
        reply = self._ask_github(repo, ref)
        sha = reply.get("sha") if isinstance(reply, dict) else None
        if not isinstance(sha, str) or len(sha) != 40:
            raise VortexError(f"GitHub does not know commit {ref[:12]}")
        date = ((reply.get("commit") or {}).get("committer") or {}).get("date")
        known[key] = {"sha": sha, "date": date if isinstance(date, str) else ""}
        path.parent.mkdir(parents=True, exist_ok=True)
        write_json(path, known)
        return known[key]

    def _ask_github(self, repo: str, ref: str) -> dict:
        """GitHub's API answers 5xx now and then, and unauthenticated calls are rationed. Try three times, then say what to do."""
        for attempt in range(LOOKUP_TRIES):
            try:
                return self.commit_of(repo, ref)
            except VortexError as e:
                if attempt == LOOKUP_TRIES - 1:
                    raise VortexError(f"GitHub is busy or not reachable right now ({e.message}). Try again in a minute, or build on one of the mods' own commits.",
                                      details={"retry": True}) from e
                time.sleep(LOOKUP_PAUSE * (attempt + 1))
        raise VortexError("GitHub could not be asked")    # unreachable

    def _base_commit(self, build: dict) -> str:
        short = build["id"].rsplit("-", 1)[-1]
        if not build["id"].startswith("nightly-") or not all(c in "0123456789abcdef" for c in short):
            short = build["id"]
        return self._commit_fact(HORIZON_REPO, short)["sha"]

    # --- plan ---
    def _plan(self, instance: dict, store: ModStore, options: Options | None = None) -> tuple[Plan | None, dict]:
        """(the build these mods need, the base it starts from). No plan when no native mod is on."""
        found = store.enabled_native()
        base = self._base(instance, store)
        options = (options or Options()).with_profile(self._read_state(store).get("profile"))
        if not found:
            return None, base
        natives = [n for _, n, _ in found]
        commit = resolve_commit(natives, lambda: self._base_commit(base), options.strategy, lambda c: self._commit_fact(HORIZON_REPO, c)["date"], options.commit)
        mixins = resolve_mixins(natives, lambda r: self._commit_fact(MIXINS_REPO, r)["date"])
        pairs = [(n.id, sha) for _, n, sha in found]
        key = cache_key(commit, mixins, RUST, options.profile, pairs)
        name = version_name(commit, key)
        done = record_matches(read_record(self.builder.at.versions / name), pairs)
        folder = "release" if options.profile == "release" else "fast"
        case = "up_to_date" if done else "rebuild" if (self.builder.at.target / folder).is_dir() else "first"
        plan = Plan(commit, mixins, [{"id": n.id, "version": n.version, "sha256": sha, "path": str(path)} for path, n, sha in found],
                    key, name, case, hooks_needed(natives), any(n.crates for n in natives),
                    profile=options.profile, strategy=options.strategy, isolate=options.isolate, foreign=foreign_mods(natives, commit))
        plan.estimate = estimate(case, windows="windows" in str(self.toolchains.target), have_rust=self.toolchains.installed() is not None,
                                 have_target=(self.builder.at.target / "release").is_dir(), free=free_bytes(self.root))
        return plan, base

    # --- state ---
    def _status(self, store: ModStore, on: list) -> dict:
        state = self._read_state(store)
        if not on:
            return {"state": "plain"}
        wanted = clean_profile(state.get("profile")) or DEFAULT_PROFILE
        pairs = [(n.id, sha) for _, n, sha in on]
        directory = self._version_dir(state.get("version"))
        record = read_record(directory) if directory else None
        if record_matches(record, pairs):
            built = clean_profile(record.get("profile")) or DEFAULT_PROFILE
            if built != wanted:
                return {"state": "needs_rebuild", "why": "profile", "built_profile": built}
            if state.get("base") not in (None, record.get("base")):
                return {"state": "needs_rebuild", "why": "base"}
            return {"state": "up_to_date", "version": state["version"], "base": record.get("base_title") or record.get("base"), "commit": str(record.get("horizon"))[:7],
                    "profile": built, "seconds": record.get("seconds") if isinstance(record.get("seconds"), int) else None, "first": record.get("first") is True,
                    "strategy": record.get("strategy") if record.get("strategy") in ("newest", "base") else "",
                    "left_out": [{"id": str(m.get("id"))[:64], "reason": m.get("reason") if m.get("reason") in ("other_version", "stopped") else "stopped"}
                                 for m in (record.get("left_out") or []) if isinstance(m, dict)][:32],
                    "foreign": [{"id": str(m.get("id"))[:64], "commit": str(m.get("commit"))[:7]} for m in (record.get("foreign") or []) if isinstance(m, dict)][:32]}
        found = groups([n for _, n, _ in on])
        if len(found) > 1:
            return {"state": "mismatch", "groups": mismatch_details(found)}
        if state.get("error"):
            return {"state": "failed", "error": str(state["error"])[:600]}
        return {"state": "needs_rebuild" if state.get("version") else "not_built"}

    def view(self, instance_id: str) -> dict:
        instance, store = self._instance(instance_id)
        rows = store.rows()
        for row in rows:
            path = store.game_dir / row["file"]
            row["signature"] = self.registry.signature_status(row["id"], row["sha256"], path) if row["sha256"] else "unsigned"
            row["revoked"] = self.registry.revoked(row["id"], row["sha256"]) if row["sha256"] else None
        try:
            on = store.enabled_native()
            status = self._status(store, on)
        except ValidationError as e:
            status = {"state": "failed", "error": e.message}
        try:
            base_title = self._base(instance, store).get("title", "")
        except VortexError:
            base_title = ""
        prereq = None
        if not self._prereq_ok:
            prereq = self.toolchains.prerequisites()
            self._prereq_ok = prereq is None
        return {"mods": rows, "status": status, "prerequisites": prereq, "rust_ready": self.toolchains.installed() is not None,
                "channel": instance["horizon_channel"], "java_mods": store.java_mods(), "building": self._lock.locked(), "estimate": self._rough_estimate(),
                "profile": clean_profile(self._read_state(store).get("profile")) or DEFAULT_PROFILE, "base_title": base_title}

    def _rough_estimate(self) -> dict:
        """For the panel, with no network: the review works out the real one."""
        rebuild = (self.builder.at.target / "fast").is_dir()
        return estimate("rebuild" if rebuild else "first", windows="windows" in str(self.toolchains.target),
                        have_rust=self.toolchains.installed() is not None, free=free_bytes(self.root))

    def log_tail(self, instance_id: str) -> dict:
        self._instance(instance_id)
        sink = self._sinks.get(instance_id)
        if sink:
            return {"lines": list(sink.tail)[-LOG_LINES:], "live": True}
        try:
            text = self.builder.at.log.read_text(encoding="utf-8", errors="replace")
        except OSError:
            text = ""
        return {"lines": text.splitlines()[-LOG_LINES:], "live": False}

    # --- trust gate ---
    def _rows_for_trust(self, plan: Plan, store: ModStore) -> list[dict]:
        sources = store._sources()
        rows = []
        for mod in plan.mods:
            path = Path(mod["path"])
            if reason := self.registry.revoked(mod["id"], mod["sha256"]):
                raise ValidationError(f"{mod['id']} was taken down: {reason}")
            signature = self.registry.signature_status(mod["id"], mod["sha256"], path)
            note = sources.get(f"horizon-native-mods/{path.name}")
            # The note in the instance says where a file came from; only the index can make that "registry".
            source = "registry" if signature != "unsigned" else "local" if not isinstance(note, dict) or note.get("source") != "registry" else "unverified"
            rows.append({"id": mod["id"], "version": mod["version"], "sha256": mod["sha256"], "signature": signature, "source": source})
        return rows

    def review(self, instance_id: str, options: object = None) -> dict:
        instance, store = self._instance(instance_id)
        self.mod_store(instance_id)
        try:
            self.registry.index()    # a fresh look at signatures and takedowns; the saved copy serves when offline
        except VortexError as e:
            log.info("No registry index for this review: %s", e)
        plan, base = self._plan(instance, store, Options.read(options))
        if plan is None:
            raise ValidationError("Turn on a native mod first")
        rows = self._rows_for_trust(plan, store)
        print_ = fingerprint(rows, plan.commit, plan.mixins, RUST, plan.tag())
        return {"review_id": self.gate.review(instance_id, print_), "fingerprint": print_, "mods": rows, "sentence": TRUST_SENTENCE,
                "commit": plan.commit[:7], "case": plan.case, "estimate": plan.estimate, "base": base.get("title", base["id"]),
                "profile": plan.profile, "strategy": plan.strategy, "isolate": plan.isolate, "foreign": plan.foreign,
                "try_warning": TRY_WARNING if plan.foreign else "",
                "warning": STRONG_WARNING if any(r["signature"] == "unsigned" for r in rows) else "",
                "note": REVIEWED_NOTE if any(r["source"] == "registry" for r in rows) else ""}

    def confirm(self, review_id: str, shown: str, accepted: object) -> str:
        token = self.gate.confirm(review_id, shown, accepted)
        self.audit.record("native_build_confirmed", fingerprint=shown[:16])
        return token

    def start(self, instance_id: str, token: object, tasks, options: object = None) -> dict:
        """Everything is read again from disk here. A token only opens the door for exactly what it was issued for."""
        instance, store = self._instance(instance_id)
        self.mod_store(instance_id)
        plan, base = self._plan(instance, store, Options.read(options))
        print_ = fingerprint(self._rows_for_trust(plan, store), plan.commit, plan.mixins, RUST, plan.tag()) if plan else ""
        self.gate.consume(token, instance_id, print_)
        if self.admin():
            raise BuildRefused("VortexMC will not compile mods as an administrator. Start it as your normal user.")
        if self.is_active(instance_id):
            raise ValidationError("Stop the game before building")
        if gaps := self.toolchains.prerequisites():
            raise BuildRefused(gaps["message"], details=gaps)
        self._prereq_ok = True
        if not self._lock.acquire(blocking=False):
            raise ValidationError("A build is already running")
        try:
            task = tasks.start("Preparing the modded game", lambda t: self._run(instance_id, store, plan, base, t))
        except BaseException:
            self._lock.release()
            raise
        return task.to_dict()

    def _announce_change(self, instance_id: str) -> None:
        """After a build, finished or not: the \"modded game needs preparing\" alert must clear (or stay) without anyone opening the page."""
        if self.on_changed is None:
            return
        try:
            self.on_changed(instance_id)
        except Exception:
            log.exception("Could not re-check %s after the build", instance_id)

    def _run(self, instance_id: str, store: ModStore, plan: Plan, base: dict, task: Task) -> dict:
        sink = LogSink(self.builder.at.log)
        self._sinks[instance_id] = sink
        kept = self._read_state(store)
        state = {"version": kept.get("version"), "error": None, "finished": None, "base": base["id"], "profile": plan.profile}
        try:
            self.audit.record("native_build_started", instance=instance_id, mods=[f"{m['id']}@{m['sha256'][:12]}" for m in plan.mods], commit=plan.commit[:7],
                              profile=plan.profile, strategy=plan.strategy or "none", isolate=plan.isolate)
            task.update(0.0, "Preparing the base game", "base")
            gap = self.horizon.check(base) if base.get("prepared") else "not prepared"
            if gap:
                base = self.horizon.prepare(SubTask(task, 0.0, 0.08), base["id"])
            task.check_cancelled()
            final = self.builder.at.versions / plan.version
            if not record_matches(read_record(final), [(m["id"], m["sha256"]) for m in plan.mods]):
                self.builder.build(plan, self.horizon.build_dir(base["id"]), base, task, sink)
            else:
                write_bytes(final / ".installed", b"")
            state["version"] = plan.version
            self._write_state(store, {**state, "finished": time.time()})
            self.builder.prune(self._played())
            self.audit.record("native_build_done", instance=instance_id, version=plan.version)
            return {"version": plan.version}
        except TaskCancelled:
            self._write_state(store, state)
            sink.write("Cancelled.")
            raise
        except Exception as e:
            message = getattr(e, "message", str(e))
            sink.write(f"Build failed: {message}")
            self._write_state(store, {**state, "error": message[:600]})
            self.audit.record("native_build_failed", instance=instance_id)
            raise
        finally:
            shutil.rmtree(self.builder.at.fresh, ignore_errors=True)
            self._sinks.pop(instance_id, None)
            sink.close()
            self._lock.release()
            self._announce_change(instance_id)

    # --- launching ---
    def client_for(self, instance: dict) -> tuple[Path, str] | None:
        """(the modded program, the base build id), or None to play plain Horizon. Never runs a build for a different set of
        mods than the ones turned on: a mod the player turned off must stop running. Refuses instead of guessing."""
        store = ModStore(self.instances.game_dir(instance["id"]))
        try:
            on = store.enabled_native()
        except ValidationError as e:
            raise HorizonSetup(f"A native mod cannot be read: {e.message}") from e
        kept = []
        for path, native, sha in on:
            reason = self.registry.revoked(native.id, sha)
            if reason:   # the saved index: a launch never waits on the network
                store.toggle(f"horizon-native-mods/{path.name}", False)
                log.warning("Turned off %s: %s", native.id, reason)
                raise HorizonSetup(f"{native.id} was taken down and is now off: {reason} Prepare the modded game again.")
            kept.append((native.id, sha))
        if not kept:
            return None
        chosen = str(instance.get("horizon_build") or "")
        directory = self._version_dir(chosen or self._read_state(store).get("version"))
        record = read_record(directory) if directory else None
        if not record_matches(record, kept):
            raise HorizonSetup("Your native mods changed since the last build. Open the instance's Mods tab and prepare the modded game, or turn them off.")
        program = directory / f"horizon-client{EXE}"
        if not program.is_file():
            raise HorizonSetup("The modded game is missing. Prepare it again on the Mods tab.")
        return program, str(record.get("base") or "")


DEFAULT_MIXINS = MIXINS_DEFAULT
__all__ = ["HorizonNative", "CommitMismatch", "DEFAULT_MIXINS", "TRUST_SENTENCE"]
