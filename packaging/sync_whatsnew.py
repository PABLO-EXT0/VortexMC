"""Write vortexmc/ui/js/changelog_data.js (the Home card's bundled notes) from CHANGELOG.md, so a release is written once.

    python packaging/sync_whatsnew.py

CI runs this before building; run it locally to see the card with the newest notes. Versions up to LEGACY_LAST keep their
hand-written entries in ui/js/whatsnew.js.
"""
from __future__ import annotations

import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT))
from vortexmc.services.update_manifest import parse_version  # noqa: E402

OUT = ROOT / "vortexmc" / "ui" / "js" / "changelog_data.js"
LEGACY_LAST = "1.0.7"
MAX_ITEMS, MAX_CHARS = 4, 220


def entries(text: str) -> list[dict]:
    out, cur = [], None
    for line in text.splitlines():
        m = re.match(r"^## \[([^\]]+)\](?:\s*-\s*(\S+))?", line)
        if m:
            v, d = m.group(1), m.group(2) or ""
            cur = {"version": v, "date": d if re.fullmatch(r"\d{4}-\d{2}-\d{2}", d) else "", "items": []} \
                if parse_version(v) and parse_version(v) > parse_version(LEGACY_LAST) else None
            if cur:
                out.append(cur)
        elif cur is not None and line.startswith("- ") and len(cur["items"]) < MAX_ITEMS:
            s = re.sub(r"[`*]", "", line[2:]).strip()
            cur["items"].append(s if len(s) <= MAX_CHARS else s[: MAX_CHARS - 1].rstrip() + "…")
    return [e for e in out if e["items"]]


def render(text: str) -> str:
    return ("// Generated from CHANGELOG.md by packaging/sync_whatsnew.py. Do not edit.\n"
            f"export const GENERATED = {json.dumps(entries(text), indent=2, ensure_ascii=False)};\n")


def main_write() -> None:
    OUT.write_text(render((ROOT / "CHANGELOG.md").read_text(encoding="utf-8")), encoding="utf-8")


if __name__ == "__main__":
    main_write()
