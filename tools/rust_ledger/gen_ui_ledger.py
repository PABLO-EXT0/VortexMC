"""Generate the native-UI ledger (docs/native-ui/ledger/*.json) from the webview UI in vortexmc/ui.

    python tools/rust_ledger/gen_ui_ledger.py            # write the ledger
    python tools/rust_ledger/gen_ui_ledger.py --check    # print the counts, write nothing

Row: {id, kind, source:"file:line", phase, status, rust_path, test, notes} (`phase` is U1..U10, so `cargo xtask uiledger
check --upto U4` can gate a phase). Re-running keeps status/rust_path/test/notes already set on a row (matched by id);
a row whose source vanished is kept as "disputed". Extra kind beyond the plan's list: `bridge_call` (which page or
component calls which bridge method), the plan asks for "every bridge method each page calls".
"""
from __future__ import annotations

import argparse
import json
import re
import sys
from collections import defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
UI = ROOT / "vortexmc" / "ui"
JS, CSS = UI / "js", UI / "css"
OUT = ROOT / "docs" / "native-ui" / "ledger"
KEEP = ("status", "rust_path", "test", "notes")
KINDS = ["page", "route", "component", "layout", "theme", "token", "preset", "font", "locale", "shortcut", "motion",
         "sound", "setting_control", "dialog", "event_use", "bridge_call", "test"]


def read(p: Path) -> str:
    return p.read_text(encoding="utf-8", errors="replace")


def rel(p: Path) -> str:
    return p.relative_to(ROOT).as_posix()


def js_files(mock: bool = False):
    for f in sorted(JS.rglob("*.js")):
        if mock or not (f.name.startswith("mock") or "/mock" in f.as_posix()):
            yield f


def lines_of(f: Path):
    return enumerate(read(f).splitlines(), 1)


def strip_css(t: str) -> str:
    return re.sub(r"/\*.*?\*/", lambda m: "\n" * m.group(0).count("\n"), t, flags=re.S)


PAGE_PHASE = {"home": "U4", "accounts": "U4", "skin": "U4", "instances": "U5", "instance": "U5", "discover": "U6",
              "packs": "U6", "trash": "U6", "modpacks": "U6", "settings": "U7", "design": "U7", "security": "U7",
              "horizon": "U8", "horizon_project": "U8", "themelab": "U3"}
# component path regex -> phase (first match wins), default U2
COMP_PHASE = [
    (r"components/(theme_editor|presetchip|rail|sidebar|titlebar|topbar|skyline)", "U3"),
    (r"components/(wizard|skinviewer|skinlib|skinhead|login|elyby_login|accountmenu|accounttype|avatar)", "U4"),
    (r"components/(horizon|channel|risk)", "U8"),
    (r"components/(packreview|contentcard|removal|transfer|updates)", "U6"),
    (r"components/(datafolder|health|safemode)", "U7"),
]
TOP_PHASE = [(r"^(app|router|routes|api|store|session|startup|preboot|prefetch|i18n|whatsnew)\.js$", "U1"),
             (r"^(theme|theme_audit|presets|preset_engine|auto_tint|color_core|glass_sheen|motion|layouts)\.js$", "U3"),
             (r"^(sound)\.js$", "U2"), (r"^(console_feed|console_store)\.js$", "U5")]


def phase_of(path: str) -> str:
    p = path.split("vortexmc/ui/js/", 1)[-1]
    m = re.match(r"pages/(\w+)", p)
    if m:
        if "/horizon" in p and m.group(1) == "instance":
            return "U8"
        if m.group(1) in ("settings", "instances") and "importwizard" in p or "import_loader" in p:
            return "U6"
        return PAGE_PHASE.get(m.group(1), "U5")
    if p.startswith("layouts/") or p.startswith("motion/") or p.startswith("alive/") or p.startswith("splash/"):
        return "U3" if not p.startswith("splash/") else "U1"
    if p.startswith("hero/"):
        return "U4"
    for pat, ph in COMP_PHASE:
        if re.search(pat, p):
            return ph
    if p.startswith("components/"):
        return "U2"
    for pat, ph in TOP_PHASE:
        if re.match(pat, p):
            return ph
    return "U1"


