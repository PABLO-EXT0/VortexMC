"""The compatibility shim is gone (P9). The old token names stay gone, in the UI and in anything it stores on disk."""
import re

from vortexmc.core.paths import ui_dir

UI = ui_dir()
CSS = UI / "css"
RETIRED = ("surface", "surface-hover", "text", "text-dim", "focus-ring", "accent-contrast", "danger", "danger-soft",
           "success", "success-soft", "warning", "warning-soft", "info", "info-soft", "glass-fill", "glass-edge", "glass-hi")
NAME = re.compile(r"(?<![\w-])--(" + "|".join(sorted(map(re.escape, RETIRED), key=len, reverse=True)) + r")(?![\w-])")


def sources():
    return [*CSS.rglob("*.css"), *(UI / "js").rglob("*.js"), UI / "index.html"]


def test_no_css_or_js_names_a_retired_token():
    found = [f"{f.name}: --{m[1]}" for f in sources() for m in NAME.finditer(f.read_text(encoding="utf-8"))]
    assert not found, found


def test_the_shim_is_not_loaded():
    assert not (CSS / "compat.css").exists()
    assert "compat.css" not in (UI / "index.html").read_text(encoding="utf-8")


def test_every_css_var_used_is_declared_somewhere():
    """A token that lost its owner would fall back silently to nothing; a dropped alias is how that happens."""
    text = "\n".join(f.read_text(encoding="utf-8") for f in sources())
    declared = set(re.findall(r"(--[\w-]+)\s*:", text)) | set(re.findall(r"""['"`](--[\w-]+)['"`]\s*[,\]:]""", text))
    declared |= {"--" + k for k in re.findall(r"""['"]?([\w-]+)['"]?\s*:\s*'#""", (UI / "js/color_core.js").read_text(encoding="utf-8"))}
    used = set()
    for f in sources():
        for inner in re.findall(r"var\((--[\w-]+)(?![\w$-])\s*(,?)", f.read_text(encoding="utf-8")):
            if not inner[1]:  # a fallback means undeclared is allowed
                used.add(inner[0])
    assert not sorted(used - declared)
