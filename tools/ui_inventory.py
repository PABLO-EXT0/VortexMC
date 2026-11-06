"""Writes docs/UI_INVENTORY_DATA.md: the mechanical half of the UI inventory, read from the tree.

Nothing here is typed by hand, so the file can be regenerated after every phase and the last phase
can prove an alias has zero uses. The written half (screens, findings, phase owners) is
docs/UI_INVENTORY.md. Standard library only. Usage: python tools/ui_inventory.py [--stdout]
"""
import json
import re
import sys
from collections import Counter, defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
UI = ROOT / "vortexmc" / "ui"
CSS = UI / "css"
JS = UI / "js"
OUT = ROOT / "docs" / "UI_INVENTORY_DATA.md"

# Phase in UI_BRIEF.md section 10 that rebuilds each stylesheet.
CSS_PHASE = {
    "fonts": "P1", "tokens": "P1", "glass": "P1", "buttons": "P2", "forms": "P2", "surfaces": "P2",
    "feedback": "P2", "data": "P2", "design": "P2", "motion": "P3", "base": "P4", "palette": "P4", "notify": "P5",
    "home": "P5", "hero": "P5", "hero_launch": "P5", "home_servers": "P5", "splash": "P5", "wizard": "P5", "game": "P6",
    "mods": "P6", "perf": "P6", "media": "P6", "channels": "P6", "horizon_native": "P6", "discover": "P7",
    "packs": "P7", "modpacks": "P7", "feel": "P7", "settings": "P8", "accounts": "P8", "security": "P8", "import": "P8",
}


def read(path):
    return path.read_text(encoding="utf-8")


def strip_css_comments(text):
    return re.sub(r"/\*.*?\*/", "", text, flags=re.DOTALL)


def strip_js_comments(text):
    text = re.sub(r"/\*.*?\*/", "", text, flags=re.DOTALL)
    return re.sub(r"(?m)(?<![:'\"`])//.*$", "", text)


def css_files():
    return sorted(CSS.rglob("*.css"))


def js_files(mock=True):
    out = []
    for f in sorted(JS.rglob("*.js")):
        if not mock and f.name.startswith("mock"):
            continue
        out.append(f)
    return out


def rel(f):
    return f.relative_to(UI).as_posix()


def css_blocks(text):
    """(selector, body) for every plain rule, at-rule wrappers flattened."""
    text = strip_css_comments(text)
    for m in re.finditer(r"([^{}]+)\{([^{}]*)\}", text):
        selector = " ".join(m.group(1).split())
        yield selector, m.group(2)


def tokens():
    defined, overrides = defaultdict(list), defaultdict(set)
    for f in css_files():
        for selector, body in css_blocks(read(f)):
            for name in re.findall(r"(--[\w-]+)\s*:", body):
                defined[name].append(rel(f))
                if selector != ":root" and not re.fullmatch(r'html(\[data-[\w-]+="?[\w-]*"?\])*(:not\(.*\))?', selector):
                    overrides[selector].add(name)
    css_uses, js_uses = Counter(), Counter()
    for f in css_files():
        css_uses.update(re.findall(r"var\((--[\w-]+)", strip_css_comments(read(f))))
    for f in js_files(mock=False):
        js_uses.update(re.findall(r"['\"`(](--[a-z][\w-]+)", read(f)))
    return defined, overrides, css_uses, js_uses


def class_map():
    per_file = {}
    for f in css_files():
        names = set()
        for selector, _ in css_blocks(read(f)):
            names.update(re.findall(r"\.(-?[a-zA-Z_][\w-]*)", selector))
        per_file[rel(f)] = names
    words = Counter()
    for f in js_files(mock=False):
        for literal in re.findall(r"'[^'\n]*'|\"[^\"\n]*\"|`[^`]*`", read(f)):
            words.update(re.findall(r"[a-zA-Z_][\w-]*", literal))
    index = read(UI / "index.html")
    words.update(re.findall(r"[a-zA-Z_][\w-]*", " ".join(re.findall(r'class="([^"]+)"', index))))
    tests = Counter()
    for f in (ROOT / "tests").glob("*.py"):
        for name in re.findall(r"\.([a-zA-Z_][\w-]*)", read(f)):
            tests[name] += 1
    return per_file, words, tests


