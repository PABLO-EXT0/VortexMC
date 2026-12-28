"""Android landscape adjustments for a copied VortexMC Slint UI tree."""
from pathlib import Path


def _replace(text: str, old: str, new: str, label: str) -> str:
    count = text.count(old)
    if count == 1:
        return text.replace(old, new, 1)
    if count == 0 and (not new or new in text):
        return text
    raise ValueError(f"{label}: expected one source fragment, found {count}")


def adapt(ui: Path) -> None:
    """Adapt Discover layout and empty/loading presentation in copied ``ui``."""
    ui = Path(ui)
    page = ui / "pages" / "discover.slint"
    if not page.is_file():
        raise FileNotFoundError(f"missing Discover page: {page}")
    text = page.read_text(encoding="utf-8")

    # Let the wall and detail panel use the whole landscape workspace. The panel
    # remains right aligned and the grid takes the remaining width on both 16:9
    # and ultrawide 20:9 devices.
    text = _replace(
        text,
        '    property <length> content-right: min(1536px, root.width - 38px);',
        '    property <length> content-right: root.width - 38px;',
        "Discover responsive content width",
    )

    # Android should show the real empty/loading state, never decorative project
    # cards that could be mistaken for catalog data.
    text = _replace(
        text,
        'import { DiscoverWall, DiscoverGhostWall } from "discover/tiles.slint";',
        'import { DiscoverWall } from "discover/tiles.slint";',
        "Discover ghost wall import",
    )
    text = _replace(
        text,
        '    property <bool> loading-wall: root.result-state == "loading" && root.results.length == 0;',
        '    property <bool> loading-wall: false;',
        "Discover loading wall state",
    )
    text = _replace(
        text,
        '    // Loading the first page: the ghost wall alone, as the page is not ready yet.\n    if root.loading-wall: DiscoverGhostWall {\n        x: 38px; y: 84px; width: root.content-right - 38px; height: 736px;\n    }\n\n',
        '',
        "Discover ghost wall component",
    )
    text = _replace(
        text,
        '    if root.chrome && !root.has-items && root.result-state != "loading": Scene {',
        '    if root.chrome && !root.has-items: Scene {',
        "Discover empty-state visibility",
    )
    text = _replace(
        text,
        '        title: root.installed-only ? "Nothing installed here" : "No ore here";\n        detail: root.installed-only ? "None of these projects are installed in this instance yet." : "Nothing matches your search and filters.";',
        '        title: root.result-state == "loading" ? "Discover" : root.installed-only ? "Nothing installed here" : "No results";\n        detail: root.result-state == "loading" ? "Searching Modrinth…" : root.installed-only ? "None of these projects are installed in this instance yet." : "Nothing matches your search and filters.";',
        "Discover honest empty-state copy",
    )

    text = _replace(text, "grid-w: root.content-right - 38px - 30px - root.panel-w;",
                    "grid-w: root.content-right - 38px - (root.has-items ? 30px + root.panel-w : 0px);",
                    "center empty content")
    text = _replace(text, "grid-right: root.content-right - root.panel-w - 30px;",
                    "grid-right: 38px + root.grid-w;", "align search and filter controls")
    text = _replace(text, "if !root.show-incompatible && !root.installed-only: Chip {",
                    'if root.result-state != "loading" && !root.show-incompatible && !root.installed-only: Chip {',
                    "no incompatible-results action in preview")
    text = text.replace('["Fabric", "Quilt", "Forge", "NeoForge", "Horizon"]', '["Fabric"]')
    text = text.replace('["Mods", "Modpacks", "Shaders", "Resource packs", "Data packs", "Worlds", "Horizon mods"]', '["Mods", "Modpacks", "Shaders", "Resource packs"]')
    text = text.replace('title: root.result-state == "loading" ? "Discover"', 'title: root.source-value == "CurseForge" ? "CurseForge" : root.result-state == "loading" ? "Discover"')
    text = text.replace('detail: root.result-state == "loading" ? "Searching Modrinth…"', 'detail: root.source-value == "CurseForge" ? "Search CurseForge or open the website for more options." : root.result-state == "loading" ? "Searching Modrinth…"')
    text = text.replace('if root.result-state != "loading" && !root.show-incompatible && !root.installed-only: Chip {', 'if root.source-value == "CurseForge": Chip { text: "Open CurseForge"; clicked => { DiscoverState.project-page-request(""); } }\n        if root.source-value != "CurseForge" && root.result-state != "loading" && !root.show-incompatible && !root.installed-only: Chip {')
    detail = ui / "pages" / "discover" / "detail.slint"
    card = detail.read_text(encoding="utf-8")
    card = _replace(card, 'action: root.item.installed ?', 'action: root.source-name == "CurseForge" ? "Open on CurseForge" : root.item.installed ?', "CurseForge external download")
    card = _replace(card, 'clicked => { root.install-request(root.item.id); }', 'clicked => { if root.source-name == "CurseForge" { root.project-page-request(root.item.id); } else { root.install-request(root.item.id); } }', "CurseForge project link")
    detail.write_text(card, encoding="utf-8")
    page.write_text(text, encoding="utf-8")
    app = ui / "app.slint"
    app.write_text(_replace(app.read_text(), "        PageRoute.current = root.route;", '        PageRoute.current = root.route;\n        if root.route == "discover" && DiscoverState.results.length == 0 { DiscoverState.search-request(DiscoverState.search-text); }', "Discover first visit"))
