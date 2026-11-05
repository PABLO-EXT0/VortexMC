"""Static checks on the UI: JS parses, backend<->UI wiring matches, assets resolve, file sizes."""
import re
import shutil
import subprocess
import urllib.error
import urllib.request
from pathlib import Path

import pytest

from vortexmc.api import Api
from vortexmc.core.paths import ui_dir
from vortexmc.core.uiserver import UIServer
from vortexmc.main import boot_query

UI = ui_dir()
PKG = UI.parent
JS_FILES = sorted(f for f in UI.rglob("*.js") if "vendor" not in f.relative_to(UI).parts)  # vendored libraries are not our code
HAS_NODE = shutil.which("node") is not None
API_CALL = re.compile(r"\bapi\.([a-z_][a-z0-9_]*)\(")


def api_methods(ctx):
    return {n for n in dir(Api(ctx)) if not n.startswith("_")}


def ui_calls():
    used = set()
    for f in JS_FILES:
        if f.name != "mock.js":
            used |= set(API_CALL.findall(f.read_text(encoding="utf-8")))
    return used


def test_every_backend_method_is_used_by_ui_and_vice_versa(ctx):
    methods, used = api_methods(ctx), ui_calls()
    assert used - methods == set(), f"UI calls missing backend methods: {used - methods}"
    assert methods - used == set(), f"Backend methods never used by UI: {methods - used}"


def test_mock_implements_every_method(ctx):
    mock = "".join(f.read_text(encoding="utf-8") for f in (UI / "js").glob("mock*.js"))   # a feature's methods may live in its own mock file
    for name in api_methods(ctx):
        assert re.search(rf"^\s+{name}:", mock, re.M), f"mock.js lacks {name}"


@pytest.mark.skipif(not HAS_NODE, reason="node not installed")
@pytest.mark.parametrize("path", JS_FILES, ids=lambda p: str(p.relative_to(UI)))
def test_js_parses(path, tmp_path):
    suffix = ".js" if path.name == "preboot.js" else ".mjs"  # preboot is a classic script
    copy = tmp_path / f"x{suffix}"
    copy.write_text(path.read_text(encoding="utf-8"), encoding="utf-8")
    res = subprocess.run(["node", "--check", str(copy)], capture_output=True, text=True)
    assert res.returncode == 0, res.stderr


def test_html_and_route_references_exist():
    html = (UI / "index.html").read_text(encoding="utf-8")
    for ref in re.findall(r'(?:src|href)="([^#"][^"]*)"', html):
        assert (UI / ref).is_file(), f"index.html references missing {ref}"
    routes = (UI / "js" / "routes.js").read_text(encoding="utf-8")
    for ref in re.findall(r"import\('(\./[^']+)'\)", routes):
        assert (UI / "js" / ref).is_file(), f"routes.js imports missing {ref}"
    for f in JS_FILES:
        for ref in re.findall(r"from '(\.[^']+)'", f.read_text(encoding="utf-8")):
            assert (f.parent / ref).resolve().is_file(), f"{f.name} imports missing {ref}"


def test_replace_children_never_gets_a_bare_null():
    # replaceChildren(null) renders the text "null", unlike h() which skips it.
    for f in JS_FILES:
        text = f.read_text(encoding="utf-8")
        for m in re.finditer(r"replaceChildren\((?:.(?!\n\S))*?\);", text, re.S):
            assert ": null" not in m.group(0) or ".filter(Boolean)" in m.group(0), f"{f.name}: {m.group(0)[:80]}"


def test_files_stay_under_400_lines():
    root = PKG.parent
    for pattern in ("vortexmc/**/*.py", "vortexmc/ui/**/*.js", "vortexmc/ui/**/*.css", "tests/*.py"):
        for f in root.glob(pattern):
            if "vendor" in f.parts:
                continue
            assert len(f.read_text(encoding="utf-8").splitlines()) <= 400, f


def test_boot_query_shape():
    q = boot_query({"theme": "dark", "accent": "#7c8cff", "nav": "sidebar", "density": "compact", "reduced_motion": True})
    assert "accent=%237c8cff" in q and "motion=reduced" in q


def fetch(url):
    try:
        with urllib.request.urlopen(url, timeout=3) as r:
            return r.status, r.headers.get("Content-Type", "")
    except urllib.error.HTTPError as e:
        return e.code, ""


def test_ui_server_serves_modules_and_blocks_traversal():
    server = UIServer(UI)
    base = server.start()
    try:
        assert fetch(f"{base}/index.html")[0] == 200
        status, ctype = fetch(f"{base}/js/app.js")
        assert status == 200 and ctype.startswith("text/javascript")
        assert fetch(f"{base}/css/base.css")[1].startswith("text/css")
        assert fetch(f"{base}/js/")[0] == 404  # no directory listing
        assert fetch(f"{base}/..%2f..%2fapi.py")[0] in (400, 403, 404)
        assert fetch(f"{base}/%2e%2e/api.py")[0] in (400, 403, 404)
    finally:
        server.stop()
