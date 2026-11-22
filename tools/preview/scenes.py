"""Scene overrides: what each (layout, page) sets on top of the autofilled placeholders.
A scene is {Global: {prop: value}} (plus bare keys for AppWindow's own properties). `blank(Struct, **fields)` builds a full row.
Windowed lists (Discover cards, rows) carry their own x/y/w/h in the app (Rust lays them out): the helpers here do the same."""
import os
from gen import blank, CACHE

W, H = (int(v) for v in os.environ.get("PREVIEW_SIZE", "1100x760").split("x"))

LIST = {  # * = chrome and layout are right but some page text/data is still a placeholder (add it to scenes.py)
    "vortex": ["home", "discover", "discover-target", "discover-more", "discover-versions", "icon", "horizon", "instances", "accounts", "settings"],
    "crit": ["instances", "addons", "new", "discover", "home*", "accounts*", "settings*"],
    "leather": ["instances", "discover", "home*", "accounts*", "settings*"],
    "xmcl": ["home", "discover", "instances*", "accounts*", "settings*"],
    "prism": ["instances", "discover*", "settings*", "accounts*"],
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
    wide = area_w >= 880
    if wide:
        area_w -= 260 + 20  # the filter column and its gap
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
            "filt-title": "Filters", "filter-count": 1,
            "filt-panel": [blank("U6Filt", id="mc", kind="select", heading="MINECRAFT", value="1.21.4", on=False, enabled=True),
                           blank("U6Filt", id="loader", kind="select", heading="LOADER", value="Any loader", on=False, enabled=True),
                           blank("U6Filt", id="category", kind="select", heading="CATEGORY", value="All categories", on=False, enabled=True),
                           blank("U6Filt", id="sources", kind="select", heading="SOURCE", value="All", on=False, enabled=True),
                           blank("U6Filt", id="incompat", kind="toggle", heading="Show incompatible results", value="", on=True, enabled=True)],
            "filters": [blank("U6Act", id="mc", label="x", enabled=True)],
        },
    }

def _opt(i, label, on=False, icon="", sub=""):
    return blank("U6Act", id=i, label=label, icon=icon, kind="on" if on else "", enabled=True, a11y=sub)

def discover_target(layout):
    d = discover(layout)
    d["U6Data"].update({"pick-open": True, "pick-title": "Install to", "pick-ax": 524, "pick-ay": 248, "pick-aw": 626, "pick-ah": 60, "pick-row-h": 52,
        "pick-options": [_opt("", "No instance (browse only)"), _opt("a", "Survival 1.21", True, sub="Minecraft 1.21.4 · Fabric"),
                         _opt("b", "Create: Above and Beyond", sub="Minecraft 1.20.1 · Forge"), _opt("c", "Vanilla", sub="Minecraft 1.21.4")]})
    return d

def discover_more(layout):
    d = discover(layout)
    d["U6Data"].update({"pick-open": True, "pick-end": True, "pick-title": "More for Sodium", "pick-ax": 764, "pick-ay": 362, "pick-aw": 90, "pick-ah": 28,
        "pick-options": [_opt("versions", "Versions", icon="layers"), _opt("view_online", "View online", icon="external-link")]})
    return d

def discover_versions(layout):
    d = discover(layout)
    def v(i, title, text, note, btn, en, ch="", val=0):
        return blank("U6Block", kind="version", id=i, title=title, text=text, note=note, btn=btn, enabled=en, initial=ch, value=val)
    d["U6Data"].update({"dlg-open": True, "dlg-title": "Sodium: versions", "dlg-shape": "wide", "dlg-close-label": "Close",
        "dlg-blocks": [blank("U6Block", kind="dim", text="For Survival 1.21 (Fabric 0.16.9 · Minecraft 1.21.4)"),
            v("1", "Sodium 0.6.1 for Fabric", "Minecraft 1.21.4 · fabric · Nov 20, 2026", "Fits this instance · Hash-checked on install", "Install", True),
            v("2", "Sodium 0.6.0-beta.2", "Minecraft 1.21.4 · fabric · Nov 3, 2026", "Fits this instance · Hash-checked on install", "Install", True, "Beta", 1),
            v("3", "Sodium 0.5.11", "Minecraft 1.21.1 · fabric · Oct 10, 2026", "Not listed for Survival 1.21 (Fabric 0.16.9 · Minecraft 1.21.4)", "Install", False),
            v("4", "Sodium 0.4.0-alpha", "Minecraft 1.20 · fabric, quilt · Jun 1, 2026", "Not listed for Survival 1.21 (Fabric 0.16.9 · Minecraft 1.21.4)", "Install", False, "Alpha", 2)],
        "dlg-buttons": [blank("U6Act", id="close", label="Close", enabled=True)]})
    return d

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

