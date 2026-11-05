"""Does an installed Horizon mod fit this game? Pure: facts in, a chip out. See docs/HORIZON_NATIVE.md (MODS)."""
from __future__ import annotations

CONTENT_APIS = ("0.2",)
CODE_FREE = {"registries"}          # what a content mod may ask for; anything else means code VortexMC will not load
CAPABILITY_TEXT = {"registries": "May add blocks, items, mob effects and entity types to your worlds."}


def capability_lines(caps: object) -> list[str]:
    """What a mod declares it may do, as written: an unknown capability is shown raw rather than hidden."""
    if not isinstance(caps, list):
        return []
    return [CAPABILITY_TEXT.get(c, str(c)[:60]) for c in caps[:16]]


def check(row: dict, game: str, base_commit: str = "", mismatch: bool = False) -> dict:
    """{state: ok|warn|bad, text}. `game` is the instance's Minecraft version, `base_commit` the Horizon it sits on (may be
    unknown), `mismatch` says this mod's pin disagrees with other mods turned on."""
    wanted = str(row.get("game") or "")
    if wanted and game and wanted != game:
        return {"state": "bad", "text": f"Made for {wanted}, this game is {game}"}
    kind = row.get("kind")
    if kind == "native":
        if mismatch:
            return {"state": "bad", "text": f"Pinned to {str(row.get('horizon'))[:7]}, other mods need a different commit"}
        if row.get("hooks"):
            return {"state": "ok", "text": f"Builds on hook points {row['hooks']} or newer"}
        commit = str(row.get("horizon") or "")
        if base_commit and commit and not commit.startswith(base_commit) and not base_commit.startswith(commit):
            return {"state": "ok", "text": f"Pinned to {commit[:7]}, built from that source"}
        return {"state": "ok", "text": f"Pinned to {commit[:7]}" if commit else "Fits this game"}
    if kind == "content":
        api = str(row.get("api") or "")
        if set(row.get("capabilities") or []) - CODE_FREE:
            return {"state": "bad", "text": "Holds code, which content mods can no longer run"}
        if api and api not in CONTENT_APIS:
            return {"state": "warn", "text": f"Written for mod API {api}, this game has {CONTENT_APIS[-1]}"}
    return {"state": "ok", "text": "Fits this game"}
