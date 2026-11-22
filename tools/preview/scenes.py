"""Scene overrides: what each (layout, page) sets on top of the autofilled placeholders.
A scene is {Global: {prop: value}} (plus bare keys for AppWindow's own properties). `blank(Struct, **fields)` builds a full row.
Windowed lists (Discover cards, rows) carry their own x/y/w/h in the app (Rust lays them out): the helpers here do the same."""
import os
from gen import blank, CACHE

W, H = (int(v) for v in os.environ.get("PREVIEW_SIZE", "1100x760").split("x"))

LIST = {
    "crit": ["home", "instances", "addons", "new"],
    "vortex": ["home", "discover", "instances", "accounts", "settings"],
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

def _chrome(layout, page, title, items, foot, **lt):
    d = {"LayoutTheme": {"layout": layout, "items": nav(*[(i, l, ic, sel) for i, l, ic, sel in items(page)]),
                         "foot": nav(*[(i, l, ic, sel) for i, l, ic, sel in foot(page)]), "rail-instances": [], "title": title, "crumb": "", "version": "1.2.0", **lt},
         "Skin": {"win-h": H}}
    return d

CRIT_PAGES = {"home": "home", "instances": "instances", "instance": "instances", "discover": "addons", "skin": "skins", "servers": "servers",
              "horizon": "horizon", "accounts": "accounts", "settings": "settings"}

def crit_rail(page):
    cur = CRIT_PAGES.get(page, page)
    top = [("home", "Home", "house"), ("instances", "Instances", "box"), ("addons", "Addons", "puzzle"), ("skins", "Skins", "shirt"),
           ("servers", "Servers", "server"), ("horizon", "Horizon", "zap")]
    return [(i, l, ic, i == cur) for i, l, ic in top], [("accounts", "Accounts", "user", cur == "accounts"), ("settings", "Settings", "settings", cur == "settings")]

def crit(page, title):
    t, f = crit_rail(page)
    d = _chrome("critlayout", page, title, lambda p: t, lambda p: f, **{"rail": True, "rail-w": 80, "top-h": 62, "item-h": 46, "labels": False,
                "bar-full": False, "brand-in-rail": True, "brand-in-bar": False, "title-in-bar": True, "brand-name": "VortexMC"})
    merge(d["Skin"], {"look": "critlayout", "page-pad": 28, "col-max": 980, "centred": True, "card-r": 14, "btn-r": 10, "crit": True, "rule": "#2a3840"})
    d["CritData"] = {"on": True, "behind": ""}
    return d

def leather(page, title):
    cur = {"home": "home", "instances": "instances", "instance": "instances", "discover": "addons", "servers": "servers", "horizon": "servers", "skin": "skins"}.get(page, page)
    top = [("home", "Play", "play"), ("instances", "Instances", "layers"), ("addons", "Addons", "sliders-vertical"), ("servers", "Servers", "users"), ("skins", "Skins", "shirt")]
    d = _chrome("leatherlayout", page, title, lambda p: [(i, l, ic, i == cur) for i, l, ic in top], lambda p: [("settings", "Settings", "settings", cur == "settings")],
                **{"rail": True, "rail-w": 208, "top-h": 48, "item-h": 46, "labels": True, "bar-full": True, "brand-in-rail": False, "brand-in-bar": True, "title-in-bar": False})
    merge(d["Skin"], {"look": "leatherlayout", "page-pad": 28, "col-max": 980, "centred": True, "card-r": 14, "btn-r": 8, "crit": True, "leather": True})
    d["CritData"] = {"on": False}
    return d

def xmcl(page, title):
    cur = {"home": "home", "instances": "instances", "instance": "instances", "discover": "discover", "skin": "skins", "settings": "settings"}.get(page, page)
    top = [("home", "Home", "house"), ("instances", "Instances", "box"), ("discover", "Discover", "compass"), ("skins", "Skins", "shirt")]
    d = _chrome("xmcllayout", page, title, lambda p: [(i, l, ic, i == cur) for i, l, ic in top], lambda p: [("settings", "Settings", "settings", cur == "settings")],
                **{"rail": True, "rail-w": 80, "top-h": 30, "item-h": 48, "labels": False, "bar-full": False, "brand-in-rail": False, "brand-in-bar": False, "title-in-bar": False})
    merge(d["Skin"], {"look": "xmcllayout", "card-r": 16, "btn-r": 12, "xmcl": True})
    return d

def prism(page, title):
    d = _chrome("prismlayout", page, title, lambda p: [], lambda p: [],
                **{"rail": False, "rail-w": 0, "top-h": 38, "status-h": 52, "item-h": 30, "labels": True, "bar-full": True, "title-in-bar": False})
    merge(d["Skin"], {"look": "prismlayout", "page-pad": 12, "card-r": 4, "btn-r": 4, "prism": True, "tile-w": 100, "tile-h": 77, "tile-gap": 5, "group-h": 24, "side-w": 150, "row-h": 32})
    d["Theme"] = {"radius": 0, "radius-sm": 0, "radius-lg": 0}
    d["Bodies"] = {"bar-items": [blank("BItem", id=i, label=l, icon=ic, menu=m) for i, l, ic, m in
                                 [("add", "Add Instance", "plus", False), ("folders", "Folders", "folder", True), ("settings", "Settings", "settings", False),
                                  ("help", "Help", "circle-help", True), ("update", "Update", "download", False), ("vortex", "VortexMC", "layers", True)]],
                   "news-line": "News: VortexMC 1.2.0 released"}
    return d

LAYOUTS = {"vortex": vortex, "crit": crit, "leather": leather, "xmcl": xmcl, "prism": prism}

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

INSTS = [("Survival 1.21", "Minecraft 1.21.4 \u00b7 Fabric", "ready"), ("Create: Above and Beyond", "Minecraft 1.20.1 \u00b7 Forge", "ready"),
         ("Vanilla", "Minecraft 1.21.4", "ready"), ("All the Mods 9", "Minecraft 1.20.1 \u00b7 NeoForge", "ready"),
         ("Horizon Nightly", "Minecraft 1.21.5 \u00b7 Fabric", "running"), ("Skyblock", "Minecraft 1.19.2 \u00b7 Quilt", "ready"),
         ("Hardcore", "Minecraft 1.21.4", "ready")]

def inst_card(i, t, sub, st):
    return blank("ICard", key=f"seed-{i}", name=t, sub=sub, mark=t[0], status_kind="ok" if st == "ready" else "info",
                 status_label="Ready" if st == "ready" else "Running", meta="3 mods \u00b7 2 worlds", played="Played 2 days ago",
                 play_label="Play" if st == "ready" else "Stop", play_icon="play" if st == "ready" else "square", play_primary=st == "ready",
                 play_enabled=True, glyph=t[0], crit_sub=sub, crit_meta="Played 2 days ago", ver=sub, cur=i == 0)

def instances(layout):
    rail = {"vortex": 224, "crit": 80, "leather": 208, "xmcl": 80}.get(layout, 0)
    area = W - rail - 48
    if layout in ("crit", "leather"):
        area = min(area, 980 - 0)
    gap = 16 if layout == "vortex" else 15
    cols = max(1, int((area + gap) // (250 + gap)))
    cw = (area - gap * (cols - 1)) / cols
    cards = [inst_card(i, *x) for i, x in enumerate(INSTS)]
    rows = [{"cards": cards[i:i + cols]} for i in range(0, len(cards), cols)]
    return {
        "IData": {
            "page": "instances", "count": f"{len(cards)} instances", "many": True, "empty": False, "no-match": False,
            "sort-options": ["Last played", "Name", "Minecraft version"], "sort-index": 0, "view-options": ["Grid", "List"], "view-index": 0,
            "search-label": "Search instances", "import-label": "Import", "new-label": "New instance", "filter-label": "Filter",
            "chips": [blank("IFilter", id=k, label=l, on=k == "all") for k, l in [("all", "All"), ("fabric", "Fabric"), ("forge", "Forge"), ("vanilla", "Vanilla")]],
            "chips-visible": True, "card-rows": rows, "card-width": cw, "card-height": 176,
        },
        "U4": {"route": "instances"},
    }

def accounts(layout):
    marks = lambda *k: [blank("MarkRow", label=l, kind=kd, dot=False) for l, kd in k]
    return {
        "U4": {
            "route": "accounts", "page-title": "Accounts", "has-plate": True,
            "plate": blank("AcctRow", id="a1", name="Steve", kind="microsoft", letter="S", marks=marks(("Microsoft", "info"), ("Active", "ok"))),
            "others-title": "Other accounts", "others": [blank("AcctRow", id="a2", name="Alex_Offline", kind="offline", letter="A", marks=marks(("Offline", "secondary")))],
            "ms-kind": "ready", "ms-title": "Microsoft", "ms-body": "Sign in with your Minecraft account to play online and use your skin.", "ms-button": "Sign in with Microsoft", "ms-primary": True,
            "ely-title": "Ely.by", "ely-body": "Use an Ely.by account.", "ely-button": "Sign in with Ely.by",
            "offline-title": "Offline", "offline-body": "Play without signing in.", "offline-label": "Player name", "offline-add": "Add offline account",
            "t-playing-as": "Playing as", "t-skin": "Skin", "t-sign-out": "Sign out", "t-remove": "Remove", "t-use": "Use",
        },
        "IData": {"page": ""},
    }

def field(kind, label, **kw):
    return blank("IField", key=label.lower().replace(" ", "_"), kind=kind, label=label, enabled=True, **kw)

SETTINGS_NAV = [("appearance", "Appearance", "palette", "Look"), ("layout", "Layout", "layout-grid", "Look"), ("home", "Home", "house", "Look"),
                ("launcher", "Launcher", "rocket", "Game"), ("java", "Java", "coffee", "Game"), ("downloads", "Downloads", "download", "Game"),
                ("storage", "Storage", "hard-drive", "System"), ("security", "Security", "shield-check", "System"), ("about", "About", "info", "System")]

def settings(layout, section="launcher"):
    nav = [blank("SNav", id=i, label=l, icon=ic, group=g, on=i == section) for i, l, ic, g in SETTINGS_NAV]
    return {
        "IData": {"page": "settings"},
        "U4": {"route": "settings"},
        "SData": {
            "title": "Launcher", "hint": "How the game starts and what the launcher does while it runs.", "nav": nav, "has-search": True,
            "search-label": "Search settings", "menu-title": "Global settings",
            "groups": [
                blank("IGroup", title="Game window", fields=[
                    field("switch", "Start fullscreen", hint="Open the game covering the whole screen.", on=False),
                    field("number", "Window width", value=1280, hint="In pixels."),
                    field("switch", "Close the launcher when the game starts", on=True),
                ]),
                blank("IGroup", title="Memory", fields=[
                    field("slider", "Memory for the game", value=0.4, hint="4 GB of 16 GB"),
                    field("choice", "Garbage collector", options=["Automatic", "G1", "ZGC"], current=0),
                    field("button", "Check Java installs", icon="refresh-cw"),
                ]),
            ],
        },
    }

def _mod_rows(n=8):
    mods = ["Sodium", "Iris Shaders", "Lithium", "Fabric API", "Mod Menu", "Cloth Config", "Create", "JourneyMap"]
    return [blank("IRow", key=f"m{i}", title=m, sub=f"{m.lower().replace(' ', '-')}-1.{i}.0.jar", extra=f"1.{i}.0", toggle=1, pick=-1, signal=-1, progress=-1,
                  acts=[blank("IAct", id="page", icon="external-link", label="Open page", enabled=True), blank("IAct", id="version", icon="refresh-cw", label="Change version", enabled=True)],
                  y=i * 66, h=66) for i, m in enumerate(mods[:n])]

def addons_dialog(layout):
    d = instances(layout)
    d["IData"].update({"page": "instance", "tab": "mods", "name": "Survival 1.21", "subtitle": "Minecraft 1.21.4 \u00b7 Fabric 0.16.9",
                       "mods-title": "Mods", "mods-sub": "8 mods", "mod-rows": _mod_rows(), "mod-total": 8 * 66})
    d["Skin"] = {"modal": True, "modal-wide": True, "modal-w": W - 48, "modal-h": H - 48, "modal-close-label": "Close"}
    d["LeatherData"] = {"addons-view": True, "addons-suffix": "View addons", "filter-label": "Filter", "packs-label": "Resource packs", "shaders-label": "Shaders", "close-label": "Close"}
    d["CritData"] = {"behind": "instances"}
    return d

def addons_page(layout):
    d = discover(layout)
    return d

PAGES = {"addons": addons_dialog, "settings": settings, "home": home, "discover": discover, "instances": instances, "accounts": accounts}

def scene(layout, page):
    titles = {"home": "Home", "discover": "Discover", "instances": "Instances", "accounts": "Accounts", "settings": "Settings"}
    d = LAYOUTS.get(layout, vortex)(page, titles.get(page, page.capitalize()))
    if page in PAGES:
        merge(d, PAGES[page](layout))
    return d