FAR = "M0 72 L0 44 L60 30 L140 46 L220 28 L300 44 L380 32 L480 40 L480 72 Z"  # PSky takes SVG path commands, not colours
NEAR = "M0 72 L0 56 L90 50 L200 58 L320 48 L480 56 L480 72 Z"
SKY = [(FAR, NEAR)] * 5

def prism_instances(layout):
    cols = max(1, int((W - 8 + 5) // (100 + 5)))
    names = [t for t, _, _ in INSTS] * 2
    tiles = [blank("PTile", key=f"seed-{i}", name=n, glyph=n[0], mark=n[0], sky_far=SKY[i % 5][0], sky_near=SKY[i % 5][1], sky_lx=20 + i * 7 % 50, sky_ly=30)
             for i, n in enumerate(names)]
    rows = [blank("PRow", header="Ungrouped", has_header=True, group="", y=0, tiles=[])]
    y = 24
    for i in range(0, len(tiles), cols):
        rows.append(blank("PRow", y=y, tiles=tiles[i:i + cols])); y += 77 + 5
    return {
        "IData": {"page": "instances", "empty": False, "no-match": False, "many": True, "count": f"{len(tiles)} instances", "view-index": 0},
        "U4": {"route": "instances"},
        "Bodies": {"rows": rows, "total": y, "focus": "seed-0", "row-scope": "tiles", "empty-text": "Instances"},
        "PrismData": {"has-sel": True, "name": names[0], "glyph": "S", "sky-far": SKY[0][0], "sky-near": SKY[0][1], "sky-lx": 20, "sky-ly": 30,
                      "acts": [blank("PAct", id=i, label=l, icon=ic, arrow=a, enabled=True, gap=False) for i, l, ic, a in
                               [("launch", "Launch", "play", True), ("kill", "Kill", "square", False), ("edit", "Edit", "pencil", False),
                                ("group", "Change Group", "folder", False), ("folder", "Folder", "folder", False), ("export", "Export", "upload", True),
                                ("copy", "Copy", "copy", False), ("delete", "Delete", "trash-2", False)]],
                      "status-left": names[0], "status-right": "Total playtime: 126 h"},
    }

def crit_new(layout):
    d = instances(layout)
    d["IData"].update({"dialog-open": True, "dialog-shape": "wide", "dialog-title": "New instance",
                       "dialog-fields": [field("text", "Name", placeholder="My instance", text=""), field("choice", "Version", options=["1.21.4", "1.21.3", "1.20.1"], current=0),
                                         field("switch", "Show snapshots", on=False)],
                       "dialog-buttons": [blank("IAct", id="create", label="Create", icon="plus", enabled=True)]})
    d["CritData"] = {"on": True, "new-title": "New instance", "name-label": "Name", "client-title": "Client mode", "client-sub": "Vanilla, no mod loader",
                     "loader-label": "Loader", "loaders": ["Vanilla", "Fabric", "Quilt", "Forge", "NeoForge"], "new-loader": 1, "version-label": "Minecraft version",
                     "snapshots-label": "Show snapshots", "create-button": "Create instance", "back-label": "Back"}
    return d

XM_LABELS = {"back-label": "Back", "home-label": "Home", "store-label": "Discover", "horizon-label": "Horizon", "all-label": "All", "add-label": "Add",
             "settings-label": "Settings", "instances-label": "Instances", "search-label": "Search", "tasks-label": "Downloads", "help-label": "Help",
             "bell-label": "Notifications", "news-title": "News", "read-more": "Read more", "current-title": "Current", "edit-skin-label": "Edit skin",
             "launch-label": "Launch", "d-source": "Source", "d-sort": "Sort", "d-versions": "Versions", "d-loaders": "Loaders", "d-category": "Category",
             "d-trending": "Trending", "d-latest": "Latest", "d-browse": "Browse", "d-more": "More", "d-less": "Less", "more-tabs": ["Instances", "Servers", "Right now", "Stats", "Horizon"]}

def xmcl_home(layout):
    d = home(layout)
    d["XM"] = {**XM_LABELS, "sel": "home", "insts": [blank("XInst", id=f"i{i}", name=t, initials=t[:2].upper(), mc="1.21.4", loader="Fabric", selected=i == 0) for i, (t, _, _) in enumerate(INSTS[:4])]}
    d["U4"].update({"route": "home", "log-title": "Changelog", "log-version": "v1.2.0", "log-date": "2026-11-22", "stats-title": "Stats", "servers-title": "Servers",
                    "hz-title": "Horizon", "hz-sub": "Native Minecraft in Rust", "community-title": "Community"})
    return d

def xmcl_discover(layout):
    d = discover(layout)
    c = d["U6Data"]["cards"]
    d["U6Data"].update({"xd-on": True, "xd-source": "modrinth", "xd-cats": [blank("U6Act", id=k, label=k.title(), kind="ghost", enabled=True) for k in ["adventure", "tech", "magic", "vanilla+"]],
                        "xd-trend": [dict(x, x=0, y=0, w=0, h=0) for x in c[:5]], "xd-latest": [dict(x, x=0, y=0, w=0, h=0) for x in c[4:9]]})
    d["XM"] = {**XM_LABELS, "sel": "store"}
    return d

def icon_dialog(layout):
    d = instances(layout)
    names = ["Cube", "Shirt", "Cloth", "Scroll", "Flame", "Hammer", "Circle", "Triangle", "Star", "Hexagon", "Diamond", "Heart", "Cat", "Ghost", "Bolt", "Gem",
             "Workbench", "Enchanting desk", "Chest", "Furnace", "Grass block"]
    sprites = ["box", "shirt", "layers", "scroll-text", "flame", "hammer", "circle", "triangle", "star", "hexagon", "diamond", "heart", "cat", "ghost", "zap", "gem"]
    f = blank("IField", key="icon", kind="radio", label="Icons", enabled=True, current=0, options=names,
              icons=sprites + [""] * 5, keys=[""] * 16 + ["workbench", "enchanting", "chest", "furnace", "grass"])
    d.setdefault("IData", {}).update({"dialog-open": True, "dialog-title": "Change icon", "dialog-shape": "modal", "dialog-fields": [f],
        "dialog-buttons": [blank("IAct", id="cancel", label="Cancel", enabled=True)], "dialog-close-label": "Close"})
    return d

def horizon(layout):
    badges = [blank("U6Tag", kind=k, text=t) for k, t in [("done", "Player"), ("done", "Install"), ("done", "Prepare"), ("now", "Play")]]
    row = blank("U6Row", id="track", kind="track", card=1, badges=badges, x=0, y=0, w=W - 224 - 48, h=44)
    return {"u6-visible": True, "U6Data": {"page": "horizon", "heading": "Horizon", "subheading": "Native Minecraft in Rust", "state": "ready",
                                           "rows": [row], "rows-total": 44}}

PAGES = {"xmcl_home": xmcl_home, "xmcl_discover": xmcl_discover, "crit_new": crit_new, "prism_instances": prism_instances, "addons": addons_dialog, "settings": settings, "home": home, "discover": discover, "instances": instances, "accounts": accounts, "discover-target": discover_target, "discover-more": discover_more, "discover-versions": discover_versions, "icon": icon_dialog, "horizon": horizon}

# Theme colours by name (PREVIEW_THEME / the 4th argument). The default (dark) is the Slint default, nothing is set.
THEMES = {
    "light": dict(bg="#f4f6f8", surface_1="#ffffff", surface_2="#eef1f4", surface_3="#e2e6ea", border="#d3d9df", text_1="#131c24", text_2="#3d4852",
                  text_3="#5f6b76", accent="#d98a0b", on_accent="#ffffff", accent_text="#8f5400", rule="#d3d9df", focus="#b87408"),
    "prism": dict(bg="#242424", surface_1="#323232", surface_2="#3b3b3b", surface_3="#474747", border="#575757", text_1="#ffffff", text_2="#cfcfcf",
                  text_3="#9a9a9a", accent="#2773a3", on_accent="#ffffff", accent_text="#4aa3e8", rule="#414141", focus="#4aa3e8"),
}

def theme_overrides(name):
    t = THEMES.get(name)
    if not t:
        return {}
    th = {k.replace("_", "-"): v for k, v in t.items() if k != "rule"}
    lt = {k.replace("_", "-"): v for k, v in t.items() if k in ("bg", "surface_1", "surface_3", "border", "text_1", "text_2", "text_3", "accent", "accent_text")}
    lt["rail-fill"] = lt["bar-fill"] = t["surface_1"] if name == "prism" else t["surface_1"]
    return {"Theme": th, "LayoutTheme": lt, "Skin": {"rule": t["rule"]}}

def scene(layout, page):
    titles = {"home": "Home", "discover": "Discover", "instances": "Instances", "accounts": "Accounts", "settings": "Settings", "discover-target": "Discover", "discover-more": "Discover", "discover-versions": "Discover", "icon": "Instances", "horizon": "Horizon"}
    d = LAYOUTS.get(layout, vortex)(page, titles.get(page, page.capitalize()))
    fn = PAGES.get(layout + "_" + page) or PAGES.get(page)
    if fn:
        merge(d, fn(layout))
    merge(d, theme_overrides(os.environ.get("PREVIEW_THEME", "dark")))
    return d