def routes():
    text = read(JS / "routes.js")
    out = []
    for m in re.finditer(r"\{ path: '([^']*)', id: '([^']*)'([^\n]*)", text):
        rest = m.group(3)
        parent = re.search(r"parent: '([^']*)'", rest)
        load = re.search(r"import\('([^']*)'\)", rest)
        out.append((m.group(1), m.group(2), "no" if "nav: false" in rest else "yes", parent.group(1) if parent else "", load.group(1) if load else ""))
    return out


def components():
    rows = []
    sources = {f: read(f) for f in js_files(mock=False)}
    for f in sorted((JS / "components").rglob("*.js")):
        exports = re.findall(r"^export (?:async )?(?:default )?(?:function\*? |const |class )?([\w]+)", sources[f], re.MULTILINE)
        name = f.name
        users = sum(1 for g, text in sources.items() if g != f and re.search(rf"from '[^']*/{re.escape(name)}'", text))
        rows.append((rel(f), len(sources[f].splitlines()), users, [e for e in exports if e != "function"]))
    return rows


def callsites(pattern, mock=False, skip=()):
    out = []
    for f in js_files(mock=mock):
        if rel(f) in skip:
            continue
        for i, line in enumerate(read(f).splitlines(), 1):
            m = re.search(pattern, line)
            if m:
                out.append((rel(f), i, m))
    return out


def bridge():
    per_file, names = {}, []
    for f in sorted((ROOT / "vortexmc").glob("api*.py")):
        found = re.findall(r"@bridge\s*(?:\n\s*@[^\n]+)*\n\s*(?:async )?def (\w+)", read(f))
        if found:
            per_file[f.name] = found
            names += found
    text = "\n".join(read(f) for f in js_files(mock=False))
    used = {n for n in names if re.search(rf"\bapi\.{n}\b|\b{n}\b", text)}
    return per_file, names, used


def events():
    py = set()
    for f in (ROOT / "vortexmc").rglob("*.py"):
        py.update(re.findall(r"\bbus\.emit\(\s*[\"']([\w-]+)[\"']", read(f)))
        py.update(re.findall(r"\bemit\(\s*[\"']([\w-]+)[\"']", read(f)))
    js = {m.group(1) for _, _, m in callsites(r"(?:\bon|subscribe)\('([a-z_]+)',\s*\(?")}
    return sorted(py), sorted(js)


def settings():
    text = read(ROOT / "vortexmc" / "core" / "config.py")
    block = re.search(r'^DEFAULTS.*?^\}', text, re.DOTALL | re.MULTILINE).group(0)
    return re.findall(r'"(\w+)":', block)


def mock_flags():
    flags = defaultdict(set)
    for f in JS.glob("*.js"):
        if f.name.startswith("mock") or f.name == "preboot.js":
            for name in re.findall(r"(?:\bq|params|query)\.(?:get|has)\('([\w-]+)'\)", read(f)):
                flags[name].add(f.name)
    return flags


def i18n():
    keys = json.loads(read(JS / "i18n" / "en.json"))
    return len(keys), Counter(k.split(".")[0] for k in keys)


def icons():
    names = re.findall(r'<symbol[^>]*id="([^"]+)"', read(UI / "assets" / "icons.svg"))
    return names


def hardcoded():
    """Values that live outside the tokens: what a later phase must not carry over by accident."""
    rows = []
    for f in js_files(mock=False):
        if "hero/" in rel(f) or "pages/design/" in rel(f) or rel(f) == "presets.js":
            label = "allowed by test_design"
        else:
            label = ""
        for i, line in enumerate(strip_js_comments(read(f)).splitlines(), 1):
            for m in re.finditer(r"#[0-9a-fA-F]{6}\b|\brgba?\(\d|\bcubic-bezier\(", line):
                rows.append((rel(f), i, m.group(0), label))
    return rows


