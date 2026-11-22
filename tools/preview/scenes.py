"""Scene overrides: what each (layout, page) sets on top of the autofilled placeholders.
A scene is {Global: {prop: value}} (plus bare keys for AppWindow's own properties). `blank(Struct, **fields)` builds a full row.
Windowed lists (Discover cards, rows) carry their own x/y/w/h in the app (Rust lays them out): the helpers here do the same."""
import os
from gen import blank, CACHE

W, H = (int(v) for v in os.environ.get("PREVIEW_SIZE", "1100x760").split("x"))

LIST = {
    "vortex": ["home", "discover"],
}

def icon(n):
    return os.path.join(CACHE, "icons", n + ".svg")

def nav(*items):
    return [{"id": i, "label": l, "icon": icon(ic), "selected": sel} for i, l, ic, sel in items]

def merge(a, b):
    for k, v in b.items():
        if isinstance(v, dict) and isinstance(a.get(k), dict):
            merge(a[k], v)
        else:
            a[k] = v
    return a

# ------------------------------------------------------------------ layouts
def vortex(page, title):
    pages = [("home", "Home", "house"), ("instances", "Instances", "box"), ("discover", "Discover", "compass"),
             ("skin", "Skins", "shirt"), ("accounts", "Accounts", "user")]
    return {
        "LayoutTheme": {
            "items": nav(*[(i, l, ic, i == page) for i, l, ic in pages]),
            "foot": nav(("settings", "Settings", "settings", page == "settings")),
            "rail-instances": [], "title": title, "crumb": "", "version": "1.2.0",
        },
        "Skin": {"win-h": H},
    }

LAYOUTS = {"vortex": vortex}

# ------------------------------------------------------------------ pages
def home(layout):
    return {
        "U4": {
            "route": "home",
            "home-eyebrow": "Ready to play", "home-title": "Survival 1.21", "home-meta": "Minecraft 1.21.4 · Fabric 0.16.9",
            "home-has-instance": True, "launch-label": "Play", "launch-name": "Survival 1.21",
            "launch-sub": "Minecraft 1.21.4 · Fabric", "launch-phase": "idle", "panel-kind": "idle",
            "quick-label": "Quick launch", "stats-title": "Your launcher",
            "stats": [blank("StatRow", label=l, value=v, icon=i) for l, v, i in
                      [("Instances", "7", "box"), ("Mods installed", "214", "puzzle"), ("Time played", "126 h", "clock")]],
            "inst-title": "Instances", "inst-count": "7",
            "inst-rows": [blank("CardRow", id=f"i{n}", title=t, sub=s, letter=t[0]) for n, (t, s) in enumerate(
                [("Survival 1.21", "1.21.4 · Fabric"), ("Create: Above and Beyond", "1.20.1 · Forge"), ("Vanilla", "1.21.4")])],
            "account-title": "Playing as", "account-has": True, "account-name": "Steve", "account-kind": "Microsoft", "account-letter": "S",
            "now-title": "Right now", "now-rows": [],
            "now-empty-title": "Nothing running", "now-empty-body": "Downloads and installs show here.",
        },
        "IData": {"page": ""},
    }

def cards_grid(n, cols, cw, ch=142, gap=12):
    return [(c * (cw + gap), r * (ch + gap), cw, ch) for r in range((n + cols - 1) // cols) for c in range(cols) if r * cols + c < n]

def discover(layout):
    names = [("Sodium", "Rendering optimisation", "mod"), ("Iris Shaders", "Shaders", "mod"), ("Lithium", "Game logic optimisation", "mod"),
             ("Fabric API", "Core library", "mod"), ("Xaero's Minimap", "Minimap", "mod"), ("JourneyMap", "Map", "mod"),
             ("Create", "Mechanical contraptions", "mod"), ("Mod Menu", "Config screen", "mod"), ("Cloth Config", "Library", "mod")]
    area_w = W - 224 - 48  # rail and page padding
    cols = max(1, int((area_w + 12) // (300 + 12)))
    cw = (area_w - 12 * (cols - 1)) / cols
    pos = cards_grid(len(names), cols, cw)
    cards = []
    for i, ((t, s, k), (x, y, w, h)) in enumerate(zip(names, pos)):
        cards.append(blank("U6Card", key=f"c{i}", title=t, meta=f"by Author{i}  ·  {1.2 + i}M downloads", summary=s + ". A short description of the project as the sites return it.",
                           tags=[blank("U6Tag", kind="secondary", text="Fabric"), blank("U6Tag", kind="secondary", text="1.21.4")],
                           age="3 days ago", glyph=t[0], acts=[blank("U6Act", id="install", label="Install", icon="download", kind="primary", enabled=True),
                                                              blank("U6Act", id="more", label="", icon="ellipsis", kind="ghost", enabled=True, a11y="More")],
                           x=x, y=y, w=w, h=h))
    return {
        "u6-visible": True,
        "U6Data": {
            "page": "discover", "heading": "Discover", "subheading": "Find mods, modpacks, shaders and more",
            "field-show": True, "field-label": "Search", "field-placeholder": "Search mods, modpacks, shaders...",
            "target-show": True, "target-eyebrow": "Installing to", "target-name": "Survival 1.21", "target-sub": "Minecraft 1.21.4 · Fabric",
            "state": "ready", "count-text": "2,184 results", "sort-label": "Sort: Relevance", "filters-label": "Filters",
            "cards": cards, "cards-total": (len(pos) and (pos[-1][1] + pos[-1][3])) or 0,
            "tab": "mods", "tabs": [{"id": k, "text": t, "disabled": False, "count": 0, "alert": False} for k, t in
                                   [("mods", "Mods"), ("modpacks", "Modpacks"), ("shaders", "Shaders"), ("resourcepacks", "Resource packs")]],
            "filter-rows": [], "kind-rows": [],
        },
    }

PAGES = {"home": home, "discover": discover}

def scene(layout, page):
    titles = {"home": "Home", "discover": "Discover"}
    d = LAYOUTS.get(layout, vortex)(page, titles.get(page, page.capitalize()))
    if page in PAGES:
        merge(d, PAGES[page](layout))
    return d