class Rows:
    def __init__(self):
        self.by_kind: dict[str, list[dict]] = defaultdict(list)
        self.seen: set[str] = set()

    def add(self, kind, name, source, phase, notes="", **extra):
        rid = f"{kind}/{name}"
        n = 2
        while rid in self.seen:
            rid = f"{kind}/{name}#{n}"
            n += 1
        self.seen.add(rid)
        row = {"id": rid, "kind": kind, "source": source, "phase": phase, "status": "todo", "rust_path": None,
               "test": None, "notes": notes}
        row.update(extra)
        self.by_kind[kind].append(row)


def gen_pages_components(R: Rows):
    for f in sorted((JS / "pages").rglob("*.js")):
        r = f.relative_to(JS / "pages").as_posix()
        if "/" not in r:
            R.add("page", r[:-3], rel(f), phase_of(rel(f)))
        else:
            R.add("component", "pages/" + r, rel(f), phase_of(rel(f)))
    for f in sorted((JS / "components").rglob("*.js")):
        R.add("component", f.relative_to(JS).as_posix(), rel(f), phase_of(rel(f)))
    for f in sorted(JS.glob("*.js")):
        if f.name.startswith("mock") or f.name == "mock.js":
            continue
        R.add("component", f"core/{f.name}", rel(f), phase_of(rel(f)))
    for sub in ("alive", "hero", "splash"):
        for f in sorted((JS / sub).rglob("*.js")):
            R.add("component", f.relative_to(JS).as_posix(), rel(f), phase_of(rel(f)))


def gen_routes(R: Rows):
    for i, line in lines_of(JS / "routes.js"):
        m = re.search(r"\{ path: '([^']*)', (?:alias: \[([^\]]*)\], )?id: '([^']*)'(.*)", line)
        if m:
            extra = {"path": m.group(1), "nav": "nav: false" not in m.group(4)}
            R.add("route", m.group(3), f"vortexmc/ui/js/routes.js:{i}", PAGE_PHASE.get(m.group(3).replace("-", "_"), "U1"),
                  **extra)


def gen_layouts(R: Rows):
    reg = read(JS / "layouts" / "registry.js")
    ids = re.findall(r"id: '([\w-]+)'", reg) or ["vortex", "crit", "leather", "prism", "xmcl"]
    for i, line in lines_of(JS / "layouts" / "registry.js"):
        m = re.match(r"\s*\{ id: '([\w-]+)'", line)
        if m:
            R.add("layout", m.group(1), f"vortexmc/ui/js/layouts/registry.js:{i}", "U3")
    for d in sorted(p for p in (JS / "layouts").iterdir() if p.is_dir()):
        R.add("layout", d.name, rel(d / "entry.js") + ":1", "U3", "registered layout (entry.js exports its REGISTRY record)")
        for f in sorted(d.glob("*.js")):
            R.add("layout", f"{d.name}/{f.stem}", rel(f), "U3")
        c = CSS / "layouts" / f"{d.name}.css"
        if c.exists():
            R.add("layout", f"{d.name}/css", rel(c), "U3")
    lay = CSS / "layouts"
    for f in sorted(lay.rglob("*.css")):
        if f.parent == lay and (lay / f.stem).is_dir() or f.parent != lay:
            R.add("layout", f"css/{f.relative_to(lay).with_suffix('').as_posix()}", rel(f), "U3")


def gen_themes_tokens(R: Rows):
    R.add("theme", "dark", "vortexmc/ui/css/tokens.css:1", "U3", "base (:root) palette")
    for f in sorted((CSS / "themes").glob("*.css")):
        R.add("theme", f.stem, rel(f), "U3")
    first: dict[str, str] = {}
    for f in sorted(CSS.rglob("*.css")):
        for i, line in lines_of(f):
            for name in re.findall(r"(--[\w-]+)\s*:", strip_css(line)):
                first.setdefault(name, f"{rel(f)}:{i}")
    for name, src in sorted(first.items()):
        R.add("token", name, src, "U3")


