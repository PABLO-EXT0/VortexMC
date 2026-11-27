#!/usr/bin/env python3
"""Live-preview generator. No cargo, no Rust. See docs/native-ui/LIVE_PREVIEW.md.

  gen.py tree                      refresh .cache/ui (symlinks to crates/vx-ui/ui + a kit.slint whose IconSet draws real icons)
  gen.py data <layout> <page>      write .cache/<layout>-<page>.json (autofilled mock data + scenes.py overrides), print its path
"""
import json, os, re, sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.abspath(os.path.join(HERE, "..", ".."))
UI = os.path.join(ROOT, "crates", "vx-ui", "ui")
CACHE = os.environ.get("PREVIEW_CACHE", os.path.join(HERE, ".cache"))
SPRITE = os.path.join(ROOT, "vortexmc", "ui", "assets", "icons.svg")


# ---------------------------------------------------------------- derived tree
def icon_files():
    out = os.path.join(CACHE, "icons")
    os.makedirs(out, exist_ok=True)
    names = []
    txt = open(SPRITE, encoding="utf-8").read()
    for m in re.finditer(r'<symbol id="([^"]+)" viewBox="([^"]+)">(.*?)</symbol>', txt, re.S):
        n, vb, body = m.groups()
        names.append(n)
        p = os.path.join(out, n + ".svg")
        if not os.path.exists(p):
            open(p, "w").write(
                f'<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="{vb}" fill="none" '
                f'stroke="#ffffff" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">{body}</svg>')
    blank = os.path.join(out, "_blank.svg")
    if not os.path.exists(blank):
        open(blank, "w").write('<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16"><rect width="16" height="16" rx="3" fill="#8899aa" fill-opacity="0.35"/></svg>')
    return names


def patched_kit(names):
    src = open(os.path.join(UI, "kit.slint"), encoding="utf-8").read()
    chain = "\n".join(f'        if n == "{n}" {{ return @image-url("../icons/{n}.svg"); }}' for n in names)
    tiles = "\n".join(f'        if k == "{n[:-4]}" {{ return @image-url("../assets/blocks/{n}"); }}' for n in sorted(os.listdir(os.path.join(UI, "..", "assets", "blocks"))))
    stub = f"""export global IconSet {{
    // PREVIEW STUB (tools/preview/gen.py): the real one is Rust (icons.rs). Same callbacks, drawn from the sprite.
    pure callback icon(string, length) -> image;
    pure callback icon-colour(string, length) -> image;
    pure callback coloured(string) -> bool;
    pure callback block(string, length) -> image;
    pure callback glyph(string, length) -> image;
    pure callback ring(float, length) -> image;
    icon(n, s) => {{
{chain}
        return @image-url("../icons/_blank.svg");
    }}
    icon-colour(n, s) => {{ return self.icon(n, s); }}
    coloured(n) => {{ return false; }}
    block(k, s) => {{
{tiles}
        return @image-url("../icons/_blank.svg");
    }}
    glyph(k, s) => {{ return @image-url("../icons/_blank.svg"); }}
    ring(p, s) => {{ return @image-url("../icons/_blank.svg"); }}
}}"""
    new, n = re.subn(r"export global IconSet \{.*?\n\}", lambda m: stub, src, count=1, flags=re.S)
    if n != 1:
        sys.exit("gen.py: could not find `export global IconSet {...}` in kit.slint (update the regex)")
    return new


def tree():
    os.makedirs(os.path.join(CACHE, "ui"), exist_ok=True)
    names = icon_files()
    a = os.path.join(CACHE, "assets")
    if not os.path.islink(a):
        os.symlink(os.path.join(UI, "..", "assets"), a)
    want = set()
    for f in os.listdir(UI):
        if not f.endswith(".slint"):
            continue
        want.add(f)
        dst = os.path.join(CACHE, "ui", f)
        if f == "kit.slint":
            new = patched_kit(names)
            if not os.path.exists(dst) or open(dst).read() != new:
                if os.path.islink(dst):
                    os.remove(dst)
                open(dst, "w").write(new)
        else:  # real copies, not symlinks: the viewer's file watcher misses a change made through a symlink
            new = open(os.path.join(UI, f), encoding="utf-8").read()
            if os.path.islink(dst):
                os.remove(dst)
            if not os.path.exists(dst) or open(dst, encoding="utf-8").read() != new:
                open(dst, "w", encoding="utf-8").write(new)
    for f in os.listdir(os.path.join(CACHE, "ui")):
        if f not in want:
            os.remove(os.path.join(CACHE, "ui", f))


# ---------------------------------------------------------------- schema
def strip_comments(s):
    s = re.sub(r"/\*.*?\*/", "", s, flags=re.S)
    return re.sub(r"//[^\n]*", "", s)


def split_top(body, sep):
    out, d, cur = [], 0, ""
    for ch in body:
        if ch in "([{<":
            d += 1
        elif ch in ")]}>":
            d -= 1
        if ch == sep and d == 0:
            out.append(cur)
            cur = ""
        else:
            cur += ch
    if cur.strip():
        out.append(cur)
    return out


def block_at(s, i):
    d = 0
    for j in range(i, len(s)):
        if s[j] == "{":
            d += 1
        elif s[j] == "}":
            d -= 1
            if d == 0:
                return s[i + 1:j], j
    return s[i + 1:], len(s)


