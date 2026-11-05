"""Localization: every user-facing string is in i18n/en.json, every key used exists, no sentence is glued together."""
import json
import re
import shutil
import subprocess

import pytest

from vortexmc.core.paths import ui_dir

UI = ui_dir()
JS = UI / "js"
EN = json.loads((JS / "i18n" / "en.json").read_text(encoding="utf-8"))
SKIP = {"preboot.js", "i18n.js"}
HAS_NODE = shutil.which("node") is not None
TOOL = UI.parent.parent / "tools" / "check_strings.mjs"


def sources():
    for f in sorted(JS.rglob("*.js")):
        if f.name.startswith("mock") or f.name in SKIP:
            continue
        yield f, f.read_text(encoding="utf-8")


def used_keys():
    found = {}
    for f, text in sources():
        for key in re.findall(r"\b(?:t|tr)\('([a-z0-9_]+\.[a-zA-Z0-9_.]+)'", text):
            found.setdefault(key, f.name)
    return found


def has(key):
    return key in EN or any(k.startswith(key + ".") for k in EN)


def test_every_key_used_exists():
    missing = {k: f for k, f in used_keys().items() if not has(k)}
    assert not missing


def test_every_key_in_the_file_is_used():
    used = set(used_keys())
    text = "\n".join(t for _, t in sources()) + (UI / "index.html").read_text(encoding="utf-8")
    dynamic = ("format.", "performance.suits", "issues.")
    plural = re.compile(r"\.(zero|one|two|few|many|other)$")
    dead = [k for k in EN if plural.sub("", k) not in used and k not in used and not k.startswith(dynamic) and f"'{k}'" not in text and f'"{k}"' not in text]
    assert not dead


def test_placeholders_are_passed():
    for f, text in sources():
        for key, args in re.findall(r"\b(?:t|tr)\('([a-z0-9_.]+)', \{(.*)", text):
            wanted = set()
            for k in (key, f"{key}.other"):
                wanted |= set(re.findall(r"\{(\w+)\}", EN.get(k, "")))
            for name in wanted:
                assert re.search(rf"\b{name}\b", args), (f.name, key, name)


def test_plural_forms_are_complete():
    for key in EN:
        if key.endswith(".one"):
            assert key[:-3] + "other" in EN


def test_index_html_strings_come_from_the_dictionary():
    html = (UI / "index.html").read_text(encoding="utf-8")
    for key in re.findall(r'data-i18n(?:-label)?="([^"]+)"', html):
        assert key in EN


@pytest.mark.skipif(not HAS_NODE, reason="node not installed")
def test_no_hardcoded_strings_left():
    res = subprocess.run(["node", str(TOOL), str(JS)], capture_output=True, text=True, timeout=60)
    assert res.returncode == 0, res.stdout[-3000:] + res.stderr[-2000:]


@pytest.mark.skipif(not HAS_NODE, reason="node not installed")
def test_t_and_intl_helpers_in_node():
    code = """
const { t } = await import(%r);
const f = await import(%r);
const out = { one: t('common.files', { count: 1 }), many: t('common.files', { count: 1240 }), missing: t('no.such.key'),
  fill: t('modpacks_flow.name_is_ready', { name: 'Pack' }), bytes: f.formatBytes(1536), mem: f.formatMemory(2560), small: f.formatMemory(512),
  compact: f.formatCompact(12300), never: f.formatWhen(0), ago: f.timeAgo(1000, 1030) };
console.log(JSON.stringify(out));
""" % ((JS / "i18n.js").as_uri(), (JS / "components" / "format.js").as_uri())
    res = subprocess.run(["node", "--input-type=module", "-e", code], capture_output=True, text=True, timeout=30)
    assert res.returncode == 0, res.stderr
    out = json.loads(res.stdout)
    assert out["one"] == "1 file" and out["many"].replace(",", "").replace(" ", "") == "1240 files"
    assert out["missing"] == "no.such.key" and out["fill"] == "Pack is ready"
    assert out["bytes"] == "1.5 kB" and out["mem"] == "2.5 GB" and out["small"] == "512 MB"
    assert out["compact"] in ("12.3K", "12,3K") and out["never"] == "Never" and out["ago"] == "just now"
