"""Builds a modded game: fetch, stage, compile, install. Only `horizon_native` may call this, after the trust gate.

Order and commands follow Horizon's docs/native-mods.md. Everything lands under `<data>/horizon/native/`. The base
build and its prepared resources are read, never written: a failed or cancelled build leaves a `.partial` that is
deleted, and the base still plays. Crates download first, then every compile runs with Cargo offline.
"""
from __future__ import annotations

import logging
import os
import re
import shutil
import tarfile
import time
import tomllib
from dataclasses import dataclass
from pathlib import Path

from ..core.errors import TaskCancelled, ValidationError, VortexError
from ..core.fsutil import write_bytes, write_json
from ..core.security import hash_file, safe_extract
from ..core.tasks import SubTask, Task
from .downloader import Downloader, Item
from .horizon_build import HOOKS_FILE, MIXINS_DEFAULT, RECORD, Plan, hooks_in, locked_crates_only
from .horizon_buildenv import BuildRefused, LogSink, parse_progress, require_room, run_tool, scrubbed_env, tree_bytes
from .horizon_bundle import MIXIN, unpack_native
from .horizon_profiles import MAX_TRIES, cargo_for, culprits
from .horizon_toolchain import EXE, VERSION, Toolchain, ToolchainManager

log = logging.getLogger(__name__)

HORIZON_REPO = "horizon-rust/horizon"
MIXINS_REPO = "horizon-rust/horizon-mixins"
ARCHIVE = "https://codeload.github.com/{repo}/tar.gz/{commit}"
FEATURES = "horizon-client/mods"
OWN_FILES = {f"horizon-client{EXE}", "Horizon.app", RECORD, "native-data", ".installed", "vortexmc-build.json"}
SPARE_BUILDS = 3
MAX_TARGET_BYTES = 30 * 1024 ** 3
PIN_LINE = re.compile(r'^(\s*horizon_revision\s*=\s*)"[0-9a-f]{40}"', re.M)


@dataclass(frozen=True)
class Layout:
    root: Path

    def __getattr__(self, name: str) -> Path:
        if name in ("rust", "cargo", "source", "tools", "stage", "target", "versions", "tmp", "home", "inputs", "incoming"):
            return self.root / name
        raise AttributeError(name)

    @property
    def fresh(self) -> Path:
        return self.root / "stage.new"

    @property
    def log(self) -> Path:
        return self.root / "build.log"


def anchor(path: Path) -> Path:
    """Cargo reads .cargo/config.toml in every folder above where it starts, whatever CARGO_HOME says: start at the root."""
    return Path(path.resolve().anchor)


def sync(source: Path, target: Path) -> None:
    """Only changed files are written: Cargo goes by file times, so unchanged crates stay compiled."""
    target.mkdir(parents=True, exist_ok=True)
    wanted = set()
    for folder, dirs, files in os.walk(source):
        relative = Path(folder).relative_to(source)
        (target / relative).mkdir(parents=True, exist_ok=True)
        for name in files:
            wanted.add(relative / name)
            src, dst = Path(folder) / name, target / relative / name
            if src.is_symlink():
                continue
            if not dst.is_file() or dst.stat().st_size != src.stat().st_size or dst.read_bytes() != src.read_bytes():
                shutil.copy2(src, dst)
    for folder, dirs, files in os.walk(target, topdown=False):
        relative = Path(folder).relative_to(target)
        for name in files:
            if relative / name not in wanted:
                (Path(folder) / name).unlink(missing_ok=True)
        if relative != Path(".") and not (source / relative).is_dir():
            shutil.rmtree(folder, ignore_errors=True)


def repin(bundle: Path, commit: str) -> None:
    """A mod on the hook points was tested on another commit: horizon-mixins refuses it unless its pin names this one."""
    manifest = bundle / MIXIN
    text = manifest.read_text(encoding="utf-8")
    write_bytes(manifest, PIN_LINE.sub(rf'\g<1>"{commit}"', text).encode("utf-8"))


