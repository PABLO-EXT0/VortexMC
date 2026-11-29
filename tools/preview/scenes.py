"""Scene overrides: what each (layout, page) sets on top of the autofilled placeholders.
A scene is {Global: {prop: value}} (plus bare keys for AppWindow's own properties). `blank(Struct, **fields)` builds a full row.
Windowed lists (Discover cards, rows) carry their own x/y/w/h in the app (Rust lays them out): the helpers here do the same."""
import os
import sys
from gen import blank, CACHE, ROOT
sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "mockups"))

W, H = (int(v) for v in os.environ.get("PREVIEW_SIZE", "1100x760").split("x"))

LIST = {  # * = chrome and layout are right but some page text/data is still a placeholder (add it to scenes.py)
    "vortex": ["horizon-unreachable", "home", "discover", "discover-target", "discover-more", "discover-versions", "discover-filters", "discover-horizon", "discover-horizon-unavailable", "discover-install-to",
               "discover-refused", "discover-refused-loader", "discover-horizon-alert", "instances", "instances-empty", "pack-review", "instances_list", "accounts", "skin", "settings", "settings-layout", "settings-security", "accounts-ms", "accounts-ely", "confirm", "u6trust", "horizon", "horizon_server", "horizon_mods", "icon"] + ["instance-" + p for p in "overview mods horizon horizon-empty resourcepacks shaderpacks datapacks datapacks-empty worlds screenshots servers console health settings appearance icon".split()],
    "crit": ["u6dialog", "u6trust", "instances", "addons", "new", "discover", "horizon", "horizon_rows", "horizon_server", "horizon_mods", "icon", "home*", "accounts*", "settings*"],
    "leather": ["u6dialog", "instances", "addons", "discover", "horizon", "horizon_rows", "horizon_server", "horizon_mods", "icon", "home*", "accounts*", "settings*"],
    "xmcl": ["home", "discover", "horizon", "horizon_server", "horizon_mods", "icon", "instances*", "accounts*", "settings*"],
    "prism": ["u6dialog", "instances", "horizon", "horizon_server", "horizon_mods", "icon", "discover*", "settings*", "accounts*"],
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
             ("horizon", "Horizon", "zap"), ("skin", "Skin", "shirt"), ("accounts", "Accounts", "user")]
    return {
        "LayoutTheme": {
            "layout": "vortex", "rail": False, "rail-w": 0, "top-h": 64, "labels": True, "bar-full": False, "brand-in-rail": False,
            "brand-in-bar": True, "title-in-bar": False, "brand-name": "VortexMC", "brand-mark": os.path.join(ROOT, "vortexmc", "ui", "assets", "mark.svg"), "search-hint": "Search", "chip-name": "Steve", "chip-initial": "S",
            "items": nav(*[(i, l, ic, i == page) for i, l, ic in pages]),
            "foot": nav(("settings", "Settings", "settings", page == "settings")),
            "rail-instances": [], "title": title, "crumb": "",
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

def vortex_home():
    """The VortexMC mosaic. The app bakes the tile pictures in Rust (src/home_art.rs); here Pillow does the same at the
    mosaic's sizes (ui/pages_u4.slint HomePage) so the shot looks like the app."""
    import art
    out = os.path.join(CACHE, "home")
    os.makedirs(out, exist_ok=True)
    cw = min(W - 48, 1500)
    mh = max(600, min(H - 64 - 24, 940))
    right = max(cw * 0.357, 300)
    top = mh * 0.636
    def bake(name, kind, w, h, start, bottom, top_a=0.0):
        p = os.path.join(out, f"{name}-{w}x{h}.png")
        im = art.scrim(art.scene(kind, w, h, art.SEEDS[kind], 0.5), "y", "#0c0f15", [(0, top_a), (max(start, 0.01), top_a), (1, bottom)])
        art.rounded(im, 28).save(p)
        return p
    import figure   # the app's renderer, in the box ui/pages_u4.slint PlayerTile gives it
    side = max(96, min(right * 0.34, 190))
    accent = "#f7a830"  # the cinema themes' accent
    player = figure.home(out, side, (top - 16) * 0.5 - 24, accent)
    tiles = [blank("HomeTile", title=t, sub=s, block=k) for t, s, k in
             [("Create: Above and Beyond", "Yesterday", "furnace"), ("All the Mods 9", "3 days ago", "ore"),
              ("Horizon Nightly", "Running now", "lantern"), ("Skyblock", "2 weeks ago", "grass")]]
    return {"U4": {
        "home-hero-art": bake("hero", "survival", round(cw - right - 16), round(top), 0.4, 0.92),
        "home-news-art": bake("news", "hardcore", round(right), round(mh - top - 16), 0.0, 0.94, 0.55),
        "home-eyebrow": "Continue playing", "home-title": "Survival 1.21", "home-meta": "Minecraft 1.21.4 · Fabric 0.16.9 · played today",
        "greeting": "Hello, Steve", "account-kind": "Microsoft account", "skin-label": "Change skin", "switch-label": "Switch instance",
        "home-figure-on": True, "home-figure": player, "launch-label": "Launch",
        "week-title": "Played this week", "week-total": "11 h", "week-bars": [0.35, 0.6, 0.2, 0.8, 0.5, 1.0, 0.7],
        "mods-title": "Mods installed", "mods-count": "214", "mods-line": "3 updates ready", "mods-ok": True, "mods-button": "Update all",
        "recent-title": "Recent", "recent-all": "All 7", "recent": tiles,
        "news-title": "What's new in 1.2.0", "log-date": "Nov 27, 2026",
        "log-notes": [blank("NoteRow", text=t) for t in
                      ["A new native window: it starts faster and idles at about 70 MB of memory.",
                       "Every app layout and theme is carried over, with your colours and accent.",
                       "Your instances, worlds, accounts and settings are untouched.",
                       "Downloads resume after the launcher is closed, and a failed file is tried again.",
                       "Horizon instances show the state of their build and the mods they were built with.",
                       "A note that does not fit stays out of sight until you scroll, so no line is cut through."]],
        "servers-title": "Your servers", "servers-sub": "Servers you add here. Nothing is looked up until you do.",
        "servers-add": "Add server", "servers-refresh": "Refresh", "servers-empty-title": "No servers yet",
        "servers-empty-body": "Add a server you play on.",
    }}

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

def discover_vortex(layout):
    """The VortexMC layout's page (the Cinema arrangement): all kinds and loaders, full-width cards."""
    d = discover(layout)
    area_w = W - 48
    cols = max(1, int((area_w + 12) // (336 + 12)))  # snap.rs CARD_MIN_W
    cw = (area_w - 12 * (cols - 1)) / cols
    u = d["U6Data"]
    u["filters-label"] = "Filters"
    for card, (x, y, w, h) in zip(u["cards"], cards_grid(len(u["cards"]), cols, cw)):
        card.update(x=x, y=y, w=w, h=h)
    u["cards-total"] = u["cards"][-1]["y"] + u["cards"][-1]["h"]
    tab = lambda k, t: {"id": k, "text": t, "disabled": False, "count": 0, "alert": False}
    sel = lambda i, h, v: blank("U6Filt", id=i, kind="select", heading=h, value=v, on=False, enabled=True)
    u.update({"subheading": "", "tab": "mod", "target-eyebrow": "Install to", "loader-title": "Loader", "kind-pressed": "fabric", "count-text": "2,184 results", "sort-label": "Relevance",
        "tabs": [tab(*x) for x in [("mod", "Mods"), ("modpack", "Modpacks"), ("shader", "Shaders"), ("resourcepack", "Resource packs"), ("datapack", "Data packs"), ("horizon", "Horizon mods")]],
        "loaders": [tab(*x) for x in [("", "Any loader"), ("fabric", "Fabric"), ("quilt", "Quilt"), ("forge", "Forge"), ("neoforge", "NeoForge"), ("horizon", "Horizon")]],
        "filt-panel": [sel("mc", "Minecraft", "1.21.4"), sel("category", "Category", "All categories"), sel("sources", "Source", "All"),
                       blank("U6Filt", id="incompat", kind="toggle", heading="Show incompatible results", value="", on=False, enabled=True)]})
    return d

def _dialog(title, blocks, buttons, close="Close", h=0):
    d = discover_vortex("vortex")
    btn = lambda i, l, k: blank("U6Act", id=i, label=l, kind=k, enabled=True, a11y=l)
    d["U6Data"].update({"dlg-open": True, "dlg-title": title, "dlg-shape": "modal", "dlg-close-label": "Close", "dlg-content-h": h,
        "dlg-blocks": blocks, "dlg-buttons": [btn("cancel", close, "secondary")] + [btn(*b) for b in buttons]})
    return d

def discover_filters(layout):
    d = discover_vortex(layout)
    if int(os.environ.get("PREVIEW_SIZE", "1100x760").split("x")[1]) < 692:  # short window: the card behind "Filters"
        d["U6Data"]["filters-open"] = True
        return d
    d["U6Data"].update({"pick-open": True, "pick-title": "Category", "pick-ax": 330, "pick-ay": 283, "pick-aw": 296, "pick-ah": 36, "pick-row-h": 40,
        "pick-options": [_opt("", "All categories", True)] + [_opt(c, c) for c in ["Adventure", "Decoration", "Optimization", "Technology", "Utility"]]})
    return d

def discover_horizon(layout):
    d = discover_vortex(layout)
    u = d["U6Data"]
    sel = lambda i, h, v: blank("U6Filt", id=i, kind="select", heading=h, value=v, on=False, enabled=True)
    u.update({"tab": "horizon", "kind-pressed": "horizon", "target-name": "Horizon Native", "target-sub": "Horizon 26.3", "count-text": "9 results",
              "sort-label": "Most downloaded", "filt-panel": [sel("hz_kind", "Content type", "All"), sel("category", "Category", "All categories")]})
    for n, c in enumerate(u["cards"]):
        c["tags"] = [blank("U6Tag", kind="", text="Official"), blank("U6Tag", kind="", text="Signed"), blank("U6Tag", kind="", text="2.0.%d" % n)]
    return d

def discover_horizon_unavailable(layout):
    d = discover_horizon(layout)
    d["U6Data"].update({"state": "error", "cards": [], "cards-total": 0, "count-text": "", "state-icon": "wifi-off", "state-title": "Horizon's mod list is not available",
        "state-body": "VortexMC could not get the list and has no saved copy. Installed mods keep working. To add a mod file you downloaded, open your Horizon instance and choose Add mods, then Add file. (Could not reach horizon-rust.github.io: server replied 404)",
        "state-retry": "Try again"})
    return d

def discover_install_to(layout):
    row = lambda i, t, h, en=True: blank("U6Block", kind="link", id=i, title=t, text=h, enabled=en)
    return _dialog("Add to which instance?", [blank("U6Block", kind="dim", text="Sodium"), row("a", "Survival 1.21", "Minecraft 1.21.4 \u00b7 Fabric"),
        row("b", "Skyblock", "Minecraft 1.19.2 \u00b7 Quilt \u00b7 Not for this version"),
        row("c", "Create: Above and Beyond", "Minecraft 1.20.1 \u00b7 Forge \u00b7 This is made for another mod loader. Create: Above and Beyond runs Forge.", False),
        row("d", "Horizon Native", "Horizon 26.3 \u00b7 Horizon Native is a Horizon instance. It only takes Horizon content.", False)], [], h=360)

def discover_refused(layout):
    return _dialog("Cannot add Sodium", [blank("U6Block", kind="banner-warning", text="Not listed for Skyblock (Minecraft 1.19.2 \u00b7 Quilt). It may not load.")],
                   [("confirm", "Add anyway", "danger")], close="Cancel")

def discover_refused_loader(layout):
    return _dialog("Cannot add Lumen HUD", [blank("U6Block", kind="banner-danger", text="Survival 1.21 is not a Horizon instance. Horizon mods only go into Horizon instances."),
                   blank("U6Block", kind="dim", text="To add it, choose an instance that fits under \u201cInstall to\u201d.")], [], h=110)

def discover_horizon_alert(layout):
    return _dialog("Lumen HUD added", [blank("U6Block", kind="text", text="To use it, go to Instances \u2192 Horizon Native \u2192 Content, then Rebuild. VortexMC never rebuilds on its own.")],
                   [("open_instance", "Open instance", "primary")])

def _opt(i, label, on=False, icon="", sub=""):
    return blank("U6Act", id=i, label=label, icon=icon, kind="on" if on else "", enabled=True, a11y=sub)

def discover_target(layout):
    d = discover_vortex(layout) if layout == "vortex" else discover(layout)
    d["U6Data"].update({"pick-open": True, "pick-title": "Install to", "pick-ax": 524, "pick-ay": 248, "pick-aw": 626, "pick-ah": 60, "pick-row-h": 52,
        "pick-options": [_opt("", "No instance (browse only)"), _opt("a", "Survival 1.21", True, sub="Minecraft 1.21.4 · Fabric"),
                         _opt("b", "Create: Above and Beyond", sub="Minecraft 1.20.1 · Forge"), _opt("c", "Vanilla", sub="Minecraft 1.21.4")]})
    return d

def discover_more(layout):
    d = discover_vortex(layout)
    d["U6Data"].update({"pick-open": True, "pick-end": True, "pick-title": "More for Sodium", "pick-ax": 764, "pick-ay": 362, "pick-aw": 90, "pick-ah": 28,
        "pick-options": [_opt("versions", "Versions", icon="layers"), _opt("view_online", "View online", icon="external-link")]})
    return d

def u6_trust(layout):
    """The Horizon 'Build these mods?' dialog: a long list, the required tick pinned above the buttons."""
    d = instances(layout)
    blocks = [blank("U6Block", kind="banner-warning", title="Unsigned", text="These mods are not signed.")]
    for i in range(9):
        blocks += [blank("U6Block", kind="text", text="mod%d 1.0.0 · Unsigned" % i), blank("U6Block", kind="dim", text="Added from a file on this computer"),
                   blank("U6Block", kind="mono", text="1e5d1c75d05230172820b5bc016d7d3ac792adf473de7dbfb84394d8b795a633")]
    blocks.append(blank("U6Block", kind="check", id="accept", title="I trust these mods and want to build them", enabled=True))
    merge(d, {"U6Data": {"dlg-open": True, "dlg-title": "Build these mods?", "dlg-content-h": 1400, "dlg-shape": "modal", "dlg-close-label": "Close",
                         "dlg-blocks": blocks,
                         "dlg-buttons": [blank("U6Act", id="cancel", label="Cancel", kind="secondary", enabled=True), blank("U6Act", id="confirm", label="I trust these mods: build", kind="danger", enabled=False)]}})
    return d

def discover_versions(layout):
    d = discover_vortex(layout)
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
    rail = {"vortex": 0, "crit": 80, "leather": 208, "xmcl": 80}.get(layout, 0)
    area = W - rail - 48
    if layout == "vortex":
        area = min(W, 1100) - 48  # pages_u5/instances.rs
    if layout in ("crit", "leather"):
        area = min(area, 980 - 0)
    if layout == "vortex":
        return vortex_instances()
    gap = 15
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

def vortex_instances(view=0):
    """pages_u5/instances.rs for the VortexMC layout: wider cards with the loader's picture and the instance's icon."""
    import art
    out = os.path.join(CACHE, "home")
    os.makedirs(out, exist_ok=True)
    avail = min(W, 1100) - 48
    cols = 1 if view else max(1, int((avail + 16) // (300 + 16)))
    cw = int((avail - 16 * (cols - 1)) / cols)
    looks = [("fabric", "grass"), ("forge", "furnace"), ("vanilla", "chest"), ("neoforge", "ore"), ("horizon", "lantern"), ("quilt", "stone"), ("vanilla", "anvil")]
    cards = [inst_card(i, *x) for i, x in enumerate(INSTS)]
    for i, (c, (loader, block)) in enumerate(zip(cards, looks)):
        pic = os.path.join(out, f"card-{loader}-{cw}.png")
        from PIL import Image, ImageOps  # the app's own pictures, cropped to cover as home_art.rs does
        src = Image.open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "crates", "vx-ui", "assets", "home", loader + ".jpg"))
        art.rounded(ImageOps.fit(src.convert("RGB"), (cw, 148)), 14, (True, True, False, False)).save(pic)
        c.update({"status-id": c["status-id"] or ("running" if c["play-icon"] == "square" else "ready"), "progress": -1, "art": pic, "block": block, "ver": c["sub"], "meta": "1:05" if c["play-icon"] == "square" else "2.4 h played"})
    if len(cards) > 1:
        cards[1].update({"status-id": "issues", "status-kind": "warn", "status-label": "Needs attention"})
    return {
        "IData": {
            "page": "instances", "list-title": "Instances", "count": f"{len(cards)} instances", "many": True, "empty": False, "no-match": False,
            "sort-options": ["Last played", "Name", "Minecraft version"], "sort-index": 0, "view-options": ["Grid", "List"], "view-index": view,
            "search-label": "Search instances", "import-label": "Import", "new-label": "New instance", "filter-label": "Filter", "more-label": "More actions",
            "chips": [blank("IFilter", id=k, label=l, on=k == "all") for k, l in [("all", "All"), ("running", "Running"), ("fabric", "Fabric"), ("forge", "Forge"), ("vanilla", "Vanilla")]],
            "chips-visible": True, "card-rows": [{"cards": cards[i:i + cols]} for i in range(0, len(cards), cols)], "card-width": cw, "card-height": 68 if view else 224,
        },
        "U4": {"route": "instances"},
    }

def instances_list(layout):
    return vortex_instances(1)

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

def vortex_settings(section="launcher"):
    """Settings as u7/sections.rs and u7/settings.rs build it for the VortexMC layout."""
    groups = [("Look", [("appearance", "Appearance", "palette"), ("layout", "Interface", "layout-grid"), ("home", "Home", "house"), ("motion", "Motion & accessibility", "sparkles")]),
              ("Game", [("launcher", "Launcher", "sliders-horizontal"), ("java", "Java", "cpu"), ("downloads", "Downloads", "download")]),
              ("Your data", [("storage", "Storage", "hard-drive"), ("security", "Security & privacy", "shield-check")]),
              ("VortexMC", [("updates", "Updates", "refresh-cw"), ("about", "About", "info")])]
    nav = [blank("SNav", id=i, label=l, icon=ic, group=g if n == 0 else "", on=i == section) for g, items in groups for n, (i, l, ic) in enumerate(items)]
    sw = lambda l, h="", on=True: field("switch", l, hint=h, on=on)
    if section == "launcher":
        title, hint = "Launcher", "Window behaviour and Discord."
        cards = [("Launcher", [field("choice", "Start on", hint="Last page also brings back the instance, search and filters you had open.", options=["Last page", "Home"], current=0),
                               sw("Prefetch", "Loads version and update information when you point at an instance or a result, so the page opens faster. Never downloads files."),
                               sw("Minimize while playing", "Hides the launcher when the game opens and brings it back when you quit or it crashes.", False)]),
                 ("Tray", [sw("Tray icon", "Adds an icon to the notification area with Open, Play and Quit."), sw("Keep running in the tray when closed", "The close button hides the window.", False)]),
                 ("Discord", [sw("Discord Rich Presence (Off)", "Needs a Discord application ID. The README has the steps.", False),
                              field("choice", "What it shows", hint="Never sent: your account name, server addresses or file paths.", options=["Minimal", "Instance"], current=0)])]
    else:
        title, hint = "Interface", "The layout, the tabs and the shape of the text."
        tab = lambda t, ic, hide=True: field("actions", t, icon=ic, on=True, options=["Move up", "Move down", "Hide"], icons=["chevron-up", "chevron-down", "eye"], flags=[True, True, hide], keys=["up", "down", "hide"])
        cards = [("Interface", [field("choice", "App layout", hint="Picking a layout also sets its navigation, density and colors. The app reloads.", options=["VortexMC", "Prism", "XMCL", "Crit", "Leather"], current=0),
                                sw("Drawn title bar", "Replaces the system title bar with one that matches your theme.", False)]),
                 ("Tabs", [field("note", "Drag to reorder, or use the arrows. Hidden tabs keep working by link.")] + [tab(t, ic) for t, ic in [("Home", "house"), ("Instances", "box"), ("Discover", "compass")]]),
                 ("Text and shape", [field("choice", "Density", options=["Comfortable", "Compact"], current=0), field("slider", "Corner radius", value=0.5, text="12 px")])]
    return {"IData": {"page": "settings"}, "U4": {"route": "settings"},
            "SData": {"title": title, "hint": hint, "nav": nav, "has-search": True, "search-label": "Search settings", "menu-title": "Settings",
                      "groups": [blank("IGroup", title=t, fields=f) for t, f in cards]}}

def skin_page(layout):
    import figure
    out = os.path.join(CACHE, "home")
    os.makedirs(out, exist_ok=True)
    return {"IData": {"page": ""}, "U4": {
        "route": "skin", "page-title": "Steve's skin", "skin-state": "ready", "skin-figure-on": True, "skin-figure": figure.home(out, 190, 340, "#f7a830"),
        "skin-figure-label": "Skin", "skin-heading": "Skin", "skin-arms-label": "Arms", "skin-arms": ["Classic", "Slim"], "skin-arms-current": 0,
        "skin-choose": "Choose a skin file", "skin-choose-on": True, "skin-reset": "Reset", "skin-reset-on": True, "skin-apply": "Apply", "skin-apply-on": False,
        "skin-hint": "A 64×64 or 64×32 PNG.", "lib-on": True, "lib-title": "Library", "lib-tabs": ["Skins", "Capes"], "lib-tab": 0, "lib-views": ["Catalog", "My skins"],
        "lib-controls-on": True, "lib-search-placeholder": "Search skins",
        "lib-cards": [blank("CardRow", title=f"Skin {i + 1}", sub="Library", text="Use") for i in range(8)]}}

def account_dialog(which):
    """The Accounts page with its Microsoft or Ely.by sign-in dialog open (pages/login.rs, ui_u4.rs)."""
    def scene(layout):
        d = accounts(layout)
        d["U4"].update({"dialog": which, "close-label": "Close", "cancel-label": "Cancel",
            "dialog-title": "Sign in with Microsoft" if which == "ms" else "Sign in as Steve",
            "ms-view": "code", "ms-steps": ["Open the sign-in page https://www.microsoft.com/link", "Enter this code", "Approve VortexMC with your Microsoft account"],
            "ms-code": "QBFC8ZWV", "ms-open-label": "Open sign-in page", "ms-copy-label": "Copy code", "ms-timer-text": "Expires in 14:58", "ms-timer-share": 0.95,
            "ms-status": "Waiting for you to finish in the browser...",
            "ely-intro": "Use your Ely.by username or email and password. VortexMC sends the password to Ely.by once and does not keep it.",
            "ely-user-label": "Username or email", "ely-user": "Steve", "ely-pass-label": "Password", "ely-submit": "Sign in"})
        return d
    return scene

def security(layout):
    """u7/security.rs fields in pages_u7's two columns."""
    d = vortex_settings("launcher")
    act = lambda l, h, b: field("actions", l, hint=h, options=[b], icons=[""], flags=[True], keys=["a"])
    group = lambda t, f: blank("IGroup", title=t, fields=f)
    d["SData"].update({"title": "Security & privacy", "hint": "What protects you, and what is kept.", "nav": [], "has-search": False, "groups": [],
        "groups-l": [group("Protections", [field("prot", "Downloads are hash-checked", hint="Every file is downloaded into a staging folder, compared with the hash the site published, and only then moved into place.", text="Active", placeholder="ok", icon="shield-check")])],
        "groups-r": [group("Privacy", [field("note", "VortexMC sends no telemetry and no analytics.")]),
                     group("Your data", [act("Caches", "1.2 MB of saved web answers and checks.", "Clear caches"), act("Stored sign-ins", "0 stored.", "Forget sign-ins"),
                                         act("Diagnostics", "A zip with logs and system information, with secrets and personal details hidden. You see the list before anything is written.", "Export diagnostics")])]})
    return d

def vortex_confirm(layout):
    d = instances(layout)
    merge(d, {"U6Data": {"dlg-open": True, "dlg-title": "Delete Survival 1.21?", "dlg-shape": "modal", "dlg-content-h": 200, "dlg-close-label": "Close",
        "dlg-blocks": [blank("U6Block", kind="text", text="The instance and its worlds go to the trash. You can restore them for 14 days.")],
        "dlg-buttons": [blank("U6Act", id="cancel", label="Cancel", kind="secondary", enabled=True), blank("U6Act", id="confirm", label="Delete instance", kind="danger", enabled=True)]}})
    return d

def settings(layout, section="launcher"):
    if layout == "vortex":
        return vortex_settings(section)
    # the app heads each group once (pages_u7)
    nav = [blank("SNav", id=i, label=l, icon=ic, group=g if n == 0 or SETTINGS_NAV[n - 1][3] != g else "", on=i == section) for n, (i, l, ic, g) in enumerate(SETTINGS_NAV)]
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

# ---- the one mock data set every scene draws from -------------------------------------------------------------------
MODS = [("Sodium", "Rendering"), ("Iris Shaders", "Shaders"), ("Lithium", "Game logic"), ("Fabric API", "Library"), ("Mod Menu", "Config"),
        ("Cloth Config", "Library"), ("Create", "Tech"), ("JourneyMap", "Map")]
_HUES = ["#e8a33d", "#4aa3e8", "#58b86a", "#b79bef", "#e5534b", "#4aa89a", "#c9784a", "#7a8a99"]

def mod_icon(i):
    """A mod's picture is a network/jar image in the app; here a flat tile with its initial (an SVG, so no PNG tooling)."""
    d = os.path.join(CACHE, "mock")
    os.makedirs(d, exist_ok=True)
    p = os.path.join(d, f"mod{i}.svg")
    if not os.path.exists(p):
        open(p, "w").write(f'<svg xmlns="http://www.w3.org/2000/svg" width="64" height="64"><rect width="64" height="64" rx="12" fill="{_HUES[i % 8]}"/>'
                           f'<text x="32" y="44" font-size="34" font-family="sans-serif" font-weight="700" text-anchor="middle" fill="#fff">{MODS[i % 8][0][0]}</text></svg>')
    return p

def _mod_rows(n=8):
    mods = ["Sodium", "Iris Shaders", "Lithium", "Fabric API", "Mod Menu", "Cloth Config", "Create", "JourneyMap"]
    return [blank("IRow", key=f"m{i}", title=m, pic=mod_icon(i), has_pic=True, sub=f"{m.lower().replace(' ', '-')}-1.{i}.0.jar", extra=f"1.{i}.0", toggle=1, pick=-1, signal=-1, progress=-1,
                  badges=([blank("IBadge", kind="accent", text="Update available")] if i in (1, 4) else []) + ([blank("IBadge", kind="", text="Not from Modrinth or CurseForge")] if i == 2 else []),
                  acts=([blank("IAct", id="update", icon="refresh-cw", label="Update", enabled=True)] if i in (1, 4) else []) + [blank("IAct", id="open", icon="external-link", label="Open page", enabled=True), blank("IAct", id="versions", icon="arrow-up-down", label="Change version", enabled=True)],
                  y=i * 66, h=66) for i, m in enumerate(mods[:n])]

def addons_dialog(layout):
    d = instances(layout)
    d["IData"].update({"page": "instance", "tab": "mods", "name": "Survival 1.21", "subtitle": "Minecraft 1.21.4 \u00b7 Fabric 0.16.9",
                       "mods-title": "Mods", "mods-sub": "8 mods", "mods-update-all": "Update all (2)", "mods-check": "Check for updates", "mods-check-enabled": True, "mod-rows": _mod_rows(), "mod-total": 8 * 66})
    d["Skin"] = {"modal": True, "modal-wide": True, "modal-w": W - 48, "modal-h": H - 48, "modal-close-label": "Close"}
    d["LeatherData"] = {"addons-view": True, "addons-suffix": "View addons", "filter-label": "Filter", "packs-label": "Resource packs", "shaders-label": "Shaders", "close-label": "Close", "addons-counts": ["8", "22", "7"]}
    d["CritData"] = {"behind": "instances"}
    return d

def addons_page(layout):
    d = discover(layout)
    return d

def horizon_rows(layout):
    """Horizon mods list: card rows, a picture tile (the _blank tile stands for a real icon) and the letter fallback."""
    mods = [("chop", "Minisign verified", True), ("customhud", "Registry-reviewed", False), ("freecam_plus", "Unsigned", False), ("jei", "Minisign verified", True)]
    rows, y = [blank("U6Row", id="head", kind="header", title="Native mod", card=1, x=0, y=0, w=W - 280, h=44)], 44
    for i, (n, sig, pic) in enumerate(mods):
        rows.append(blank("U6Row", id=n, kind="row", title=n, sub="Horizon registry \u00b7 51.7 kB", badges=[blank("U6Tag", kind="ok", text=sig)],
                          toggle="on", toggle_label="Turn on " + n, has_thumb=pic, letter="" if pic else n[0].upper(),
                          acts=[blank("U6Act", id="details", label="", icon="info", kind="ghost", enabled=True, a11y="Details"),
                                blank("U6Act", id="remove", label="Delete", icon="trash-2", kind="ghost", enabled=True)],
                          card=3 if i == len(mods) - 1 else 2, x=0, y=y, w=W - 280, h=64))
        y += 64
    return {"u6-visible": True, "U6Data": {"page": "horizon", "heading": "Horizon", "state": "ready", "rows": rows, "rows-total": y}}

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

def leather_servers(layout):
    d = instances(layout)
    d["U4"] = {"route": "servers", "servers-title": "Your servers", "servers-sub": "Servers you add here; nothing is sent until you join.",
               "servers-refresh": "Refresh", "servers-add": "Add server", "servers-empty-title": "No servers yet", "servers-empty-body": "Add a server you play on.",
               "servers": [blank("CardRow", id=f"s{i}", title=t, sub=sub, text=tx, state="online", letter=t[0], flag=True, level=4 - i) for i, (t, sub, tx) in enumerate(
                   [("Hypixel", "mc.hypixel.net \u00b7 1.21", "41,203 online"), ("Local test", "localhost:25565", "2 online"), ("Realm", "play.example.org", "Offline")])]}
    return d

def xmcl_discover(layout):
    d = discover(layout)
    c = d["U6Data"]["cards"]
    d["U6Data"].update({"xd-on": True, "xd-source": "modrinth", "xd-cats": [blank("U6Act", id=k, label=k.title(), kind="ghost", enabled=True) for k in ["adventure", "tech", "magic", "vanilla+"]],
                        "xd-trend": [dict(x, x=0, y=0, w=0, h=0) for x in c[:5]], "xd-latest": [dict(x, x=0, y=0, w=0, h=0) for x in c[4:9]]})
    d["XM"] = {**XM_LABELS, "sel": "store"}
    return d

# ---- U6 page rows (Horizon): a port of pages/snap.rs RowSpec::height_at + layout, so rows get their x/w/y/h like Rust gives them ----
def _lines(text, width, px):
    if not text:
        return 0
    per = max(8, int(width // (px * 0.56)))
    return sum(max(1, -(-len(l) // per)) for l in text.split("\n"))

def hrow(id="", title="", kind="row", **kw):
    r = blank("U6Row", id=id, kind=kind, title=title, card=0, progress=-1)
    r.update({k.replace("_", "-"): v for k, v in kw.items()})
    r["_col"] = kw.get("col", 0)
    return r

def badge(kind, text):
    return blank("U6Tag", kind=kind, text=text)

def act(id, label="", icon="", kind="", **kw):
    return blank("U6Act", **{"id": id, "label": label, "icon": icon, "kind": kind, "enabled": True, "progress": -1, **kw})

def card_of(rows, col=0):
    for i, r in enumerate(rows):
        r["card"] = 1 if i == 0 else 2
        r["_col"] = col
    return rows

VORTEX = True  # set by scene(): the header rule above is the VortexMC layout's
def layout_rows(rows, w):
    wide = w >= 820
    SIDE_W, GAP = 300, 12
    my = sy = 0.0
    top = None
    out = []
    for i, r in enumerate(rows):
        nxt = rows[i + 1] if i + 1 < len(rows) else None
        first, last = r["card"] == 1, r["card"] != 0 and (nxt is None or nxt["card"] != 2)
        col = r["_col"] if wide else 0
        if col == 0:
            if top is not None:
                my = max(my, sy); top = None
        elif top is None:
            top = my; sy = my
        x, cw = {1: (0, w - SIDE_W - GAP), 2: (w - SIDE_W, SIDE_W)}.get(col, (0, w))
        iw = max(80, cw - 32)
        k = r["kind"]
        if r["card"] == 0:
            h = {"header": 36, "note": 44, "tabs": 68}.get(k, 76)
        else:
            if k == "log": c = min(280, 16 * (r["mono"].count("\n") + 1) + 16)
            elif k == "header": c = 28 if r["acts"] and VORTEX else 20
            elif k == "note": c = 18 * _lines(r["title"], iw, 14)
            elif k == "track": c = 28
            else:
                acts = r["acts"]
                side = sum(len(a["label"]) * 7 + 28 + (22 if a["icon"] else 0) + 8 for a in acts)
                words = sum(1 for a in acts if a["label"])
                below = words > 1 and not r["segments"] and (not first or side > iw * 0.5)
                tw = max(80, iw - (0 if below else side) - (20 if r["tile"] else 0))
                c = (30 if r["id"] == "plate" else 26 if first else 22 if r["badges"] else 20) + 3 * sum(1 for t in ("mono", "desc", "sub") if r[t]) + 16 * _lines(r["mono"], tw, 12) + 18 * _lines(r["desc"], tw, 14) + 18 * _lines(r["sub"], tw, 14)
                if below: c += 8 + (28 + 8) - 8
                if r["progress"] >= 0: c += 14
                c = max(c, 28 if acts else 0)
            h = c + (16 if first else 12) + (16 if last else 0) + (20 if r["tile"] else 0)
        y = sy if col == 2 else my
        r.update({"x": x, "w": cw, "y": y, "h": h})
        if col == 2: sy += h + (GAP if last else 0)
        else: my += h + (GAP if last else 0)
    # the card codes the app sends (u6view.rs): 1 first, 2 middle, 3 last, 4 only
    ends = [n is None or n["card"] != 2 for n in rows[1:] + [None]]
    for r, end in zip(rows, ends):
        if r["card"]: r["card"] = (4 if end else 1) if r["card"] == 1 else (3 if end else 2)
    for r in rows: r.pop("_col", None)
    return rows, max(my, sy)

def _hz_page(layout, rows, heading="", sub="", toolbar=None, notices=None, tab=""):
    pad = 32 if layout != "prism" else 16
    rail = {"vortex": 0, "crit": 80, "leather": 208, "xmcl": 80}.get(layout, 0)
    w = W - 48 if layout == "vortex" else min(1100, W - rail - pad * 2)
    rows, total = layout_rows(rows, w)
    d = {"u6-visible": True, "U6Data": {"page": "horizon", "heading": heading, "subheading": sub, "state": "ready", "rows": rows, "rows-total": total,
                                         "toolbar": toolbar or [], "notices": notices or []}, "IData": {"page": ""}}
    return d

def hz_runtime(layout, tab="runtime"):
    steps = [("done", "Install"), ("done", "Sign in"), ("now", "Prepare"), ("todo", "Play")]
    plate = hrow("plate", "Set up Horizon", sub="A community rewrite of Minecraft: Java Edition, in Rust.",
                 acts=[act("setup", "Set up", "zap", "primary"), act("update", "Check for update", "refresh-cw", "secondary")])
    track = hrow("track", kind="track", badges=[badge(k, l) for k, l in steps])
    rows = card_of([plate, track])
    rows.append(hrow("tabs", kind="tabs", rank=tab, tabs=[blank("TabInfo", id="runtime", text="Runtime", count=0), blank("TabInfo", id="server", text="Dedicated server", count=0)]))
    if tab == "runtime":
        b = [hrow("hdr", "Installed builds", kind="header")]
        for i, (t, pre) in enumerate([("Nightly 2026-11-03", True), ("Nightly 2026-10-27", False)]):
            b.append(hrow(f"b{i}", t, sub="Horizon a1b2c3d \u00b7 Minecraft 26.3 \u00b7 launch api 4",
                          badges=([badge("accent", "Newest")] if i == 0 else []) + [badge("ok" if pre else "", "Prepared" if pre else "Not prepared")],
                          acts=[act("remove", "", "trash-2", "ghost", a11y="Remove")]))
        rows += card_of(b, col=1)
        rows.append(dict(hrow("n", "Game files come straight from Mojang; nothing is bundled.", kind="note", card=0), _col=1))
        lim = [hrow("lh", "What Horizon supports", kind="header")] + [hrow(f"l{i}", t, sub=s_) for i, (t, s_) in enumerate(
            [("Mods", "Horizon-native mods only."), ("Servers", "Online play needs a signed-in account."), ("Shaders", "Horizon shader packs.")])]
        rows += card_of(lim, col=2)
        for r in rows[-1:]: pass
    else:
        head = hrow("server-state", "Dedicated server", sub="Minecraft 26.3 \u00b7 port 25565 \u00b7 4 players max", badges=[badge("ok", "Running, 20 TPS")],
                    acts=[act("stop", "Stop", "square", "secondary"), act("restart", "Restart", "refresh-cw", "secondary"), act("refresh", "", "refresh-cw", "ghost"),
                          act("delete-server", "Delete server", "trash-2", "danger-quiet")])
        log = hrow("log", kind="log", mono="\n".join(f"[12:0{i}:1{i}] [Server thread/INFO]: " + m for i, m in enumerate(
            ["Starting minecraft server version 26.3", "Loading properties", "Preparing level \"world\"", "Done (3.214s)! For help, type \"help\""])))
        rows += card_of([head, log])
    d = _hz_page(layout, rows, "Horizon", "", [], [])
    return d

def hz_server(layout):
    return hz_runtime(layout, "server")

def hz_mods(layout):
    rows = []
    plate = hrow("channel", "Survival Horizon", sub="Horizon native \u00b7 Minecraft 26.3", badges=[badge("accent", "Nightly 2026-11-03")], acts=[act("build", "Build", "hammer", "primary")])
    prog = hrow("progress", "Preparing the game", sub="Step 3 of 4: compiling mods", progress=0.55)
    rows += card_of([plate, prog])
    mods = [hrow("hdr", "Mods", kind="header")]
    for i, (name, kind) in enumerate(MODS[:6]):
        pic = i % 3 != 1  # the others show a tinted letter (no icon in the registry) and one a shader glyph
        tint = ["#f0b040", "#5ca8f0", "#60c478", "#b48cf0", "#e86868", "#40b8a8"][i]
        mods.append(hrow(f"m{i}.hmod", name, sub=f"Registry \u00b7 Author{i} \u00b7 {4 + i} KB", **({"thumb": mod_icon(i), "has-thumb": True} if pic else {}),
                         letter=name[0], tint=tint, glyph="sun" if i == 4 else "",
                         toggle="on" if i != 2 else "off", **{"toggle-label": f"Turn on {name}"}, badges=[badge("ok", "Signed")] if i % 2 == 0 else [badge("", "Unsigned")],
                         acts=[act("details", "", "info", "ghost"), act("reveal", "", "folder", "ghost"), act("remove", "Delete", "trash-2", "ghost")]))
    rows += card_of(mods)
    d = _hz_page(layout, rows, "Survival Horizon", "Horizon", [act("add", "Add mods", "plus", "primary"), act("export", "Export as .hpack", "package", "secondary")])
    d["U6Data"]["page"] = "horizon"
    return d

def vortex_horizon(layout, tab="runtime", gone=False):
    ready = not gone
    rows = []
    tabs = [blank("TabInfo", id=i, text=t, count=0) for i, t in [("runtime", "Overview"), ("server", "Dedicated server")]]
    notices = []
    if gone:
        notices = [blank("U6Notice", kind="warning", title="Horizon's download is not available",
                         body="VortexMC could not get the current build. Builds already installed keep working. Try again later. (Could not reach api.github.com: server replied 404)")]
    if tab == "runtime":
        steps = [("done", "Microsoft account"), ("now" if gone else "done", "Install"), ("todo" if gone else "done", "Prepare"), ("todo" if gone else "now", "Play")]
        acts = [act("update", "Install Horizon", "", "primary")] if gone else [act("update", "Check for a new build", "", "secondary"), act("prepare", "Prepare again", "", "ghost")]
        plate = [hrow("plate", "Set up Horizon" if gone else "Horizon is ready", acts=acts), hrow(kind="track", badges=[badge(k, l) for k, l in steps])]
        if ready:
            plate.append(hrow(kind="note", title="The tools for Native builds are ready."))
        rows += card_of(plate)
        inst = [hrow("hdr", "Horizon instances", kind="header", acts=[act("instances", "Instances", "", "ghost")])]
        if gone:
            inst.append(hrow(kind="note", title="No Horizon instances yet. Make one on the Instances page."))
        else:
            for key, name, sub_, bs, desc, a in [
                ("a", "Horizon Native", "Native · Minecraft 26.3 · Horizon a1b2c3d · 3 mods on · 1 update", [("warn", "Needs rebuild"), ("bad", "1 problem")], "These native mods cannot build together", "content"),
                ("b", "Skyblock Rust", "Native · Minecraft 26.3 · Horizon a1b2c3d · 1 mod on", [("ok", "Up to date")], "", "open"),
                ("c", "Daily Nightly", "Nightly · Minecraft 26.3 · Nightly 2026-11-03 · Mods off on Nightly", [("ok", "Prepared"), ("warn", "2 warnings")], "Low memory · 2 Java mod files in a Horizon instance", "open")]:
                inst.append(hrow(key, name, tile=True, desc=sub_, sub=desc, letter=name[0], tint={"a": "#f0b040", "b": "#5ca8f0", "c": "#60c478"}[key], badges=[badge(k, t) for k, t in bs],
                                 acts=[act(a, "Open Content" if a == "content" else "Open", "", "secondary")]))
        rows += card_of(inst, col=1)
        b = [hrow("bh", "Installed builds", kind="header")]
        if gone:
            b.append(hrow(kind="note", title="Installs the current signed Nightly and prepares it."))
        else:
            for i, (t, pre) in enumerate([("Nightly 2026-11-03", True), ("Nightly 2026-10-27", False)]):
                b.append(hrow(f"b{i}", t, sub="Horizon a1b2c3d · Minecraft 26.3 · Launch API 4",
                              badges=([badge("accent", "Newest")] if i == 0 else []) + [badge("ok" if pre else "", "Prepared" if pre else "Not prepared")],
                              acts=[act("remove", "", "trash-2", "ghost", a11y="Remove")]))
        rows += card_of(b, col=1)
        rows.append(dict(hrow("n", "Game files come straight from Mojang; nothing is bundled.", kind="note", card=0), _col=1))
        disk = [hrow("dh", "Disk use", kind="header")] + [hrow(f"d{i}", t, sub=s_) for i, (t, s_) in enumerate(
            [("Builds, tools and server", "0 B" if gone else "6.4 GB"), ("Horizon instances", "0 B" if gone else "1.2 GB"), ("Free on this disk", "39.0 GB")])]
        rows += card_of(disk, col=2)
        lim = [hrow("lh", "What Horizon supports", kind="header")] + [hrow(f"l{i}", t, sub=s_) for i, (t, s_) in enumerate(
            [("Multiplayer", "Horizon needs a signed-in Microsoft account that owns Minecraft."), ("Java mods", "Fabric, Quilt, Forge and NeoForge mods do not run on Horizon."), ("Horizon mods", "Native and content mods go on an instance's Content tab.")])]
        rows += card_of(lim, col=2)
    else:
        head = hrow("server-state", "Dedicated server", sub="World My World · Port 25565 · /home/steve/VortexMC/horizon/server", badges=[badge("ok", "Running · 20 TPS")],
                    acts=[act("stop", "Stop", "square", "secondary"), act("restart", "Restart", "" if VORTEX else "refresh-cw", "secondary"), act("refresh", "", "refresh-cw", "ghost", a11y="Refresh"), act("delete-server", "Delete server", "trash-2", "danger-quiet")])
        log = hrow(kind="log", mono="\n".join(f"[12:0{i}:1{i}] [Server thread/INFO]: " + m for i, m in enumerate(
            ["Starting minecraft server version 26.3", "Loading properties", 'Preparing level "world"', 'Done (3.214s)! For help, type "help"'])))
        rows += card_of([head, log])
    d = _hz_page(layout, rows, "Horizon", "A community rewrite of Minecraft: Java Edition, in Rust.", [], notices)
    d["U6Data"].update({"tabs": tabs, "tab": tab})
    return d

def icon_dialog(layout):
    d = instances(layout)
    keys = ["grass", "stone", "diamond", "creeper", "chest", "furnace", "sword", "pickaxe", "heart", "star", "flame", "zap"]
    d["IData"].update({"dialog-open": True, "dialog-shape": "modal", "dialog-title": "Change icon",
                       "dialog-fields": [field("radio", "Icons", options=[k.title() for k in keys], current=2)],
                       "dialog-buttons": [blank("IAct", id="cancel", label="Cancel", enabled=True)]})
    return d

def leather_horizon(layout):
    d = hz_runtime(layout)
    rows = d["U6Data"]["rows"]
    extra = [hrow("hdr2", "Horizon mods", kind="header"), hrow("hzmods-note", "Mods and native builds of your Horizon instances.", kind="note")]
    for i, n in enumerate(["Survival Horizon", "Horizon Nightly"]):
        extra.append(hrow(f"hz{i}", n, sub="26.3", acts=[act("hzmods", "Mods and native build", "package"), act("hzbrowse", "Browse mods", "search")]))
    y = d["U6Data"]["rows-total"]
    for r in extra:
        r.pop("_col", None)
        r.update({"x": 0, "w": rows[0]["w"], "y": y, "h": {"header": 36, "note": 44}.get(r["kind"], 76)}); y += r["h"]
    d["U6Data"]["rows"] = rows + extra
    d["U6Data"]["rows-total"] = y
    return d

def instances_empty(layout):
    d = instances(layout)
    d["IData"].update({"count": "0 instances", "many": False, "empty": True, "card-rows": [], "empty-title": "No instances yet",
                       "empty-body": "Create one, pick a Minecraft version, and press Play. Game files download the first time you launch. Have a modpack file? Import it."})
    return d

def pack_review(layout):
    """The import review of a CurseForge pack with files that cannot be fetched."""
    d = instances_empty(layout)
    b = lambda kind, **kw: blank("U6Block", kind=kind, enabled=True, **kw)
    item = lambda t, **kw: b("item", title=t, text="Its author only allows downloads from the CurseForge website.", letter=t[0], tint="#5ca8f0", **kw)
    blocks = [b("kv", title=k, text=v) for k, v in [("Pack", "RLCraft 2.9.3"), ("From", "CurseForge"), ("Minecraft", "1.12.2"), ("Contacts", "api.curseforge.com, edge.forgecdn.net")]]
    blocks += [b("banner-info", title="3 mod files come inside the pack", text="They are not downloaded from Modrinth or CurseForge, so VortexMC cannot check them against a site."),
               b("banner-warning", title="2 files cannot be installed automatically", text="They are left out. Download them yourself from their pages if the pack needs them."),
               item("Scape and Run: Parasites", icon=os.path.join(ROOT, "packaging", "icons", "vortexmc.png"), has_icon=True), item("Realistic Terrain Generation"),
               b("heading", text="Launch arguments"), b("dim", text="It does not change how the game starts."), b("input", id="name", title="Instance name", initial="RLCraft"),
               b("check", id="ok_skipped", title="Install without the 2 files listed above", checked=True)]
    merge(d, {"U6Data": {"dlg-open": True, "dlg-title": "Install RLCraft", "dlg-shape": "wide", "dlg-close-label": "Close", "dlg-content-h": 900, "dlg-blocks": blocks,
                         "dlg-buttons": [blank("U6Act", id="cancel", label="Cancel", enabled=True), blank("U6Act", id="confirm", label="Install", kind="primary", enabled=True)]}})
    return d

def u6_dialog(layout):
    """A U6 form (the Import wizard) over the Instances page: it must draw on the window layer in every layout."""
    d = instances(layout)
    merge(d, {"U6Data": {"dlg-open": True, "dlg-title": "Import", "dlg-shape": "form", "dlg-close-label": "Cancel",
                         "dlg-blocks": [blank("U6Block", kind="text", text="Pick a launcher to import instances from.")],
                         "dlg-buttons": [blank("U6Act", id="cancel", label="Cancel", kind="secondary", enabled=True)]}})
    return d

# ------------------------------------------------------------------ the VortexMC instance page (stage 3)
INST_TABS = [("overview", "Overview", ["overview"]), ("mods", "Content", ["mods", "resourcepacks", "shaderpacks", "datapacks"]),
             ("worlds", "Saves", ["worlds", "screenshots", "servers"]), ("console", "Diagnostics", ["console", "health"]), ("settings", "Settings", ["settings", "appearance"])]
TAB_NAMES = {"overview": "Overview", "mods": "Mods", "resourcepacks": "Resource packs", "shaderpacks": "Shaders", "datapacks": "Data packs", "worlds": "Worlds",
             "screenshots": "Screenshots", "servers": "Servers", "console": "Console", "health": "Health", "settings": "Settings", "appearance": "Appearance"}

def _tab(i, t, count=-1, alert=False):
    return blank("TabInfo", id=i, text=t, count=count, alert=alert)

def _iact(i, label="", icon="", en=True, danger=False):
    return blank("IAct", id=i, label=label, icon=icon, enabled=en, danger=danger)

def _row(key, title, sub="", icon="", acts=(), badges=(), h=64, **kw):
    kw = {"toggle": -1, "pick": -1, "signal": -1, "progress": -1, **kw}
    return blank("IRow", key=key, title=title, sub=sub, icon=icon, acts=list(acts), badges=[blank("IBadge", kind=k, text=t) for k, t in badges], h=h, **kw)

def _field(kind, label, **kw):
    return blank("IField", key=label.lower(), kind=kind, label=label, enabled=True, **kw)

def inst_page(tab, horizon=False):
    import art
    out = os.path.join(CACHE, "home")
    os.makedirs(out, exist_ok=True)
    scene_ = "horizon" if horizon else "survival"
    bw, bh = W - 48, 88 if H - 64 < 560 else 112 if H - 64 < 620 else 148
    banner = os.path.join(out, f"inst-{scene_}-{bw}x{bh}.png")
    art.rounded(art.scrim(art.scene(scene_, bw, bh, art.SEEDS[scene_], 0.62), "y", "#0c0f15", [(0, 0.55), (0.01, 0.55), (1, 0.94)]), 14).save(banner)
    group = next(g for g in INST_TABS if tab in g[2])
    ids = [t for t in group[2] if not (horizon and t in ("datapacks", "servers"))]
    counts = {"mods": 5 if horizon else 8, "resourcepacks": 3, "shaderpacks": 2, "datapacks": 3, "health": 2}
    return {
        "IData": {
            "page": "instance", "grouped": True, "horizon": horizon, "tab": tab, "tabs-label": "Instance sections",
            "name": "Horizon Native" if horizon else "Survival 1.21", "subtitle": "Horizon 26.3 · Native build" if horizon else "Minecraft 1.21.4 · Fabric 0.16.9",
            "channel": "Native" if horizon else "", "status-kind": "warn" if horizon else "ok", "status-id": "issues" if horizon else "ready", "status-label": "Needs rebuild" if horizon else "Ready", "play-label": "Play", "play-icon": "play",
            "play-primary": True, "play-enabled": True, "more-label": "More actions", "banner": banner, "icon-block": "lantern" if horizon else "grass",
            "group": group[0], "groups": [_tab(i, t, 2 if t == "Diagnostics" else 0, t == "Diagnostics") for i, t, _ in INST_TABS],
            "subs": [_tab(i, TAB_NAMES[i], counts.get(i, -1), i == "health") for i in ids] if len(ids) > 1 else [],
        },
        "U4": {"route": "instance"},
    }

def _wide():
    return W - 48

def i_overview(layout):
    d = inst_page("overview")
    d["IData"].update({
        "tiles": [blank("ITile", label=l, value=v, icon=ic, tab=t) for l, v, ic, t in [("Time played", "126 h", "clock", "overview"), ("Sessions", "48", "play", "overview"),
                  ("Mods", "8", "puzzle", "mods"), ("Worlds", "3", "globe", "worlds"), ("Screenshots", "27", "image", "screenshots")]],
        "health-title": "2 things to look at", "health-sub": "A mod needs a newer Fabric API.", "health-kind": "amber", "health-icon": "triangle-alert", "health-button": "Open Health",
        "details-title": "Details", "details": [blank("IKV", label=l, value=v) for l, v in [("Minecraft", "1.21.4"), ("Loader", "Fabric 0.16.9"), ("Java", "21 (bundled)"), ("Created", "12 June 2026"), ("Last played", "Today")]],
    })
    return d

def _vx_mod_rows():
    """As pages_u5 render_mods builds them: a labelled Update, icon-only Versions and Remove; a narrow list wraps marked rows."""
    panel = W - 48
    wrapped = (panel - 328 if panel >= 820 else panel) - 32 <= 600
    rows, y = [], 0
    for i, r in enumerate(_mod_rows()):
        up = [_iact("update", "Update to 2.0", "refresh-cw")] if i in (1, 4) else []
        wrap = wrapped and bool(r["badges"] or up)
        r.update({"sub": f"1.{i}.0 · mod-{i}.jar", "extra": "", "wrap": wrap, "y": y, "h": 104 if wrap else 64,
                  "acts": ([] if wrap else up) + [_iact("versions", icon="layers"), _iact("remove", icon="trash-2")], "acts-sub": up if wrap else []})
        y += r["h"]
        rows.append(r)
    return rows

def i_mods(layout):
    d = inst_page("mods")
    aside = lambda t, x, btns, inline: blank("IAside", title=t, text=x, buttons=[_field("button", b) for b in btns], inline=inline)
    d["IData"].update({"mods-title": "Mods", "mods-sub": "8 mods · 8 on", "mods-update-all": "Update all (2)", "mods-check": "Check for updates", "mods-check-enabled": True,
                       "mods-add": "Add mods", "mods-filter-visible": True, "mods-filter-label": "Filter mods",
                       "mod-chips": [blank("IFilter", id=i, label=l, on=i == "all") for i, l in [("all", "All"), ("on", "On"), ("off", "Off")]],
                       "mod-rows": _vx_mod_rows(), "mod-total": _vx_mod_rows()[-1]["y"] + _vx_mod_rows()[-1]["h"],
                       "aside-cards": [aside("Mod loader", "Fabric 0.16.9", ["Change"], True), aside("Modpack", "Share this instance as a .mrpack or .zip.", ["Browse modpacks", "Export"], False)]})
    return d

def i_horizon(layout, empty=False):
    d = inst_page("mods", True)
    rows = []
    # prepare.rs rows(): the state, the build profile, then channel.rs's card (build versions)
    prep = hrow("prep-head", "Prepare modded game", sub="Built as Dev, and you picked Performance. Build again to use it.", badges=[badge("warn", "Needs rebuild")],
                acts=[act("prepare", "Rebuild", "wrench", "primary"), act("base-check", "Check for new base version", "refresh-cw", "secondary")])
    profile = hrow("prep-profile", "Build profile", sub="Performance: the everyday build for playing with mods.", segments=True,
                   acts=[act(f"profile:{i.lower()}", i, "", "primary" if i == "Performance" else "secondary") for i in ("Performance", "Dev", "Release")])
    if empty:
        prep = hrow("prep-head", "Prepare modded game", sub="This instance plays plain Horizon. Turn on a native mod to build a modded game.", badges=[badge("", "No native mods on")],
                    acts=[act("base-check", "Check for new base version", "refresh-cw", "secondary")])
    rows += card_of([prep] if empty else [prep, profile])
    # channel.rs grouped_rows()
    rows += card_of([hrow("channel-head", "Horizon", sub="Pinned. It changes only when you rebuild it.", badges=[badge("accent", "Native")]),
                     hrow("build:", "Newest installed", sub="Now Horizon a1b2c3d", badges=[badge("ok", "In use")]),
                     hrow("build:1", "Built on Nightly 2026-10-27", sub="native-9f8e7d6 · 9f8e7d6", acts=[act("choose", "Use", "", "secondary")]),
                     hrow("n2", "Mods here: lumen_hud, pocket_map", kind="note"),
                     hrow("channel-buttons", "", acts=[act("setup", "Horizon setup", "", "secondary"), act("folder", "Open mods folder", "folder", "secondary"),
                                                       act("convert", "Convert to a new Nightly instance", "copy", "secondary")])])
    mods = [hrow("hdr", "Mods", kind="header")]
    for i, (name, kind) in enumerate(MODS[:5]):
        mods.append(hrow(f"m{i}.hmod", name, sub=f"Registry · Author{i} · {4 + i} KB", **{"thumb": mod_icon(i), "has-thumb": True}, toggle="on" if i != 2 else "off", **{"toggle-label": f"Turn on {name}"},
                         badges=[badge("ok", "Signed") if i % 2 == 0 else badge("warn", "Unsigned")],
                         acts=[act("details", "", "info", "ghost", a11y="Details"), act("reveal", "", "folder", "ghost", a11y="Show"), act("remove", "Delete", "trash-2", "ghost", a11y="Delete")]))
    if empty:  # mods.rs rows(): no button of its own, the toolbar's Add mods is the one way in
        mods = [mods[0], hrow("n-java", "Java mod jars (Fabric, Quilt, Forge, NeoForge) do not run on Horizon.", kind="note"),
                hrow("empty", "No Horizon mods yet", sub="Add mods from Horizon's registry or from a file. You can also drop a .hmod, .hnmod, .hpack or .hshader file here.")]
    rows += card_of(mods)
    rows, total = layout_rows(rows, _wide())
    d["U6Data"] = {"page": "horizon", "embedded": True, "state": "ready", "rows": rows, "rows-total": total,
                   "toolbar": [act("add", "Add mods", "plus", "primary" if empty else "secondary"), act("export", "Export as .hpack", "package", "secondary")]}
    return d

def _packs(tab, names):
    d = inst_page(tab)
    rows = [hrow(f"p{i}", n, sub=s, **{"has-thumb": False}, letter=n[0], tint="#8fd3ff", toggle="on", **{"toggle-label": "Turn on " + n},
                 acts=[act("versions", "", "layers", "ghost", a11y="Versions"), act("remove", "", "trash-2", "ghost", a11y="Remove")]) for i, (n, s) in enumerate(names)]
    if tab == "shaderpacks":  # one shader at a time: the app has Use / Turn off buttons here, no switches (packs_snap)
        for i, r in enumerate(rows):
            r.update({"toggle": "", "acts": [act("off" if i == 0 else "use", "Turn off" if i == 0 else "Use", "", "secondary"), act("remove", "", "trash-2", "ghost", a11y="Remove")]})
            if i == 0:
                r["sub"] = "In use · " + r["sub"]
    rows, total = layout_rows(rows, _wide() - 34)  # inside the card
    d["U6Data"] = {"page": "packs", "embedded": True, "state": "ready", "rows": rows, "rows-total": total, "field-show": True, "field-label": "Filter packs", "field-placeholder": "Filter packs",
                   "heading": TAB_NAMES[tab], "subheading": f"{len(names)} packs" if tab == "shaderpacks" else f"{len(names)} packs · {len(names)} on",
                   "toolbar": [act("add_file", "Add a file", "upload", "secondary"), act("browse", "Add from Discover", "compass", "secondary")]}
    return d

def i_resourcepacks(layout):
    return _packs("resourcepacks", [("Faithful 32x", "faithful-32x.zip · 18 MB"), ("Fresh Animations", "fresh-animations.zip · 2.1 MB"), ("Stay True", "stay-true.zip · 6.4 MB")])

def i_shaderpacks(layout):
    return _packs("shaderpacks", [("Complementary Reimagined", "complementary.zip · 1.2 MB"), ("BSL Shaders", "bsl.zip · 900 KB")])

def i_datapacks(layout, empty=False):
    d = inst_page("datapacks")
    head = lambda t: _row("", t, h=32)
    pk = lambda w, f, s: _row(f"{w}/{f}", f, s, "package", [_iact("remove", icon="trash-2")], h=56)
    rows = [] if empty else [head("New World"), pk("New World", "terralith.zip", "4.2 MB"), pk("New World", "incendium.zip", "1.9 MB"), head("Skylands"), pk("Skylands", "vanilla-tweaks", "Folder")]
    d["IData"].update({"packs-title": "Data packs", "packs-sub": "Data packs belong to a world. Changes apply the next time the world is opened.", "packs-add": "Add data packs", "pack-rows": rows,
                       "packs-empty-title": "No data packs yet" if empty else "", "packs-empty": "Add one from Discover and choose the world it is for."})
    return d

def i_datapacks_empty(layout):
    d = i_datapacks(layout, True)
    d["IData"]["subs"][-1]["count"] = 0
    return d

def i_worlds(layout):
    d = inst_page("worlds")
    w = lambda n, s: _row(n, n, s, "globe", [_iact("backup", "Back up", "hard-drive"), _iact("more", icon="ellipsis")], pick=0)
    d["IData"].update({"worlds-title": "Worlds", "worlds-sub": "The worlds of this instance and their backups.", "world-rows": [w("New World", "Survival · played today · 128 MB"), w("Skylands", "Creative · 3 days ago · 54 MB"), w("Hardcore run", "Hardcore · last week · 310 MB")],
                       "worlds-head-acts": [_iact("backup-instance", "Back up instance", "hard-drive"), _iact("folder", icon="folder")], "backups-title": "Backups", "backups-note": "Kept on this computer",
                       "backup-rows": [_row("", "26 November 2026", h=32), _row("b1", "New World", "128 MB · 18:04", "hard-drive", [_iact("restore", "Restore", "rotate-ccw"), _iact("delete", icon="trash-2")], [("info", "World")])]})
    return d

def i_screenshots(layout):
    import art
    d = inst_page("screenshots")
    out = os.path.join(CACHE, "home")
    pics = []
    for i, k in enumerate(["survival", "create", "skyblock", "atm", "horizon", "vanilla"]):
        p = os.path.join(out, f"shot-{k}.png")
        art.scene(k, 320, 180, art.SEEDS[k], 0.5).save(p)
        pics.append(p)
    cols = max(1, int((W - 48 - 32) // 212))
    tw = (W - 48 - 32 - 12 * (cols - 1)) / cols
    tile = lambda i: blank("IShot", id=f"s{i}", name=f"2026-11-27_18.{10 + i}.png", pic=pics[i % 6], has_pic=True, label=f"Screenshot {i}", pick_label="Select")
    rows = [blank("IShotRow", key="d", y=0, h=32, day="Today")] + [blank("IShotRow", key=f"r{r}", y=32 + r * (tw * 0.5625 + 12), h=tw * 0.5625, tiles=[tile(r * cols + c) for c in range(cols)]) for r in range(3)]
    d["IData"].update({"shots-count": "27 screenshots", "shots-folder": "Open folder", "shots-search-label": "Search screenshots", "shots-ranges": ["All", "Today", "This week"], "shots-sorts": ["Newest", "Oldest"],
                       "shot-rows": rows, "shot-total": 32 + 3 * (tw * 0.5625 + 12), "shot-columns": cols})
    return d

def i_servers(layout):
    d = inst_page("servers")
    s = lambda k, n, a, e: _row(k, n, a, "server", [_iact("check", icon="refresh-cw"), _iact("edit", icon="pencil"), _iact("remove", icon="trash-2")], [("ok", "42 ms")], h=76, extra=e)
    d["IData"].update({"servers-title": "Servers", "servers-note": "Saved in this instance's multiplayer list.", "servers-head-acts": [_iact("check-all", "Check all", "refresh-cw"), _iact("add", "Add server", "plus")],
                       "server-rows": [s("0", "Friends SMP", "play.example.net", "A Minecraft Server · 4 of 20"), s("1", "Creative plots", "plots.example.org:25566", "Plots · 12 of 100")]})
    return d

def i_console(layout):
    d = inst_page("console")
    lines = ["[18:04:11] [main/INFO]: Loading Minecraft 1.21.4 with Fabric Loader 0.16.9", "[18:04:12] [main/INFO]: Loading 8 mods", "[18:04:13] [Render thread/WARN]: Missing texture for modid:block", "[18:04:15] [Render thread/INFO]: Backend library: LWJGL 3.3.3"] * 4
    d["IData"].update({"console-search-label": "Search the log", "console-levels": ["All lines", "Warnings", "Errors"], "console-follow": True, "console-follow-label": "Follow", "console-export": "Export",
                       "console-lines": [blank("ILine", y=i * 20, text=t, level=1 if "WARN" in t else 0) for i, t in enumerate(lines)], "console-total": len(lines) * 20})
    return d

def i_health(layout):
    d = inst_page("health")
    # each finding's button is its own fix (the app labels it from `fixes[i].label`)
    f = lambda k, t, s, kind, fix, ic: _row(k, t, s, "triangle-alert", [_iact("fix:" + k, fix, ic), _iact("ignore", "Ignore")], [(kind, "Warning" if kind == "warn" else "Problem")])
    d["IData"].update({"health-head-title": "Health", "health-head-sub": "Checked a moment ago", "health-head-acts": [_iact("check", "Check again", "refresh-cw")],
                       "finding-rows": [f("a", "Sodium needs a newer Fabric API", "Installed 0.110.0, needs 0.115.0 or later.", "warn", "Update Fabric API", "download"),
                                        f("b", "Two copies of Cloth Config", "Keep one of them.", "bad", "Turn off cloth-config-15.jar", "eye-off")],
                       "repair-title": "Repair", "repair-sub": "Download damaged game files again.", "repair-rows": [_row("verify", "Verify files", "Compare every file with its checksum.", acts=[_iact("run", "Verify")])], "repair-bar": -1})
    return d

def i_settings(layout):
    d = inst_page("settings")
    d["IData"]["settings-groups"] = [blank("IGroup", title="Memory", fields=[_field("switch", "Use the launcher's memory setting", on=True), _field("number", "Maximum memory (MB)", text="4096")]),
                                     blank("IGroup", title="Window", fields=[_field("number", "Width", text="854"), _field("number", "Height", text="480"), _field("switch", "Start full screen")])]
    return d

def i_appearance(layout):
    d = inst_page("appearance")
    # as render_appearance builds it with no look of its own (Change icon and Rename live in the header's "..." menu)
    d["IData"]["appearance-groups"] = [blank("IGroup", title="Appearance", fields=[_field("switch", "Custom look", hint="Give this instance a look of its own while its page is open."), _field("select", "Preset", options=["Same as the launcher"], current=0)]),
                                       blank("IGroup", title="Share", fields=[_field("note", "Import a look somebody shared with you."), _field("text", "Import a look", placeholder="Path to a .vxlook file")])]
    return d

def i_icon(layout):
    import art
    d = i_overview(layout)
    keys = art.KEYS
    names = ["Workbench", "Enchanting desk", "Chest", "Furnace", "Grass block", "Dirt block", "Stone block", "Ore block", "Crate", "Bookshelf", "Lantern", "Anvil"]
    d["IData"].update({"dialog-open": True, "dialog-shape": "icons", "dialog-title": "Change icon", "dialog-body": "Shown on the instance card, its page and Home.",
                       "dialog-fields": [blank("IField", key="icon", kind="iconpick", label="Survival 1.21", hint="Minecraft 1.21.4 · Fabric", options=names, keys=keys, current=4, enabled=True)],
                       "dialog-buttons": [_iact("cancel", "Cancel"), _iact("use", "Use this icon", "primary")]})
    return d

def discover_refused_anyway(layout):
    return _dialog("Add Sodium anyway?", [blank("U6Block", kind="banner-warning", text="Not listed for Skyblock (Minecraft 1.19.2 · Quilt). It may not load.")],
                   [("confirm", "Add anyway", "danger")], close="Cancel")

INSTANCE_PAGES = {"instance-" + k: f for k, f in [("overview", i_overview), ("mods", i_mods), ("horizon", i_horizon), ("horizon-empty", lambda l: i_horizon(l, True)), ("resourcepacks", i_resourcepacks), ("shaderpacks", i_shaderpacks),
    ("datapacks", i_datapacks), ("datapacks-empty", i_datapacks_empty), ("worlds", i_worlds), ("screenshots", i_screenshots), ("servers", i_servers), ("console", i_console),
    ("health", i_health), ("settings", i_settings), ("appearance", i_appearance), ("icon", i_icon)]}

PAGES = {"vortex_horizon": vortex_horizon, "vortex_horizon_server": lambda l: vortex_horizon(l, "server"), "vortex_horizon-unreachable": lambda l: vortex_horizon(l, gone=True),
         "leather_servers": leather_servers, "horizon": hz_runtime, "horizon_rows": horizon_rows, "horizon_server": hz_server, "horizon_mods": hz_mods, "icon": icon_dialog, "leather_horizon": leather_horizon,
         "u6dialog": u6_dialog, "u6trust": u6_trust, "xmcl_home": xmcl_home, "xmcl_discover": xmcl_discover, "crit_new": crit_new, "prism_instances": prism_instances, "addons": addons_dialog,
         "settings": settings, "settings-layout": lambda l: vortex_settings("layout"), "settings-security": security, "accounts-ms": account_dialog("ms"), "accounts-ely": account_dialog("ely"), "skin": skin_page, "confirm": vortex_confirm, "home": home, "discover": discover, "instances": instances, "instances_list": instances_list, "instances-empty": instances_empty, "pack-review": pack_review, "accounts": accounts,
         "discover-target": discover_target, "discover-more": discover_more, "discover-versions": discover_versions,
         "vortex_discover": discover_vortex, "discover-filters": discover_filters, "discover-horizon": discover_horizon, "discover-horizon-unavailable": discover_horizon_unavailable,
         "discover-install-to": discover_install_to, "discover-refused": discover_refused_anyway, "discover-refused-loader": discover_refused_loader,
         "discover-horizon-alert": discover_horizon_alert, **INSTANCE_PAGES}


# Theme colours by name (PREVIEW_THEME / the 4th argument). The default (dark) is the Slint default, nothing is set.
THEMES = {
    "light": dict(on_danger="#ffffff", bg="#f4f6f8", surface_1="#ffffff", surface_2="#eef1f4", surface_3="#e2e6ea", border="#d3d9df", text_1="#131c24", text_2="#3d4852",
                  text_3="#5f6b76", accent="#d98a0b", on_accent="#ffffff", accent_text="#8f5400", rule="#d3d9df", focus="#b87408"),
    "prism": dict(bg="#242424", surface_1="#323232", surface_2="#3b3b3b", surface_3="#474747", border="#575757", text_1="#ffffff", text_2="#cfcfcf",
                  text_3="#9a9a9a", accent="#2773a3", on_accent="#ffffff", accent_text="#4aa3e8", rule="#414141", focus="#4aa3e8"),
    # the VortexMC layout's dark and light (colorcore.rs CINEMA_*; the accent stays the user's, here the default)
    "cinema": dict(bg="#0c0f15", surface_1="#171b24", surface_2="#222836", surface_3="#2d3446", border="#272c37", text_1="#f3f5f9", text_2="#a6afc2",
                  text_3="#8a93a8", rule="#272c37"),
    "cinema-light": dict(on_danger="#ffffff", bg="#f1f3f8", surface_1="#ffffff", surface_2="#e6e9f1", surface_3="#dadfea", border="#d3d8e4", text_1="#121826", text_2="#46506a",
                  text_3="#57627a", rule="#d3d8e4", ok="#0c6944", warn="#6c5901", danger="#aa292e", info="#13618d", accent="#f7a830", on_accent="#17120a", accent_text="#8f5400", accent_soft="#f7a8302e"),
}

def theme_overrides(name):
    t = THEMES.get(name)
    if not t:
        return {}
    th = {k.replace("_", "-"): v for k, v in t.items() if k != "rule"}
    lt = {k.replace("_", "-"): v for k, v in t.items() if k in ("bg", "surface_1", "surface_2", "surface_3", "border", "text_1", "text_2", "text_3", "accent", "accent_text", "accent_soft", "radius")}
    lt["rail-fill"] = lt["bar-fill"] = t["bg" if name.startswith("cinema") else "surface_1"]
    skin = {"rule": t["rule"]}
    if "radius" in t:
        skin.update({"card-r": t["radius"], "btn-r": t["radius_sm"]})
    return {"Theme": th, "LayoutTheme": lt, "Skin": skin}

def scene(layout, page):
    global VORTEX
    VORTEX = layout == "vortex"
    titles = {**{"discover-" + k: "Discover" for k in ("filters", "horizon", "horizon-unavailable", "install-to", "refused", "refused-loader", "horizon-alert")}, "home": "Home", "discover": "Discover", "instances": "Instances", "accounts": "Accounts", "settings": "Settings", "discover-target": "Discover", "discover-more": "Discover", "discover-versions": "Discover", "icon": "Instances", "horizon": "Horizon", **({"horizon_server": "Horizon"} if layout == "vortex" else {}), "horizon-unreachable": "Horizon"}
    if page.startswith("instance-"):
        titles[page] = "Instance"
    base = {**({page: "instances"} if page.startswith("instance-") else {}), "instances_list": "instances", "instances-empty": "instances", "pack-review": "instances", "settings-layout": "settings", "confirm": "instances", **{"discover-" + k: "discover" for k in ("filters", "horizon", "horizon-unavailable", "install-to", "refused", "refused-loader", "horizon-alert")}, "u6trust": "instances", "u6dialog": "instances", "horizon_rows": "horizon", "horizon-unreachable": "horizon", **({"horizon_server": "horizon"} if layout == "vortex" else {})}.get(page, page)
    d = LAYOUTS.get(layout, vortex)(base, titles.get(base, base.replace("_", " ").capitalize()))
    fn = PAGES.get(layout + "_" + page) or PAGES.get(page)
    if fn:
        merge(d, fn(layout))
    if layout == "vortex" and page == "home":
        merge(d, vortex_home())
    theme = os.environ.get("PREVIEW_THEME", "dark")
    if layout == "vortex":
        theme = {"dark": "cinema", "light": "cinema-light"}.get(theme, theme)
    merge(d, theme_overrides(theme))
    return d
