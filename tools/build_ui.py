"""Bundle the UI: one stylesheet and an entry module plus lazy chunks (one per page and heavy feature) in vortexmc/ui/dist.

    python tools/build_ui.py            build (needs node; esbuild is fetched by npx at a pinned version)
    python tools/build_ui.py --stamp    print the hash of the sources the committed bundle must match

index.dev.html is the page you edit; index.html is generated from it (dev page + bundle links). dist/ is committed so the app and the tests run without node. dist/STAMP holds the sources' hash; tests/test_ui_bundle.py
fails when a source changed and the bundle was not rebuilt. The unbundled sources stay the thing you edit.
"""
from __future__ import annotations

import hashlib
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
UI = ROOT / "vortexmc" / "ui"
DIST = UI / "dist"
ESBUILD = "esbuild@0.28.2"


def sources() -> list[Path]:
    keep = [p for p in (UI / "js").rglob("*") if p.suffix in (".js", ".json") and "dist" not in p.parts]
    keep += [p for p in (UI / "css").rglob("*.css")]
    keep.append(UI / "index.dev.html")
    return sorted(keep)


def stamp() -> str:
    h = hashlib.sha256()
    for p in sources():
        h.update(p.relative_to(UI).as_posix().encode())
        h.update(p.read_bytes())
    return h.hexdigest()


def css_order() -> list[str]:
    """The stylesheets in the order the unbundled page lists them."""
    return re.findall(r'href="(css/[^"]+)"', (UI / "index.dev.html").read_text(encoding="utf-8"))


def esbuild(*args: str) -> None:
    cmd = ["npx", "--yes", ESBUILD, *args]
    res = subprocess.run(cmd, capture_output=True, text=True, cwd=ROOT)
    if res.returncode:
        sys.exit(res.stderr or res.stdout)


def build() -> None:
    shutil.rmtree(DIST, ignore_errors=True)
    with tempfile.TemporaryDirectory() as tmp:
        entry = Path(tmp) / "all.css"
        entry.write_text("".join(f'@import "{(UI / href).as_posix()}";\n' for href in css_order()), encoding="utf-8")
        # Font, grain and mask urls stay as written: dist/ and css/ are siblings, so ../assets/ still resolves.
        esbuild(str(entry), "--bundle", "--minify", f"--outfile={DIST / 'app.css'}", "--external:*.woff2", "--external:*.png", "--external:*.svg", "--external:*.webp", "--legal-comments=none")
    esbuild(str(UI / "js" / "app.js"), "--bundle", "--minify", "--splitting", "--format=esm", "--target=es2022", f"--outdir={DIST}",
            "--entry-names=app", "--chunk-names=chunks/[name]-[hash]", "--out-extension:.js=.mjs", "--external:node:*", "--legal-comments=none")
    page = (UI / "index.dev.html").read_text(encoding="utf-8")
    page = re.sub(r'  <link rel="stylesheet" href="css/[^"]+">\n', "", page)
    page = page.replace("</head>", '  <link rel="stylesheet" href="dist/app.css">\n</head>').replace('src="js/app.js"', 'src="dist/app.mjs"')
    (UI / "index.html").write_text(page, encoding="utf-8")
    (DIST / "STAMP").write_text(stamp() + "\n", encoding="utf-8")
    size = sum(p.stat().st_size for p in DIST.rglob("*") if p.is_file())
    print(f"dist: {len(list(DIST.rglob('*.mjs')))} modules, {size // 1024} KB")


if __name__ == "__main__":
    print(stamp()) if "--stamp" in sys.argv else build()