class Builder:
    def __init__(self, root: Path, downloader: Downloader, toolchains: ToolchainManager, *, archive_url: str = ARCHIVE):
        self.at = Layout(root)
        self.dl, self.toolchains, self.archive_url = downloader, toolchains, archive_url

    # --- environments ---
    def env(self, chain: Toolchain, *, network: bool, extra: dict | None = None) -> dict:
        for folder in (self.at.home, self.at.tmp):
            folder.mkdir(parents=True, exist_ok=True)
        return scrubbed_env(home=self.at.home, tmp=self.at.tmp, cargo_home=self.at.cargo, chain=chain, network=network, extra=extra)

    # --- sources ---
    def commit_tree(self, repo: str, commit: str, folder: Path, task: Task | SubTask) -> Path:
        """GitHub's archive of one commit, unpacked once. The archive itself must say it is that commit: its top folder and
        the id `git archive` writes in its header. Links are dropped: nothing needs them and the mixin tool refuses them."""
        done = folder / ".vortex-commit"
        if done.is_file() and done.read_text(encoding="ascii", errors="ignore").strip() == commit:
            return folder
        archive = self.at.tmp / f"{commit}.tar.gz"
        partial = folder.parent / f".{folder.name}.partial"
        shutil.rmtree(partial, ignore_errors=True)
        partial.mkdir(parents=True)
        self.dl.run([Item(self.archive_url.format(repo=repo, commit=commit), archive)], task, label=repo.split("/")[1], thorough=True)
        task.check_cancelled()
        try:
            with tarfile.open(archive) as t:
                first = t.next()
                top = first.name.split("/")[0] if first else ""
                said = t.pax_headers.get("comment", "")
        except (OSError, EOFError, tarfile.TarError) as e:
            raise VortexError(f"The source of {repo} could not be read: {e}") from e
        if said != commit or not top.endswith(f"-{commit}"):
            archive.unlink(missing_ok=True)
            raise ValidationError(f"GitHub's archive of {repo} is not commit {commit[:7]}, so it was refused.")
        safe_extract(archive, partial)
        archive.unlink(missing_ok=True)
        tree = partial / top
        for walk, dirs, files in os.walk(tree):
            for name in [*files, *dirs]:
                if os.path.islink(os.path.join(walk, name)):
                    os.unlink(os.path.join(walk, name))
        write_bytes(tree / ".vortex-commit", commit.encode("ascii"))
        write_bytes(tree / ".horizon-revision", commit.encode("ascii"))
        shutil.rmtree(folder, ignore_errors=True)
        tree.rename(folder)
        shutil.rmtree(partial, ignore_errors=True)
        return folder

    def mixin_tool(self, chain: Toolchain, revision: str, task: Task | SubTask, sink: LogSink) -> Path:
        """horizon-mixins at the commit the mods name, built once. It runs only on the mods' manifests and source, and needs the
        same compiler: it is Horizon's own tool, not mod code."""
        root = self.at.tools / revision[:12]
        binary = root / "bin" / f"horizon-mixins{EXE}"
        if binary.is_file():
            return binary
        source = self.commit_tree(MIXINS_REPO, revision, self.at.tools / f"src-{revision[:12]}", task)
        task.update(None, "Building horizon-mixins")
        env = self.env(chain, network=True, extra={"CARGO_TARGET_DIR": str(self.at.tools / "target")})
        run_tool([chain.cargo, "install", "--locked", "--path", source / "crates" / "horizon-mixins-cli", "--root", root],
                 what="Building horizon-mixins", env=env, cwd=anchor(source), task=task, sink=sink, watch=self.at.root)
        if not binary.is_file():
            raise VortexError("horizon-mixins did not build")
        return binary

    def take_mods(self, plan: Plan, mods: list[dict] | None = None) -> None:
        """Each file is copied, hashed again, and unpacked from that copy. The mod the player confirmed is what compiles,
        even if the file in the instance folder changes while this runs."""
        for folder in (self.at.incoming, self.at.inputs):
            shutil.rmtree(folder, ignore_errors=True)
            folder.mkdir(parents=True)
        for mod in plan.mods if mods is None else mods:
            copy = self.at.inputs / f"{mod['id']}.hnmod"
            shutil.copyfile(mod["path"], copy)
            if hash_file(copy, "sha256") != mod["sha256"]:
                raise ValidationError(f"{mod['id']} changed after you confirmed it. Review the mods again.")
            work = self.at.inputs / mod["id"]
            unpack_native(copy, work)
            bundle = self.at.incoming / mod["id"]
            (work / "mixins" / mod["id"]).rename(bundle)
            repin(bundle, plan.commit)

    # --- compile ---
    @staticmethod
    def has_fast(stage: Path) -> bool:
        """Does this Horizon revision define `[profile.fast]`? Without it there is only `release`."""
        try:
            data = tomllib.loads((stage / "Cargo.toml").read_text(encoding="utf-8"))
        except (OSError, ValueError):
            return False
        return isinstance(data.get("profile"), dict) and "fast" in data["profile"]

    @staticmethod
    def has_mods_feature(stage: Path) -> bool:
        try:
            data = tomllib.loads((stage / "crates" / "horizon-client" / "Cargo.toml").read_text(encoding="utf-8"))
        except (OSError, ValueError):
            return False
        return "mods" in (data.get("features") or {})

    def compile_command(self, chain: Toolchain, stage: Path, profile: str, configs: list[str] | None = None) -> list:
        command = [chain.cargo, "build", "--locked", "--offline"]
        config = stage / ".cargo" / "config.toml"
        if config.is_file():
            command += ["--config", config]
        command += [*(configs or []), "--manifest-path", stage / "Cargo.toml", "--profile", profile]
        if self.has_mods_feature(stage):
            command += ["--features", FEATURES]
        return [*command, "-p", "horizon-client", "--bin", "horizon-client"]

    def build(self, plan: Plan, base_dir: Path, base: dict, task: Task, sink: LogSink) -> Path:
        """The whole path. On any failure the partial version is gone and nothing else changed."""
        at, started = self.at, time.monotonic()
        require_room(at.root, plan.estimate.get("bytes", 0))
        task.update(0.08, "Getting Rust", "rust")
        chain = self.toolchains.install(SubTask(task, 0.08, 0.25))
        task.update(0.25, f"Getting Horizon {plan.commit[:7]}", "source")
        source = self.commit_tree(HORIZON_REPO, plan.commit, at.source / plan.commit, SubTask(task, 0.25, 0.33))
        self._check_hooks(source, plan)
        task.update(0.33, "Getting horizon-mixins", "tool")
        tool = self.mixin_tool(chain, plan.mixins or MIXINS_DEFAULT, SubTask(task, 0.33, 0.4), sink)
        task.update(0.4, "Downloading Horizon's crates", "crates")
        run_tool([chain.cargo, "fetch", "--locked", "--manifest-path", source / "Cargo.toml"], what="Downloading Horizon's crates",
                 env=self.env(chain, network=True), cwd=anchor(source), task=task, sink=sink, watch=at.root)
        mods, left = list(plan.mods), []
        foreign = {f["id"] for f in plan.foreign}
        for attempt in range(MAX_TRIES):
            try:
                folder = self._apply_and_compile(plan, source, chain, tool, mods, task, sink)
                break
            except (TaskCancelled, BuildRefused):
                raise
            except VortexError as e:
                out = culprits("\n".join([e.message, *sink.tail]), mods, foreign) if plan.isolate and attempt < MAX_TRIES - 1 else []
                if not out:
                    raise
                names = ", ".join(o["id"] for o in out)
                sink.write(f"Leaving out {names} and trying again.")
                task.update(0.48, f"Leaving out {names} and trying again", "mixins")
                left += [{**m_, "reason": o["reason"]} for o in out for m_ in mods if m_["id"] == o["id"]]
                mods = [m_ for m_ in mods if m_["id"] not in {o["id"] for o in out}]
        task.update(0.97, "Installing the modded game", "install")
        binary = at.target / folder / f"horizon-client{EXE}"
        if not binary.is_file():
            raise VortexError("The build finished without a game program")
        return self.install(plan, binary, base_dir, base, mods, left, folder, round(time.monotonic() - started))

    def _apply_and_compile(self, plan: Plan, source: Path, chain: Toolchain, tool: Path, mods: list[dict], task: Task, sink: LogSink) -> str:
        """The part that depends on which mods are in: apply them onto the source, then compile. Returns the Cargo profile folder."""
        at = self.at
        task.update(0.48, "Applying the mods", "mixins")
        self.take_mods(plan, mods)
        shutil.rmtree(at.fresh, ignore_errors=True)
        run_tool([tool, "apply", "--workspace", source, "--mods", at.incoming, "--out", at.fresh], what="Applying the mods",
                 env=self.env(chain, network=False), cwd=anchor(source), task=task, sink=sink, watch=at.root)
        sync(at.fresh, at.stage)
        shutil.rmtree(at.fresh, ignore_errors=True)
        if plan.crates:
            extra = locked_crates_only((source / "Cargo.lock").read_text(encoding="utf-8"), (at.stage / "Cargo.lock").read_text(encoding="utf-8"))
            if extra:
                raise ValidationError(f"A mod's crate needs packages Horizon does not ship: {', '.join(extra[:8])}")
        folder, configs = cargo_for(plan.profile, self.has_fast(at.stage))
        self._compile(chain, folder, configs, task, sink)
        return folder

    def _check_hooks(self, source: Path, plan: Plan) -> None:
        if not plan.hooks:
            return
        try:
            have = hooks_in((source / HOOKS_FILE).read_text(encoding="utf-8"))
        except OSError:
            have = None
        if have is not None and have < plan.hooks:
            raise VortexError(f"These mods need Horizon's hook points version {plan.hooks}; commit {plan.commit[:7]} has {have}. Update Horizon first.")

    def _compile(self, chain: Toolchain, profile: str, configs: list[str], task: Task, sink: LogSink) -> None:
        seen = {"crate": "", "done": 0, "total": 0}

        def line(text: str) -> None:
            found = parse_progress(text)
            if not found:
                return
            seen.update(found)
            fraction = 0.5 + 0.47 * seen["done"] / seen["total"] if seen["total"] else None
            counted = f" ({seen['done']} of {seen['total']})" if seen["total"] else ""
            task.update(fraction, f"Compiling {seen['crate'] or 'the game'}{counted}")

        task.update(0.5, "Compiling the game", "compile")
        env = self.env(chain, network=False, extra={"CARGO_TARGET_DIR": str(self.at.target)})
        run_tool(self.compile_command(chain, self.at.stage, profile, configs), what="Compiling the game", env=env, cwd=anchor(self.at.stage),
                 task=task, sink=sink, watch=self.at.root, on_line=line)

    # --- install ---
    def install(self, plan: Plan, binary: Path, base_dir: Path, base: dict, mods: list[dict], left: list[dict], cargo_profile: str, seconds: int) -> Path:
        """A new version beside the base: its programs copied, the built game in place of its own, the record last."""
        versions = self.at.versions
        partial, final = versions / f".{plan.version}.partial", versions / plan.version
        shutil.rmtree(partial, ignore_errors=True)
        partial.mkdir(parents=True)
        try:
            for item in base_dir.iterdir():
                if item.name in OWN_FILES:
                    continue
                if item.is_dir():
                    shutil.copytree(item, partial / item.name, symlinks=True)
                else:
                    shutil.copy2(item, partial / item.name)
            shutil.copy2(binary, partial / binary.name)
            write_json(partial / RECORD, {"base": base["id"], "base_title": base.get("title", ""), "horizon": plan.commit, "horizon_mixins": plan.mixins,
                                          "rust": VERSION, "profile": plan.profile, "cargo_profile": cargo_profile, "target": "client", "hooks": plan.hooks or None,
                                          "strategy": plan.strategy, "seconds": seconds, "first": plan.case == "first",
                                          "foreign": [f for f in plan.foreign if f["id"] in {m["id"] for m in mods}],
                                          "mods": [{k: m[k] for k in ("id", "version", "sha256")} for m in mods],
                                          "left_out": [{k: m[k] for k in ("id", "version", "sha256", "reason")} for m in left]})
            shutil.rmtree(final, ignore_errors=True)
            partial.rename(final)
            write_bytes(final / ".installed", b"")
        finally:
            shutil.rmtree(partial, ignore_errors=True)
        return final

    def prune(self, keep: set[str]) -> None:
        """Builds an instance plays stay, with the newest few, so turning a mod back on needs no compile."""
        versions = self.at.versions
        if not versions.is_dir():
            return
        spare = sorted((d for d in versions.iterdir() if d.is_dir() and d.name not in keep and not d.name.startswith(".")),
                       key=lambda d: (d / ".installed").stat().st_mtime if (d / ".installed").is_file() else 0, reverse=True)
        for old in spare[SPARE_BUILDS:]:
            shutil.rmtree(old, ignore_errors=True)
        if self.at.target.is_dir() and tree_bytes(self.at.target) > MAX_TARGET_BYTES:
            log.info("Clearing the compile cache: it is over its limit")
            shutil.rmtree(self.at.target, ignore_errors=True)
