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
from .horizon_build import (MIXINS_DEFAULT, VERSION, CommitMismatch, Plan, cache_key, estimate, groups, mismatch_details, read_record, record_matches,
                            resolve_commit, resolve_mixins, version_name)
from .horizon_buildenv import BuildRefused, LogSink, free_bytes, is_admin
from .horizon_bundle import hooks_needed
from .horizon_pipeline import Builder, HORIZON_REPO, MIXINS_REPO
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
PROFILE = "performance"
LOG_LINES = 200


class ChannelMismatch(VortexError):
    code = "channel_mismatch"


class HorizonNative:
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

    def versions_for(self, instance_id: str) -> list[dict]:
        """Built games that hold exactly this instance's mods, newest first. No other build can play here."""
        _, store = self._instance(instance_id)
        try:
            pairs = [(n.id, sha) for _, n, sha in store.enabled_native()]
        except ValidationError:
            return []
        folder = self.builder.at.versions
        found = []
        for path in folder.iterdir() if folder.is_dir() else ():
            record = read_record(path) if VERSION.match(path.name) else None
            if pairs and record_matches(record, pairs):
                found.append((path.joinpath(".installed").stat().st_mtime, path.name, record))
        return [{"value": name, "label": f"Built on {r.get('base_title') or r.get('base')}", "version": name, "commit": str(r.get("horizon"))[:7], "prepared": True}
                for _, name, r in sorted(found, reverse=True)]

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
        reply = self.commit_of(repo, ref)
        sha = reply.get("sha") if isinstance(reply, dict) else None
        if not isinstance(sha, str) or len(sha) != 40:
            raise VortexError(f"GitHub does not know commit {ref[:12]}")
        date = ((reply.get("commit") or {}).get("committer") or {}).get("date")
        known[key] = {"sha": sha, "date": date if isinstance(date, str) else ""}
        path.parent.mkdir(parents=True, exist_ok=True)
        write_json(path, known)
        return known[key]

    def _base_commit(self, build: dict) -> str:
        short = build["id"].rsplit("-", 1)[-1]
        if not build["id"].startswith("nightly-") or not all(c in "0123456789abcdef" for c in short):
            short = build["id"]
        return self._commit_fact(HORIZON_REPO, short)["sha"]

    # --- plan ---
    def _plan(self, instance: dict, store: ModStore) -> tuple[Plan | None, dict]:
        """(the build these mods need, the base it starts from). No plan when no native mod is on."""
        found = store.enabled_native()
        base = self._base(instance, store)
        if not found:
            return None, base
        natives = [n for _, n, _ in found]
        commit = resolve_commit(natives, lambda: self._base_commit(base))
        mixins = resolve_mixins(natives, lambda r: self._commit_fact(MIXINS_REPO, r)["date"])
        pairs = [(n.id, sha) for _, n, sha in found]
        key = cache_key(commit, mixins, RUST, PROFILE, pairs)
        name = version_name(commit, key)
        done = record_matches(read_record(self.builder.at.versions / name), pairs)
        case = "up_to_date" if done else "rebuild" if (self.builder.at.target / "fast").is_dir() else "first"
        plan = Plan(commit, mixins, [{"id": n.id, "version": n.version, "sha256": sha, "path": str(path)} for path, n, sha in found],
                    key, name, case, hooks_needed(natives), any(n.crates for n in natives))
        plan.estimate = estimate(case, windows="windows" in str(self.toolchains.target), have_rust=self.toolchains.installed() is not None,
                                 have_target=(self.builder.at.target / "release").is_dir(), free=free_bytes(self.root))
        return plan, base

    # --- state ---
    def _status(self, store: ModStore, on: list) -> dict:
        state = self._read_state(store)
        if not on:
            return {"state": "plain"}
        found = groups([n for _, n, _ in on])
        if len(found) > 1:
            return {"state": "mismatch", "groups": mismatch_details(found)}
        directory = self._version_dir(state.get("version"))
        pairs = [(n.id, sha) for _, n, sha in on]
        record = read_record(directory) if directory else None
        if record_matches(record, pairs) and state.get("base") not in (None, record.get("base")):
            return {"state": "needs_rebuild"}
        if record_matches(record, pairs):
            return {"state": "up_to_date", "version": state["version"], "base": record.get("base_title") or record.get("base"), "commit": str(record.get("horizon"))[:7]}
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
        prereq = None
        if not self._prereq_ok:
            prereq = self.toolchains.prerequisites()
            self._prereq_ok = prereq is None
        return {"mods": rows, "status": status, "prerequisites": prereq, "rust_ready": self.toolchains.installed() is not None,
                "channel": instance["horizon_channel"], "java_mods": store.java_mods(), "building": self._lock.locked(), "estimate": self._rough_estimate()}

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

    def review(self, instance_id: str) -> dict:
        instance, store = self._instance(instance_id)
        self.mod_store(instance_id)
        try:
            self.registry.index()    # a fresh look at signatures and takedowns; the saved copy serves when offline
        except VortexError as e:
            log.info("No registry index for this review: %s", e)
        plan, base = self._plan(instance, store)
        if plan is None:
            raise ValidationError("Turn on a native mod first")
        rows = self._rows_for_trust(plan, store)
        print_ = fingerprint(rows, plan.commit, plan.mixins, RUST)
        return {"review_id": self.gate.review(instance_id, print_), "fingerprint": print_, "mods": rows, "sentence": TRUST_SENTENCE,
                "commit": plan.commit[:7], "case": plan.case, "estimate": plan.estimate, "base": base.get("title", base["id"]),
                "warning": STRONG_WARNING if any(r["signature"] == "unsigned" for r in rows) else "",
                "note": REVIEWED_NOTE if any(r["source"] == "registry" for r in rows) else ""}

    def confirm(self, review_id: str, shown: str, accepted: object) -> str:
        token = self.gate.confirm(review_id, shown, accepted)
        self.audit.record("native_build_confirmed", fingerprint=shown[:16])
        return token

    def start(self, instance_id: str, token: object, tasks) -> dict:
        """Everything is read again from disk here. A token only opens the door for exactly what it was issued for."""
        instance, store = self._instance(instance_id)
        self.mod_store(instance_id)
        plan, base = self._plan(instance, store)
        print_ = fingerprint(self._rows_for_trust(plan, store), plan.commit, plan.mixins, RUST) if plan else ""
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

    def _run(self, instance_id: str, store: ModStore, plan: Plan, base: dict, task: Task) -> dict:
        sink = LogSink(self.builder.at.log)
        self._sinks[instance_id] = sink
        state = {"version": self._read_state(store).get("version"), "error": None, "finished": None, "base": base["id"]}
        try:
            self.audit.record("native_build_started", instance=instance_id, mods=[f"{m['id']}@{m['sha256'][:12]}" for m in plan.mods], commit=plan.commit[:7])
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

    def _played(self) -> set[str]:
        keep = set()
        for instance in self.instances.list()[0]:
            if instance.get("type") == "horizon":
                name = self._read_state(ModStore(self.instances.game_dir(instance["id"]))).get("version")
                if isinstance(name, str):
                    keep.add(name)
        return keep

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

    def registry_search(self, query: str, kind: str) -> dict:
        builds = self.horizon.builds()
        game = builds[0]["minecraft"] if builds else "26.3"
        return {"hits": self.registry.search(query, kind, game)}

    def registry_install(self, instance_id: str, project_id: str, task: Task) -> dict:
        store = self.mod_store(instance_id)
        builds = self.horizon.builds()
        info = self.registry.install(store, project_id, task, builds[0]["minecraft"] if builds else "26.3")
        self.audit.record("horizon_mod_installed", instance=instance_id, mod=info.id, sha256=info.sha256[:16], source="registry")
        return {"id": info.id, "kind": info.kind, "version": info.version}


DEFAULT_MIXINS = MIXINS_DEFAULT
__all__ = ["HorizonNative", "CommitMismatch", "DEFAULT_MIXINS", "TRUST_SENTENCE"]
