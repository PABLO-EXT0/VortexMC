"""Print the CHANGELOG.md section of the version in vortexmc/__init__.py, for the release body and update.json notes.

    python packaging/release_notes.py              notes of the current version, or exit 1 if it has no section
    python packaging/release_notes.py --version    just the version

A release needs a `## [<version>] - <date>` section with at least one line, so a version bump without notes fails in CI
before anything is built.
"""
from __future__ import annotations

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT))
from vortexmc import __version__  # noqa: E402

MAX_NOTES = 4000          # make_update.py keeps the first 4000 characters as well


def section(text: str, version: str) -> str:
    head = re.compile(rf"^## \[{re.escape(version)}\](?:\s|$)")
    lines, inside = [], False
    for line in text.splitlines():
        if head.match(line):
            inside = True
            continue
        if inside and line.startswith("## "):
            break
        if inside:
            lines.append(line)
    return "\n".join(lines).strip()


def main() -> int:
    if "--version" in sys.argv[1:]:
        print(__version__)
        return 0
    notes = section((ROOT / "CHANGELOG.md").read_text(encoding="utf-8"), __version__)
    if not notes:
        print(f"CHANGELOG.md has no '## [{__version__}] - <date>' section with notes. Add one in the same commit as the "
              f"version bump.", file=sys.stderr)
        return 1
    print(notes[:MAX_NOTES])
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
