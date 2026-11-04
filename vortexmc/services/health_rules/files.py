"""Game files that are missing or the wrong size, from what is on disk and Mojang's own manifest (no network, no hashing).
A full content check is the Repair action."""
from __future__ import annotations

from .base import Ctx, finding

KIND = {"client": "the game", "library": "libraries", "asset": "sounds and textures", "natives": "native libraries", "loader": "loader files"}


def run(ctx: Ctx) -> list[dict]:
    state = ctx.files
    if not state or not state.get("installed") or not state.get("problems"):
        return []
    problems = state["problems"]
    loader = [p for p in problems if p["kind"] == "loader"]
    other = [p for p in problems if p["kind"] != "loader"]
    out = []
    repair = {"type": "repair", "label": "Repair game files"}
    if loader:
        out.append(finding("files_loader", "red", "Loader files are missing",
                           f"{loader[0]['name']} and {len(loader) - 1} more were made when the loader was installed and are gone. The game cannot start without them.",
                           fixes=[{"type": "reinstall_loader", "label": "Reinstall the loader"}]))
    if other:
        kinds = ", ".join(sorted({KIND[p["kind"]] for p in other}))
        n = state.get("counts", {}).get("problems", len(other))
        out.append(finding("files_damaged", "amber", f"{n} game file{'s' if n != 1 else ''} missing or damaged",
                           f"Affected: {kinds}. Launching downloads missing ones again (needs internet); Repair also checks every file's contents.",
                           fixes=[repair]))
    return out
