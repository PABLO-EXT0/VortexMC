"""The Home 'Latest changelog' card lists whatsnew.js: its newest entry must be the running version, and every entry a real release."""
import json
import re
import sys
import shutil
import subprocess

import pytest

from vortexmc import __version__
from vortexmc.core.paths import ui_dir

JS = ui_dir() / "js"
ROOT = ui_dir().parent.parent


def entries():
    sys.path.insert(0, str(ROOT / "packaging"))
    import sync_whatsnew   # the entries after 1.0.7 are generated from CHANGELOG.md
    legacy = re.findall(r"\{ version: '([^']+)'", (JS / "whatsnew.js").read_text(encoding="utf-8"))
    return [e["version"] for e in sync_whatsnew.entries((ROOT / "CHANGELOG.md").read_text(encoding="utf-8"))] + legacy


def test_newest_entry_is_the_running_version():
    assert entries()[0] == __version__, "add this release's section to CHANGELOG.md"


def test_every_entry_is_a_release_in_changelog_md():
    log = (ROOT / "CHANGELOG.md").read_text(encoding="utf-8")
    for v in entries():
        if v != "0.1.0":
            assert f"## [{v}]" in log, v


@pytest.mark.skipif(not shutil.which("node"), reason="node not installed")
def test_changelog_for_matches_exactly():
    code = f"""
const {{ changelogFor }} = await import({(JS / 'whatsnew.js').as_uri()!r});
console.log(JSON.stringify(['1.0.7', '1.0.1', '1.0.10', '1.0.99', '0.1.0-mock', '1.0.7-dev'].map((v) => changelogFor(v).version)));
"""
    res = subprocess.run(["node", "--input-type=module", "-e", code], capture_output=True, text=True, timeout=30)
    assert res.returncode == 0, res.stderr
    # 1.0.10 and 1.0.99 have no entry: they get the newest one that is not newer, never the 1.0.1 prefix match
    assert json.loads(res.stdout.strip().splitlines()[-1]) == ["1.0.7", "1.0.1", "1.0.7", "1.0.7", "0.1.0", "1.0.7"]
