"""Build channels: every Horizon instance is Nightly or Native, for life.

Nightly plays official builds, updates in place and takes no mods. Native plays a build compiled from its own mods, is
pinned, and never moves unless the player asks. The channel is set at creation and is not an editable setting; the only
way across is `convert`, which makes a new instance and leaves the old one alone. Everything here is enforced in the
backend: the UI only explains it.
"""
from __future__ import annotations

import logging
import re
import shutil
import time
from pathlib import Path
from typing import Callable

from ..core.audit import AuditLog
from ..core.errors import ValidationError, VortexError
from ..core.tasks import Task
from .horizon import Horizon
from .horizon_build import VERSION
from .horizon_native import ChannelMismatch as ChannelError, HorizonNative
from .instances import Instances, horizon_has_mods

log = logging.getLogger(__name__)

LATEST_TTL = 900.0
CHECK_FAILED = "Could not check for a new build. You can try again later."
NOT_COPIED = {"horizon-native-mods", "horizon-mods", "horizon-mods.txt", "horizon-packs", ".vortex", "mod-browser.json", "logs", "crash-reports"}
NIGHTLY_DATE = re.compile(r"^nightly-(\d{4}-\d{2}-\d{2})-")
TITLE_COMMIT = re.compile(r"·\s*([0-9a-f]{7,40})\s*$")


def commit_of(build: dict) -> str:
    found = TITLE_COMMIT.search(str(build.get("title") or ""))
    return found[1][:7] if found else ""


def newer(latest_id: str, current_id: str) -> bool:
    """Nightly ids start with their date. A build older than the installed one is never an update."""
    if latest_id == current_id:
        return False
    a, b = NIGHTLY_DATE.match(latest_id), NIGHTLY_DATE.match(current_id)
    return not (a and b) or a[1] >= b[1]