def pinned_selectors():
    per_test, sels = {}, Counter()
    pat = re.compile(r"""(?:locator|wait_for_selector|query_selector(?:_all)?|querySelector(?:All)?|click|fill|is_visible)\(\s*[f]?["'`]([^"'`]+)""")
    for f in sorted((ROOT / "tests").glob("test_*.py")):
        found = pat.findall(read(f))
        found = [s for s in found if re.search(r"[.#\[]", s)]
        if found:
            per_test[f.name] = len(found)
            sels.update(found)
    return per_test, sels


def render():
    w = []
    p = w.append
    p("# UI inventory data (generated, do not edit)")
    p("")
    p("Regenerate with `python tools/ui_inventory.py`. The written inventory is docs/UI_INVENTORY.md.")
    defined, overrides, css_uses, js_uses = tokens()
    per_css, words, test_words = class_map()
    route_rows = routes()
    comp_rows = components()
    per_api, api_names, api_used = bridge()
    i18n_total, i18n_groups = i18n()
    icon_names = icons()
    all_classes = set().union(*per_css.values())
    p("")
    p("## Totals")
    p(f"- Stylesheets {len(css_files())}, {sum(len(read(f).splitlines()) for f in css_files())} lines, {sum(f.stat().st_size for f in css_files())} bytes.")
    p(f"- JS modules {len(js_files())} ({len(js_files(mock=False))} without mocks), {sum(len(read(f).splitlines()) for f in js_files())} lines.")
    p(f"- Custom properties {len(defined)}, classes {len(all_classes)}, routes {len(route_rows)}, components {len(comp_rows)}.")
    p(f"- Bridge methods {len(api_names)}, strings {i18n_total}, icons {len(icon_names)}, settings keys {len(settings())}.")
    p("")
    p("## Routes (frozen: brief rule 1)")
    p("| Hash | Id | In nav | Parent | Module |")
    p("|---|---|---|---|---|")
    for path, rid, nav, parent, load in route_rows:
        p(f"| `#{path}` | {rid} | {nav} | {parent} | `{load}` |")
    linked = set(re.findall(r'href="(css/[^"]+)"', read(UI / "index.html")))
    p("")
    p("## Stylesheets (load order, rebuild phase)")
    p("| File | Lines | Bytes | Classes | Phase |")
    p("|---|---|---|---|---|")
    ordered = re.findall(r'href="css/([^"]+)"', read(UI / "index.html"))
    for name in ordered:
        f = CSS / name
        p(f"| `{name}` | {len(read(f).splitlines())} | {f.stat().st_size} | {len(per_css.get(rel(f), ()))} | {CSS_PHASE.get(f.stem, 'P1' if 'themes' in name else '?')} |")
    missing = [rel(f) for f in css_files() if f"css/{f.relative_to(CSS).as_posix()}" not in linked]
    p(f"\nNot linked from index.html: {', '.join(missing) or 'none'}.")
    p("")
    p("## Custom properties (uses counted in CSS and non-mock JS)")
    p("| Token | Defined in | CSS uses | JS uses |")
    p("|---|---|---|---|")
    for name in sorted(defined):
        where = ", ".join(sorted({Path(x).name for x in defined[name]}))
        p(f"| `{name}` | {where} | {css_uses[name]} | {js_uses[name]} |")
    undefined = sorted(n for n in css_uses if n not in defined)
    p(f"\nUsed in CSS with no CSS definition (set from JS or inline): {', '.join(f'`{n}`' for n in undefined) or 'none'}.")
    p("")
    p("## Tokens redefined below :root (aliases must be re-declared on these scopes)")
    p("| Selector | Tokens |")
    p("|---|---|")
    for selector in sorted(overrides):
        names = sorted(overrides[selector])
        safe = selector.replace("|", "\\|")
        p(f"| `{safe}` | {' '.join(names)} |")
    p("")
    p("## Classes per stylesheet (`name*` = no string in JS or index.html names it: may be dynamic or dead)")
    for f in ordered:
        key = f"css/{f}"
        names = sorted(per_css.get(key, ()))
        if names:
            p(f"- `{f}`: " + " ".join(n + ("" if words[n] else "*") for n in names))
    pinned = sorted(n for n in all_classes if test_words[n])
    p("")
    p("## Components")
    p("| Module | Lines | Imported by | Exports |")
    p("|---|---|---|---|")
    for path, lines, users, exports in comp_rows:
        p(f"| `{path}` | {lines} | {users} | {' '.join(exports)} |")
    p("")
    p("## Pages and page parts")
    p("| Module | Lines |")
    p("|---|---|")
    for f in sorted((JS / "pages").rglob("*.js")):
        p(f"| `{rel(f)}` | {len(read(f).splitlines())} |")
    p("")
    p("## Dialog call sites")
    for f, i, m in callsites(r"\b(openDialog|confirmDialog)\(\s*\{?\s*(?:title:\s*([^,]+))?", skip=("components/dialog.js",)):
        p(f"- `{f}:{i}` {m.group(1)} {m.group(2) or ''}".rstrip())
    p("")
    p("## Default browser controls still on screen")
    natives = callsites(r"h\('(select)'|type:\s*'(color|file|number|range|search)'", skip=())
    grouped = defaultdict(list)
    for f, i, m in natives:
        grouped[m.group(1) or m.group(2)].append(f"{f}:{i}")
    for kind in sorted(grouped):
        p(f"- {kind} ({len(grouped[kind])}): " + ", ".join(f"`{x}`" for x in grouped[kind]))
    p("")
    p("## Bridge (frozen: brief rule 1)")
    p(f"{len(api_names)} methods, {len(api_used)} named in UI JS.")
    for name, found in per_api.items():
        p(f"- `{name}` ({len(found)}): {' '.join(found)}")
    py, js = events()
    p("")
    p("## Events")
    p(f"- Emitted by Python: {' '.join(py)}")
    p(f"- Listened to in JS: {' '.join(js)}")
    p("")
    p("## Settings keys (frozen on-disk format until a phase bumps the schema)")
    p(" ".join(f"`{k}`" for k in settings()))
    p("")
    p("## Mock flags (`/?mock=1&...`)")
    flags = mock_flags()
    p(" ".join(f"`{k}`" for k in sorted(flags)))
    p("")
    p("## Strings by area")
    p(" ".join(f"{k} {v}" for k, v in i18n_groups.most_common()))
    p("")
    p("## Icons in the sprite")
    p(" ".join(sorted(icon_names)))
    p("")
    p("## Raw colors and curves in non-mock JS")
    rows = hardcoded()
    groups = Counter((f, lab) for f, _, _, lab in rows)
    for (f, lab), n in sorted(groups.items()):
        p(f"- `{f}`: {n}" + (f" ({lab})" if lab else ""))
    per_test, sels = pinned_selectors()
    p("")
    p("## Selectors pinned by tests (a restyle may need to update these, brief rule 1)")
    p(f"{len(sels)} distinct selectors in {len(per_test)} test files; {len(pinned)} CSS classes appear in test text.")
    for name, n in sorted(per_test.items(), key=lambda kv: -kv[1]):
        p(f"- `{name}`: {n}")
    return "\n".join(w) + "\n"


if __name__ == "__main__":
    text = render()
    if "--stdout" in sys.argv:
        sys.stdout.write(text)
    else:
        OUT.write_text(text, encoding="utf-8")
        print(f"{OUT.relative_to(ROOT)}: {len(text.splitlines())} lines")