def schema():
    structs, globs = {}, {}
    for f in sorted(os.listdir(UI)):
        if not f.endswith(".slint"):
            continue
        s = strip_comments(open(os.path.join(UI, f), encoding="utf-8").read())
        for m in re.finditer(r"export struct (\w+)\s*\{", s):
            body, _ = block_at(s, m.end() - 1)
            fields = {}
            for part in split_top(body, ","):
                if ":" in part:
                    k, t = part.split(":", 1)
                    fields[k.strip()] = t.strip()
            structs[m.group(1)] = fields
        for m in re.finditer(r"export global (\w+)\s*\{", s):
            body, _ = block_at(s, m.end() - 1)
            flat, d = "", 0
            for ch in body:  # drop nested {...} (callback bodies, bindings with blocks)
                if ch == "{":
                    d += 1
                elif ch == "}":
                    d -= 1
                    if d == 0:
                        flat += ";"
                elif d == 0:
                    flat += ch
            props = {}
            for stmt in flat.split(";"):
                mm = re.match(r"\s*(in-out|in|out)?\s*property\s*<(.+?)>\s*([\w-]+)\s*(?::(.*))?$", stmt.strip(), re.S)
                if mm and mm.group(1) != "out":
                    props[mm.group(3)] = (mm.group(2).strip(), (mm.group(4) or "").strip())
            globs[m.group(1)] = props
    return structs, globs


# properties that choose what is shown (page, tab, dialog...): never autofilled, scenes.py sets them
SELECTOR = re.compile(r"(^|-)(route|page|tab|dialog|view|kind|mode|state|section|frame|behind|id|key|layout|look|sort|group|step|stage|variant|menu|popup|open|focus|hover|sel|selected|current|active|on|visible)(-|$)")


def human(name):
    return name.replace("-", " ").capitalize()


_IC = ["house", "box", "compass", "user", "settings", "folder", "globe"]
_n = [0]


def fill_value(structs, t, label, depth):
    if t == "image":  # inside a struct row only (a bare image would be a wrong-typed ()): a sprite icon
        if "." not in label:
            return None
        _n[0] += 1
        return os.path.join(CACHE, "icons", _IC[_n[0] % len(_IC)] + ".svg")
    if t == "string":
        return label.rstrip(".").strip()
    if "." in label and t in ("bool", "length", "duration", "angle", "percent", "color", "brush"):
        return {"bool": False, "length": 0, "duration": 0, "angle": 0, "percent": 0}.get(t, "#00000000")  # a row needs every field
    if t == "int":
        return 1
    if t == "float":
        return 0.5
    if t.startswith("[") and t.endswith("]") and depth < 2:
        inner = t[1:-1].strip()
        rows = [fill_value(structs, inner, f"{label} {i}", depth + 1) for i in range(1, 4)]
        return [r for r in rows if r is not None]
    if t in structs and depth < 3:
        o = {}
        for k, ft in structs[t].items():
            v = fill_value(structs, ft, f"{label} {k}.", depth + 1)
            if v is not None:
                o[k] = v
        return o
    return None  # bool/colour/length/image: keep the Slint default


_SCHEMA = []


def blank(sname, **kw):
    """One complete row of struct `sname` (every field present, empty), with `kw` set. Field names use `_` for `-`."""
    if not _SCHEMA:
        _SCHEMA.append(schema())
    structs = _SCHEMA[0][0]

    def z(t):
        if t == "string": return ""
        if t == "bool": return False
        if t in ("int", "float", "length", "duration", "angle", "percent"): return 0
        if t == "image": return os.path.join(CACHE, "icons", "_blank.svg")
        if t in ("color", "brush"): return "#00000000"
        if t.startswith("["): return []
        if t in structs: return {k: z(v) for k, v in structs[t].items()}
        return 0
    row = {k: z(t) for k, t in structs[sname].items()}
    for k, v in kw.items():
        k = k.replace("_", "-")
        if k not in row:
            raise KeyError(f"{sname} has no field {k}")
        row[k] = v
    return row


def autofill():
    structs, globs = schema()
    data = {}
    for g, props in globs.items():
        o = {}
        for name, (t, dflt) in props.items():
            if SELECTOR.search(name) or (t == "string" and dflt):
                continue
            v = fill_value(structs, t, human(name), 0)
            if v is not None:
                o[name] = v
        if o:
            data[g] = o
    return data, globs


def merge(a, b):
    for k, v in b.items():
        if isinstance(v, dict) and isinstance(a.get(k), dict):
            merge(a[k], v)
        else:
            a[k] = v
    return a


def data(layout, page):
    sys.path.insert(0, HERE)
    import scenes
    d, globs = autofill()
    if not os.environ.get("PREVIEW_FILL"):  # placeholders for every unset text/list: noisy, so opt-in (see LIVE_PREVIEW.md)
        d = {}
    merge(d, scenes.scene(layout, page))
    for g in list(d):  # a stale override must not break the whole load
        if g in globs:
            for p in list(d[g]):
                if p not in globs[g]:
                    sys.stderr.write(f"scenes: unknown {g}.{p} (ignored)\n")
                    del d[g][p]
    os.makedirs(CACHE, exist_ok=True)
    out = os.path.join(CACHE, f"{layout}-{page}.json")
    json.dump(d, open(out, "w"), indent=1)
    return out


if __name__ == "__main__":
    c = sys.argv[1] if len(sys.argv) > 1 else ""
    if c == "tree":
        tree()
    elif c == "data":
        tree()
        print(data(sys.argv[2], sys.argv[3]))
    else:
        sys.exit(__doc__)