class HorizonChannels:
    def __init__(self, horizon: Horizon, native: HorizonNative, instances: Instances, audit: AuditLog, is_active: Callable[[str], bool]):
        self.horizon, self.native, self.instances, self.audit, self.is_active = horizon, native, instances, audit, is_active
        self._latest: tuple[float, object] | None = None

    # --- rules ---
    def check(self, instance: dict) -> None:
        """Refuses a launch whose channel disagrees with its build or its mods."""
        channel, chosen = instance.get("horizon_channel"), str(instance.get("horizon_build") or "")
        has_mods = horizon_has_mods_only(self.instances.game_dir(instance["id"]))
        if channel == "nightly":
            if VERSION.match(chosen):
                raise ChannelError("This is a Nightly instance, but it is set to a Native build. Pick a Nightly build in its settings.")
            if has_mods:
                raise ChannelError("This Nightly instance has Horizon mods in it, and Nightly plays unmodified. "
                                   "Remove them, or use Convert to Native.")
        elif channel == "native":
            if chosen and not VERSION.match(chosen):
                raise ChannelError("This is a Native instance, but it is set to a Nightly build. Pick its own build in its settings.")
            if not has_mods:
                raise ChannelError("This Native instance has no mods. Add a mod on its Mods tab, or use Convert to Nightly to play unmodified.")
        else:
            raise ChannelError("This instance has no build channel. Restart VortexMC.")

    def check_build(self, instance_id: str, value: object) -> None:
        """What the build picker may store."""
        instance = self.instances.get(instance_id)
        if instance.get("type") != "horizon":
            raise ValidationError("Only Horizon instances have a build")
        if value == "":
            return
        if value not in {o["value"] for o in self.builds(instance_id)["options"]}:
            raise ChannelError(f"That build is not valid for this {instance['horizon_channel'].title()} instance.")

    # --- what the UI shows ---
    def builds(self, instance_id: str) -> dict:
        """Only this instance's channel. "" is the newest build within it."""
        instance = self.instances.get(instance_id)
        channel = instance["horizon_channel"]
        if channel == "nightly":
            found = self.horizon.builds()
            options = [{"value": b["id"], "label": b.get("title") or b["id"], "version": b.get("horizon") or "", "commit": commit_of(b), "prepared": bool(b.get("prepared"))}
                       for b in found]
            newest = options[0]["label"] if options else ""
        else:
            options = self.native.versions_for(instance_id)
            newest = options[0]["label"] if options else ""
        return {"channel": channel, "value": str(instance.get("horizon_build") or ""), "newest": newest, "options": options}

    def subtitle(self, instance: dict) -> str:
        """Which build this instance plays, in a few words, so two instances of one name can be told apart."""
        try:
            view = self.builds(instance["id"])
        except VortexError:
            return ""
        chosen = next((o["label"] for o in view["options"] if o["value"] == view["value"]), view["newest"])
        return chosen or ""

    def _latest_release(self, force: bool):
        now = time.monotonic()
        if force or self._latest is None or now - self._latest[0] > LATEST_TTL:
            self._latest = (now, self.horizon.latest())
        return self._latest[1]

    def status(self, instance_id: str, force: bool = False) -> dict:
        """Nightly: is a newer build out. A failed check is a line of text, never a failed page."""
        instance = self.instances.get(instance_id)
        out = {"channel": instance["horizon_channel"], "auto_update": bool(instance.get("horizon_auto_update")), "update_available": False,
               "latest": None, "current": None, "error": ""}
        if out["channel"] != "nightly":
            return out
        builds = self.horizon.builds()
        chosen = str(instance.get("horizon_build") or "")
        current = next((b for b in builds if b["id"] == chosen), builds[0] if builds else None)
        out["current"] = current and {"id": current["id"], "title": current.get("title")}
        try:
            release = self._latest_release(force)
        except VortexError as e:
            log.info("No update check: %s", e)
            return {**out, "error": CHECK_FAILED}
        out["latest"] = {"id": release.id, "title": release.title}
        out["update_available"] = current is not None and newer(release.id, current["id"])
        return out

    # --- nightly updates ---
    def update(self, instance_id: str, task: Task) -> dict:
        """Installs the newest Nightly. Worlds and settings live in the instance folder and are not touched."""
        instance = self.instances.get(instance_id)
        if instance.get("horizon_channel") != "nightly":
            raise ChannelError("Native instances are pinned. Use Check for new base version on the Mods tab.")
        build = self.horizon.setup(task)
        self.instances.update(instance_id, {"horizon_build": ""})
        self._latest = None
        self.audit.record("horizon_update", instance=instance_id, build=build["id"])
        return {"id": build["id"], "title": build.get("title")}

    def before_launch(self, instance: dict, task, note: Callable[[str], None]) -> None:
        """Auto-update on launch. Being offline or a failed update never stops the game."""
        if instance.get("horizon_channel") != "nightly" or not instance.get("horizon_auto_update"):
            return
        try:
            status = self.status(instance["id"], force=True)
            if status["update_available"]:
                note(f"Updating to {status['latest']['title']}")
                self.update(instance["id"], task)
        except VortexError as e:
            note(f"Could not update, playing the installed build: {e.message}")

    # --- native base ---
    def base_status(self, instance_id: str) -> dict:
        """User-initiated only: a Native instance never looks for updates by itself."""
        base = self.native.base_of(instance_id)
        release = self._latest_release(True)
        return {"base": {"id": base["id"], "title": base.get("title")}, "latest": {"id": release.id, "title": release.title},
                "newer": newer(release.id, base["id"])}

    def move_base(self, instance_id: str, task: Task) -> dict:
        build = self.horizon.setup(task)
        self.native.set_base(instance_id, build["id"])
        self._latest = None
        self.audit.record("horizon_native_base", instance=instance_id, build=build["id"])
        return {"id": build["id"], "title": build.get("title")}

    # --- converting ---
    def convert(self, instance_id: str, task: Task) -> dict:
        """A new instance on the other channel with the worlds and settings. The source is only read. Mods stay behind:
        a Nightly can have none, and a Native one chooses its own."""
        source = self.instances.get(instance_id)
        if source.get("type") != "horizon":
            raise ValidationError("Only Horizon instances have a channel")
        if self.is_active(instance_id):
            raise ValidationError("Stop the game first")
        channel = "native" if source["horizon_channel"] == "nightly" else "nightly"
        fresh = self.instances.create(f"{source['name'][:50]} ({channel.title()})", source["mc_version"], kind="horizon", channel=channel)
        try:
            self.instances.update(fresh["id"], {"width": source.get("width") or 0, "height": source.get("height") or 0})
            self._copy(self.instances.game_dir(instance_id), self.instances.game_dir(fresh["id"]), task)
        except BaseException:
            self.instances.delete(fresh["id"])
            raise
        self.audit.record("horizon_convert", source=instance_id, instance=fresh["id"], channel=channel)
        return self.instances.get(fresh["id"])

    @staticmethod
    def _copy(source: Path, target: Path, task: Task) -> None:
        items = [p for p in source.iterdir() if p.name not in NOT_COPIED and not p.is_symlink()]
        for n, item in enumerate(items):
            task.check_cancelled()
            task.update(n / max(1, len(items)), f"Copying {item.name}")
            try:
                if item.is_dir():
                    shutil.copytree(item, target / item.name, ignore=_no_links)
                else:
                    shutil.copy2(item, target / item.name)
            except OSError as e:
                raise VortexError(f"Could not copy {item.name}: {e}") from e


def _no_links(folder: str, names: list[str]) -> list[str]:
    return [n for n in names if (Path(folder) / n).is_symlink()]


def horizon_has_mods_only(game_dir: Path) -> bool:
    """Mod files themselves: a leftover build record is not a mod."""
    state = game_dir / ".vortex" / "horizon-native.json"
    if not state.is_file():
        return horizon_has_mods(game_dir)
    for folder, suffix in (("horizon-native-mods", ".hnmod"), ("horizon-mods", ".hmod")):
        path = game_dir / folder
        if path.is_dir() and any(p.suffix == suffix or (p / "horizon-mod.toml").is_file() for p in path.iterdir()):
            return True
    return False
