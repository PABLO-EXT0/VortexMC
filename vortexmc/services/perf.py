"""Performance tuning: JVM argument presets and the memory recommendation.

Presets are plain G1 settings that every Java the launcher installs (8 to 25) accepts. They are rules of thumb,
not measurements, and the UI says so. A preset is never stored: whether an instance "has" one is read from its
JVM arguments, so editing the field by hand can never leave a stale label behind.
"""
from __future__ import annotations

from pathlib import Path
from typing import Any

from ..core.errors import ValidationError
from ..core.osutil import total_memory_mb
from .health_rules.ram import STEP, recommend_memory
from .instances import MEMORY_RANGE, Instances, split_args

MIN_MB = 1024
SAFE_SHARE = 0.75   # never recommend more than this share of the computer's RAM

_G1 = ["-XX:+UseG1GC", "-XX:+ParallelRefProcEnabled"]
_EXP = ["-XX:+UnlockExperimentalVMOptions"]   # must come before the experimental G1 sizing options
PRESETS: dict[str, dict[str, Any]] = {
    "low": {"label": "Low memory", "hint": "For 3 GB or less: shorter pauses, small regions.",
            "args": [*_G1, "-XX:MaxGCPauseMillis=150", "-XX:G1HeapRegionSize=4M"]},
    "balanced": {"label": "Balanced", "hint": "A good default for 3 to 8 GB and most mod lists.",
                 "args": [*_EXP, *_G1, "-XX:MaxGCPauseMillis=100", "-XX:G1NewSizePercent=30", "-XX:G1MaxNewSizePercent=40",
                          "-XX:G1HeapRegionSize=8M", "-XX:G1ReservePercent=20"]},
    "big": {"label": "Big heap", "hint": "For 8 GB or more: larger regions and a larger young generation.",
            "args": [*_EXP, *_G1, "-XX:MaxGCPauseMillis=100", "-XX:G1NewSizePercent=40", "-XX:G1MaxNewSizePercent=50",
                     "-XX:G1HeapRegionSize=16M", "-XX:G1ReservePercent=20"]},
}
_KNOWN = {a for p in PRESETS.values() for a in p["args"]}
_UNQUOTED = set(" \t\r\n\"'\\")


def preset_for_memory(mb: int) -> str:
    return "low" if mb <= 3072 else "balanced" if mb <= 8192 else "big"


def detect(jvm_args: str) -> dict:
    """{preset: "none" | a preset id | "custom", extra: [arguments that are not part of the preset]}."""
    try:
        tokens = split_args(jvm_args or "")
    except ValidationError:
        return {"preset": "custom", "extra": []}
    if not tokens:
        return {"preset": "none", "extra": []}
    have = set(tokens)
    for pid, p in PRESETS.items():
        if set(p["args"]) <= have:
            return {"preset": pid, "extra": [t for t in tokens if t not in p["args"]]}
    return {"preset": "custom", "extra": [t for t in tokens if t not in _KNOWN]}


def mix(jvm_args: str, preset: str) -> str:
    """The arguments with the old preset replaced by `preset` ("none" removes it). The player's own options stay."""
    if preset != "none" and preset not in PRESETS:
        raise ValidationError("Unknown JVM preset")
    keep = [t for t in split_args(jvm_args or "") if t not in _KNOWN]
    if any(set(t) & _UNQUOTED for t in keep):
        raise ValidationError("Your own JVM arguments contain quotes or spaces, so they cannot be mixed with a preset. "
                              "Clear the JVM arguments field first, then pick a preset.")
    return " ".join([*(PRESETS[preset]["args"] if preset != "none" else []), *keep])


def pack_count(game_dir: Path) -> int:
    """Turned-on mod files, a cheap stand-in for how big the pack is."""
    mods = game_dir / "mods"
    try:
        return sum(1 for f in mods.iterdir() if f.suffix == ".jar" and f.is_file())
    except OSError:
        return 0


class Perf:
    def __init__(self, instances: Instances, is_active):
        self.instances, self.is_active = instances, is_active

    def recommend(self, mc: str, mods: int, system_mb: int | None = None) -> int:
        system = system_mb if system_mb is not None else total_memory_mb()
        return min(max(recommend_memory(mc, mods, system), MIN_MB), MEMORY_RANGE[1])

    def view(self, instance_id: str) -> dict:
        inst = self.instances.get(instance_id)
        if inst.get("type") == "horizon":
            raise ValidationError("Horizon is a native game: it has no Java heap or JVM arguments to tune.")
        system = total_memory_mb()
        mods = pack_count(self.instances.game_dir(instance_id))
        rec = self.recommend(inst["mc_version"], mods, system)
        now = detect(inst.get("jvm_args", ""))
        cap = max(MIN_MB, int((system or 16384) * SAFE_SHARE) // STEP * STEP)
        return {"memory_mb": inst.get("memory_mb", 4096), "recommended_mb": rec, "system_mb": system, "max_mb": min(cap, MEMORY_RANGE[1]),
                "mod_count": mods, "preset": now["preset"], "extra_args": now["extra"], "recommended_preset": preset_for_memory(rec),
                "presets": [{"id": k, "label": v["label"], "hint": v["hint"], "args": v["args"]} for k, v in PRESETS.items()]}

    def apply_preset(self, instance_id: str, preset: str) -> dict:
        inst = self.instances.get(instance_id)
        if inst.get("type") == "horizon":
            raise ValidationError("Horizon has no JVM arguments")
        if self.is_active(instance_id):
            raise ValidationError("Stop the game first")
        self.instances.update(instance_id, {"jvm_args": mix(inst.get("jvm_args", ""), preset)})
        return self.view(instance_id)

    def tune(self, instance_id: str, mods: int) -> dict:
        """The one-click setup used for new Fast instances: recommended memory and the preset that fits it."""
        inst = self.instances.get(instance_id)
        rec = self.recommend(inst["mc_version"], mods)
        self.instances.update(instance_id, {"memory_mb": rec, "jvm_args": mix(inst.get("jvm_args", ""), preset_for_memory(rec))})
        return self.view(instance_id)
