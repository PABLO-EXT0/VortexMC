"""The instance's own crash history (services/crash.py records it): the same crash again and again is worth a warning."""
from __future__ import annotations

from .base import Ctx, Mod, disable, finding


def _streak(history: list[dict]) -> list[dict]:
    """Crashes since the last good run, newest last."""
    out: list[dict] = []
    for e in history:
        out = [] if e.get("ok") else [*out, e]
    return out


def run(ctx: Ctx) -> list[dict]:
    crashes = _streak(ctx.crashes)
    if not crashes:
        return []
    last = crashes[-1]
    same = [c for c in crashes if c.get("signature") == last.get("signature")]
    byid: dict[str, Mod] = {}
    for m in ctx.enabled:
        meta = m.meta(ctx.accepted)
        for mid in (meta["ids"] if meta else []):
            byid.setdefault(mid, m)
    culprits = [byid[c] for c in last.get("culprits", []) if c in byid][:4]
    fixes = [disable(*culprits)] if culprits else [{"type": "repair", "label": "Check the game files"}]
    summary = last.get("summary") or "the game stopped with an error"
    if len(same) >= 2 or len(crashes) >= 3:
        title = f"The game crashed {len(same) if len(same) >= 2 else len(crashes)} times in a row" + (" the same way" if len(same) >= 2 else "")
        return [finding("repeat_crash", "amber", title, f"Latest: {summary}.", mods=culprits, evidence="heuristic", key=last.get("signature", ""), fixes=fixes)]
    return [finding("last_crash", "blue", "The last launch crashed", f"{summary[:200]}.", mods=culprits, evidence="heuristic",
                    key=last.get("signature", ""), fixes=fixes)]