def gen_presets(R: Rows):
    for i, line in lines_of(JS / "presets.js"):
        m = re.match(r"\s*(?:const\s+\w+\s*=\s*)?(?:preset\(|\{\s*id:\s*)'([\w-]+)'", line)
        if m and "BASES" not in line:
            R.add("preset", m.group(1), f"vortexmc/ui/js/presets.js:{i}", "U3")
    text = read(JS / "presets.js")
    for m in re.finditer(r"preset\(\s*'([\w-]+)'", text):
        rid = f"preset/{m.group(1)}"
        if rid not in R.seen:
            R.add("preset", m.group(1), f"vortexmc/ui/js/presets.js:{text[:m.start()].count(chr(10)) + 1}", "U3")
    for i, line in lines_of(JS / "presets.js"):
        m = re.search(r"\{ id: '([\w-]+)', name:", line)
        if m and f"preset/{m.group(1)}" not in R.seen:
            R.add("preset", "base-" + m.group(1), f"vortexmc/ui/js/presets.js:{i}", "U3", "BASES entry")
    R.add("preset", "engine", "vortexmc/ui/js/preset_engine.js:1", "U3", "apply/step/import/export; round-trip with Python files")


def gen_fonts(R: Rows):
    for f in sorted((UI / "assets" / "fonts").glob("*.woff2")):
        R.add("font", f.name, rel(f), "U1")
    for i, line in lines_of(CSS / "fonts.css"):
        m = re.search(r"font-family:\s*'?([\w ]+)'?", line)
        if m and "@font-face" not in line and "src" not in line:
            R.add("font", "face-" + m.group(1).strip().replace(" ", "-").lower(), f"vortexmc/ui/css/fonts.css:{i}", "U1")


def gen_locales(R: Rows):
    for f in sorted((JS / "i18n").glob("*.json")):
        data = json.loads(read(f))
        ns: dict[str, int] = defaultdict(int)
        for k in data:
            ns[k.split(".")[0]] += 1
        R.add("locale", f.stem, rel(f), "U1", f"{len(data)} keys")
        for n, c in sorted(ns.items()):
            R.add("locale", f"{f.stem}/{n}", rel(f), "U1", f"{c} keys in namespace; every key must resolve in Rust")


def gen_shortcuts(R: Rows):
    sc = JS / "components" / "shortcuts.js"
    en = json.loads(read(JS / "i18n" / "en.json"))
    for i, line in lines_of(sc):
        m = re.match(r"\s*\[\[(.*)\], tr\('([\w.]+)'\)\]", line)
        if m:
            keys = [en.get(k, k) for k in re.findall(r"tr\('([\w.]+)'\)", m.group(1))] + re.findall(r"'([^']{1,12})'", re.sub(r"tr\('[^']*'\)", "", m.group(1)))
            R.add("shortcut", m.group(2).split(".")[-1], f"{rel(sc)}:{i}", "U2", "+".join(keys))
    seen = set()
    for f in js_files():
        for i, line in lines_of(f):
            for m in re.finditer(r"\bkey\s*===?\s*'([^']+)'|\bcode\s*===?\s*'([^']+)'", line):
                k = m.group(1) or m.group(2)
                tag = (f.name, k)
                if tag in seen:
                    continue
                seen.add(tag)
                R.add("shortcut", f"key/{f.stem}/{k}", f"{rel(f)}:{i}", phase_of(rel(f)) if phase_of(rel(f)) != "U1" else "U2")


def gen_motion(R: Rows):
    for f in sorted((JS / "motion").glob("*.js")) + [JS / "motion.js"]:
        R.add("motion", f"js/{f.stem}", rel(f), "U3")
    for f in sorted(CSS.rglob("*.css")):
        for i, line in lines_of(f):
            m = re.search(r"@keyframes\s+([\w-]+)", line)
            if m:
                R.add("motion", f"keyframes/{m.group(1)}", f"{rel(f)}:{i}", "U3")
    for i, line in lines_of(CSS / "motion.css"):
        m = re.match(r"\s*(--(?:dur|ease|stagger|motion)[\w-]*)\s*:", line)
        if m:
            R.add("motion", f"token/{m.group(1)}", f"vortexmc/ui/css/motion.css:{i}", "U3")


def gen_sounds(R: Rows):
    for i, line in lines_of(JS / "sound.js"):
        m = re.match(r"\s*'?([\w-]+)'?:\s*\[\{", line)
        if m:
            R.add("sound", m.group(1), f"vortexmc/ui/js/sound.js:{i}", "U2")
    R.add("sound", "engine", "vortexmc/ui/js/sound.js:1", "U2", "setting gate, volume, Lite mute, lazy start on gesture")


CONTROL = r"\b(toggle|segmented|slider|select|checkbox|radioGroup|choiceCards|numberStepper|textInput|tabs|selectBox)\(\s*\{?\s*(?:[^}\n]*?name:\s*'([\w.-]+)')?"


