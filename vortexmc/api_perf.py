"""Bridge methods for performance: memory recommendation, JVM presets and Fast mode. Mixed into Api."""
from __future__ import annotations

from .api_util import bridge, require_dict, require_str
from .core.errors import ValidationError
from .services.fast_mode import SLUGS, check_slugs
from .services.game import GameServices
from .services.loader_meta import check_loader
from .services.perf import PRESETS, preset_for_memory


class PerfApi:
    _ctx = None   # provided by Api
    _game: GameServices = None  # provided by Api

    def _perf_id(self, instance_id) -> str:
        instance_id = require_str(instance_id, "instance_id", max_len=64)
        self._game.instances.get(instance_id)
        return instance_id

    @bridge
    def get_performance(self, instance_id):
        """Memory now and recommended, system RAM, and the JVM preset in use (read from the arguments)."""
        return self._game.perf.view(self._perf_id(instance_id))

    @bridge
    def apply_jvm_preset(self, instance_id, preset):
        """preset: low | balanced | big | none. Keeps the player's own arguments. Returns the new performance view."""
        preset = require_str(preset, "preset", max_len=16)
        if preset != "none" and preset not in PRESETS:
            raise ValidationError("Unknown JVM preset")
        return self._game.perf.apply_preset(self._perf_id(instance_id), preset)

    @bridge
    def fast_mode_catalog(self, mc_version, instance_id=""):
        """The curated performance mods with whether each has a Fabric build for this Minecraft version."""
        mc = require_str(mc_version, "mc_version", max_len=64)
        self._game.mojang.entry(mc)
        iid = self._perf_id(instance_id) if instance_id else ""
        rows = self._game.fast.catalog(mc, iid)
        count = sum(1 for r in rows if r["available"])
        rec = self._game.perf.recommend(mc, count)
        return {"mods": rows, "memory_mb": rec, "jvm_preset": preset_for_memory(rec)}

    @bridge
    def install_fast_mods(self, instance_id, slugs=None):
        """Add the performance mods that exist for this instance (all, or the slugs given). Runs as a task."""
        instance_id = self._perf_id(instance_id)
        chosen = check_slugs(slugs)
        name = self._game.instances.get(instance_id)["name"]
        fast = self._game.fast
        return self._ctx.tasks.start(f"Adding performance mods to {name}", lambda t: fast.install(instance_id, chosen, t)).to_dict()

    @bridge
    def create_fast_instance(self, spec):
        """A new Fabric instance with the performance mods, recommended memory and a JVM preset. Returns {instance, task}."""
        spec = require_dict(spec, "spec")
        mc = require_str(spec.get("mc_version"), "mc_version", max_len=64)
        self._game.mojang.entry(mc)
        chosen = check_slugs(spec.get("mods"))
        tune = spec.get("tune", True) is True
        build = self._game.loaders.meta.resolve(check_loader("fabric"), mc, spec.get("loader_version") if isinstance(spec.get("loader_version"), str) else "")["version"]
        name = spec.get("name") if isinstance(spec.get("name"), str) and spec.get("name").strip() else f"{mc} Fast"
        inst = self._game.instances.create(name, mc, loader="fabric", loader_version=build, fast=True)
        count = len(SLUGS if chosen is None else chosen)
        if tune:
            self._game.perf.tune(inst["id"], count)
        fast = self._game.fast
        task = self._ctx.tasks.start(f"Setting up {inst['name']}", lambda t: fast.install(inst["id"], chosen, t))
        return {"instance": self._game.instances.get(inst["id"]), "task": task.to_dict()}