def gen_controls_dialogs(R: Rows):
    for f in sorted((JS / "pages" / "settings").glob("*.js")) + [JS / "pages" / "settings.js"]:
        for i, line in lines_of(f):
            m = re.search(CONTROL, line)
            if m and not re.match(r"\s*(export |import )", line):
                R.add("setting_control", f"{f.stem}/{m.group(2) or m.group(1)}", f"{rel(f)}:{i}", "U7", m.group(1))
    for f in js_files():
        txt = read(f)
        for i, line in lines_of(f):
            if re.search(r"\b(openDialog|confirmDialog|nameDialog|askName)\(", line) and not re.match(r"\s*(export|import)", line):
                tm = re.search(r"title:\s*(?:tr?\('([\w.]+)'\)|'([^']+)')", " ".join(txt.splitlines()[i - 1:i + 3]))
                label = (tm.group(1) or tm.group(2)) if tm else f"L{i}"
                R.add("dialog", f"{f.stem}/{label}", f"{rel(f)}:{i}", phase_of(rel(f)))


def gen_events_bridge(R: Rows):
    seen = set()
    for f in js_files():
        for i, line in lines_of(f):
            for m in re.finditer(r"\b(?:on|subscribe)\('([a-z_][\w-]*)'\s*,", line):
                if (f, m.group(1)) not in seen:
                    seen.add((f, m.group(1)))
                    R.add("event_use", f"{m.group(1)}@{f.stem}", f"{rel(f)}:{i}", phase_of(rel(f)))
    for f in js_files():
        done = set()
        for i, line in lines_of(f):
            if f.name == "api.js":
                continue
            for m in re.finditer(r"\bapi\.([a-z_]\w*)\(", line):
                if m.group(1) not in done:
                    done.add(m.group(1))
                    R.add("bridge_call", f"{rel(f).split('js/', 1)[1][:-3]}:{m.group(1)}", f"{rel(f)}:{i}", phase_of(rel(f)))


def gen_tests(R: Rows):
    for f in sorted((ROOT / "tests").glob("*.py")):
        t = read(f)
        if re.search(r"playwright|vortexmc/ui|ui_bundle|build_ui|node\b|layout|golden", t) and not f.name.endswith("fx.py"):
            R.add("test", f.name, rel(f), "U9", "port as a Rust UI test or record N/A with reason")
    for f in sorted((ROOT / "tests").rglob("*.mjs")) + sorted((ROOT / "tests").rglob("*.js")):
        R.add("test", f.name, rel(f), "U9")
    R.add("test", "golden-set", "tests/golden", "U9", "visual goldens of the webview UI")


def build() -> dict[str, list[dict]]:
    R = Rows()
    for g in (gen_pages_components, gen_routes, gen_layouts, gen_themes_tokens, gen_presets, gen_fonts, gen_locales,
              gen_shortcuts, gen_motion, gen_sounds, gen_controls_dialogs, gen_events_bridge, gen_tests):
        g(R)
    return {k: R.by_kind.get(k, []) for k in KINDS}


def merge(new: dict[str, list[dict]]) -> dict[str, list[dict]]:
    for kind, rows in new.items():
        p = OUT / f"{kind}.json"
        old = {r["id"]: r for r in json.loads(read(p))} if p.exists() else {}
        ids = {r["id"] for r in rows}
        for r in rows:
            if r["id"] in old:
                r.update({k: old[r["id"]].get(k, r[k]) for k in KEEP})
        for rid, o in old.items():
            if rid not in ids:
                o["status"] = "disputed"
                o["notes"] = (o.get("notes") or "") + " source disappeared from vortexmc/ui"
                rows.append(o)
    return new


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--check", action="store_true")
    a = ap.parse_args()
    rows = build()
    total = sum(map(len, rows.values()))
    for k, v in rows.items():
        print(f"{k:16}{len(v):6}")
    print(f"{'total':16}{total:6}")
    if a.check:
        empty = [k for k, v in rows.items() if not v]
        if empty:
            print("empty kinds:", empty)
            return 1
        return 0
    OUT.mkdir(parents=True, exist_ok=True)
    for kind, rs in merge(rows).items():
        (OUT / f"{kind}.json").write_text(json.dumps(rs, indent=1, ensure_ascii=False) + "\n", encoding="utf-8")
    return 0


if __name__ == "__main__":
    sys.exit(main())
