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
    text = _replace(text, "property <length> grid-h: max(160px, root.height - 361px);",
                    "property <length> grid-h: max(160px, root.height - 252px);", "Discover mobile wall height")
    text = _replace(text, "x: 38px; y: 86px; width: root.grid-w - type-chip.width - 12px; height: 60px;",
                    "x: 38px; y: 68px; width: root.grid-w - type-chip.width - 12px; height: 54px;", "Discover search height")
    text = _replace(text, "x: root.grid-right - self.width; y: 84px; height: 62px; size: 20px;",
                    "x: root.grid-right - self.width; y: 68px; height: 54px; size: 18px;", "Discover type chip height")
    text = _replace(text, "x: 38px; y: 159px; width: root.grid-w; height: 37px; clip: true; background: transparent;",
                    "x: 38px; y: 134px; width: root.grid-w; height: 37px; clip: true; background: transparent;", "Discover filters y")
    text = text.replace("x: 38px; y: 229px; width: root.grid-w; height: root.grid-h;",
                        "x: 38px; y: 186px; width: root.grid-w; height: root.grid-h;")
    text = text.replace("y: root.height - 114px;", "y: root.height - 54px;")
    text = text.replace("y: 84px; width: root.panel-w; height: max(0px, root.height - 156px);",
                        "y: 68px; width: root.panel-w; height: max(360px, root.height - 86px);")
    text = text.replace('if !root.show-incompatible && !root.installed-only: Chip {',
                        'if root.result-state != "loading" && !root.show-incompatible && !root.installed-only: Chip {')
    text = text.replace('["Fabric", "Quilt", "Forge", "NeoForge", "Horizon"]', '["Fabric", "Quilt", "Forge", "NeoForge", "Horizon"]')
    text = text.replace('title: root.result-state == "loading" ? "Discover"', 'title: root.source-value == "CurseForge" ? "CurseForge" : root.result-state == "loading" ? "Discover"')
    text = text.replace('detail: root.result-state == "loading" ? "Searching Modrinth…"', 'detail: root.source-value == "CurseForge" ? "Search CurseForge or open the website for more options." : root.result-state == "loading" ? "Searching Modrinth…"')
    text = text.replace('if root.result-state != "loading" && !root.show-incompatible && !root.installed-only: Chip {', 'if root.source-value == "CurseForge": Chip { text: "Open CurseForge"; clicked => { DiscoverState.project-page-request(""); } }\n        if root.source-value != "CurseForge" && root.result-state != "loading" && !root.show-incompatible && !root.installed-only: Chip {')
    detail = ui / "pages" / "discover" / "detail.slint"
    card = detail.read_text(encoding="utf-8")
    card = _replace(card, """    Rectangle {
        x: 24px;
        y: 24px;
        width: 141px;
        height: 141px;
        border-radius: 24px;
        clip: true;
        background: root.item.tint.alpha > 0 ? root.item.tint : Tokens.lift;
        if root.item.icon.width > 0: Image {
            width: parent.width;
            height: parent.height;
            source: root.item.icon-large;
            image-fit: contain;
        }
        if root.item.icon.width == 0: Image {
            x: (parent.width - 64px) / 2;
            y: (parent.height - 64px) / 2;
            width: 64px;
            height: 64px;
            source: Icons.box;
            colorize: Tokens.muted;
        }
    }
    Text {
        x: 24px;
        y: 173px;
        width: parent.width - 48px;
        height: 40px;
        text: root.item.title;
        color: Tokens.ink;
        font-size: 30px;
        font-weight: 800;
        vertical-alignment: center;
        overflow: elide;
    }
    Text {
        x: 24px;
        y: 224px;
        width: parent.width - 48px;
        height: 24px;
        text: "by " + (root.item.author == "" ? "unknown author" : root.item.author) + ", on " + root.source-name;
        color: Tokens.muted;
        font-size: 16px;
        vertical-alignment: center;
        overflow: elide;
    }
    Text {
        x: 24px;
        y: 262px;
        width: parent.width - 48px;
        height: 84px;
        text: root.item.summary == "" ? "No description from the source." : root.item.summary;
        color: Tokens.ink;
        font-size: 18px;
        wrap: word-wrap;
        overflow: elide;
    }
    Text {
        x: 24px;
        y: 359px;
        width: parent.width - 48px;
        height: 28px;
        text: "Downloads";
        color: Tokens.muted;
        font-size: 18px;
        vertical-alignment: center;
    }
    Text {
        x: 24px;
        y: 359px;
        width: parent.width - 48px;
        height: 28px;
        text: root.item.count == "" ? "None reported" : root.item.count;
        color: Tokens.ink;
        font-size: 18px;
        font-weight: 700;
        horizontal-alignment: right;
        vertical-alignment: center;
    }
    Text {
        x: 24px;
        y: 402px;
        width: parent.width - 48px;
        height: 28px;
        text: "Category";
        color: Tokens.muted;
        font-size: 18px;
        vertical-alignment: center;
    }
    Text {
        x: 24px;
        y: 402px;
        width: parent.width - 48px;
        height: 28px;
        text: root.item.category == "" ? "Any" : root.item.category;
        color: Tokens.ink;
        font-size: 18px;
        font-weight: 700;
        horizontal-alignment: right;
        vertical-alignment: center;
        overflow: elide;
    }
    Chip {
        x: 24px;
        y: 452px;
        height: 48px;
        text: "Project page";
        icon: Icons.external-link;
        size: 18px;
        quiet: true;
        clicked => { root.project-page-request(root.item.id); }
    }""", """    Rectangle {
        x: 20px;
        y: 18px;
        width: 84px;
        height: 84px;
        border-radius: 18px;
        clip: true;
        background: root.item.tint.alpha > 0 ? root.item.tint : Tokens.lift;
        if root.item.icon.width > 0: Image {
            width: parent.width;
            height: parent.height;
            source: root.item.icon-large;
            image-fit: contain;
        }
        if root.item.icon.width == 0: Image {
            x: (parent.width - 42px) / 2;
            y: (parent.height - 42px) / 2;
            width: 42px;
            height: 42px;
            source: Icons.box;
            colorize: Tokens.muted;
        }
    }
    Text {
        x: 116px;
        y: 20px;
        width: parent.width - 136px;
        height: 34px;
        text: root.item.title;
        color: Tokens.ink;
        font-size: 24px;
        font-weight: 800;
        vertical-alignment: center;
        overflow: elide;
    }
    Text {
        x: 116px;
        y: 58px;
        width: parent.width - 136px;
        height: 22px;
        text: "by " + (root.item.author == "" ? "unknown author" : root.item.author) + ", on " + root.source-name;
        color: Tokens.muted;
        font-size: 14px;
        vertical-alignment: center;
        overflow: elide;
    }
    Text {
        x: 20px;
        y: 112px;
        width: parent.width - 40px;
        height: 52px;
        text: root.item.summary == "" ? "No description from the source." : root.item.summary;
        color: Tokens.ink;
        font-size: 15px;
        wrap: word-wrap;
        overflow: elide;
    }
    Text {
        x: 20px;
        y: 170px;
        width: parent.width - 40px;
        height: 24px;
        text: "Downloads";
        color: Tokens.muted;
        font-size: 15px;
        vertical-alignment: center;
    }
    Text {
        x: 20px;
        y: 170px;
        width: parent.width - 40px;
        height: 24px;
        text: root.item.count == "" ? "None reported" : root.item.count;
        color: Tokens.ink;
        font-size: 15px;
        font-weight: 700;
        horizontal-alignment: right;
        vertical-alignment: center;
    }
    Text {
        x: 20px;
        y: 198px;
        width: parent.width - 40px;
        height: 24px;
        text: "Category";
        color: Tokens.muted;
        font-size: 15px;
        vertical-alignment: center;
    }
    Text {
        x: 20px;
        y: 198px;
        width: parent.width - 40px;
        height: 24px;
        text: root.item.category == "" ? "Any" : root.item.category;
        color: Tokens.ink;
        font-size: 15px;
        font-weight: 700;
        horizontal-alignment: right;
        vertical-alignment: center;
        overflow: elide;
    }
    Chip {
        x: 20px;
        y: 230px;
        height: 40px;
        text: "Project page";
        icon: Icons.external-link;
        size: 15px;
        quiet: true;
        clicked => { root.project-page-request(root.item.id); }
    }""", "Discover detail compact header")
    card = _replace(card, """    chooser := Rectangle {
        x: 24px;
        y: 687px;
        width: parent.width - 48px;
        height: 62px;
        border-radius: 16px;
        background: chooser-area.has-hover ? Tokens.fill-2 : Tokens.fill;
        animate background { duration: ControlStyle.fast; easing: ControlStyle.ease; }
        Isle { x: 8px; y: 8px; key: "@" + root.instance-id; size: 46px; }
        Text {
            x: 68px;
            y: 9px;
            width: parent.width - 100px;
            height: 18px;
            text: "Installing to";
            color: Tokens.muted;
            font-size: 15px;
            vertical-alignment: center;
        }
        Text {
            x: 68px;
            y: 29px;
            width: parent.width - 100px;
            height: 24px;
            text: root.instance-name == "" ? "No instance" : root.instance-name;
            color: Tokens.ink;
            font-size: 19px;
            font-weight: 800;
            vertical-alignment: center;
            overflow: elide;
        }
        Image { x: parent.width - 32px; y: (parent.height - self.height) / 2; width: 18px; height: 18px; source: Icons.chevron-down; colorize: Tokens.muted; }
        chooser-area := TouchArea {
            mouse-cursor: pointer;
            clicked => { root.instance-opened(self.absolute-position.x, self.absolute-position.y); }
        }
    }

    // The build. A modpack picks among its builds; other projects take the newest for the Minecraft version.
    Rectangle {
        x: 24px;
        y: 765px;
        width: parent.width - 48px;
        height: 48px;
        border-radius: 16px;
        background: version-area.has-hover && root.pack ? Tokens.fill-2 : Tokens.fill;
        animate background { duration: ControlStyle.fast; easing: ControlStyle.ease; }
        Text {
            x: 18px;
            width: parent.width - 52px;
            height: parent.height;
            text: root.version-text;
            color: Tokens.ink;
            font-size: 18px;
            font-weight: 700;
            vertical-alignment: center;
            overflow: elide;
        }
        if root.pack: Image { x: parent.width - 30px; y: (parent.height - self.height) / 2; width: 18px; height: 18px; source: Icons.chevron-down; colorize: Tokens.muted; }
        version-area := TouchArea {
            enabled: root.pack;
            mouse-cursor: pointer;
            clicked => { root.version-opened(self.absolute-position.x, self.absolute-position.y + self.height); }
        }
    }

    Deed {
        x: 24px;
        y: 829px;
        width: parent.width - 48px;""", """    chooser := Rectangle {
        x: 20px;
        y: parent.height - 186px;
        width: parent.width - 40px;
        height: 56px;
        border-radius: 16px;
        background: chooser-area.has-hover ? Tokens.fill-2 : Tokens.fill;
        animate background { duration: ControlStyle.fast; easing: ControlStyle.ease; }
        Isle { x: 8px; y: 7px; key: "@" + root.instance-id; size: 42px; }
        Text {
            x: 60px;
            y: 7px;
            width: parent.width - 92px;
            height: 16px;
            text: "Installing to";
            color: Tokens.muted;
            font-size: 13px;
            vertical-alignment: center;
        }
        Text {
            x: 60px;
            y: 25px;
            width: parent.width - 92px;
            height: 22px;
            text: root.instance-name == "" ? "No instance" : root.instance-name;
            color: Tokens.ink;
            font-size: 17px;
            font-weight: 800;
            vertical-alignment: center;
            overflow: elide;
        }
        Image { x: parent.width - 30px; y: (parent.height - self.height) / 2; width: 18px; height: 18px; source: Icons.chevron-down; colorize: Tokens.muted; }
        chooser-area := TouchArea {
            mouse-cursor: pointer;
            clicked => { root.instance-opened(self.absolute-position.x, self.absolute-position.y); }
        }
    }

    // The build. A modpack picks among its builds; other projects take the newest for the Minecraft version.
    Rectangle {
        x: 20px;
        y: parent.height - 122px;
        width: parent.width - 40px;
        height: 44px;
        border-radius: 16px;
        background: version-area.has-hover && root.pack ? Tokens.fill-2 : Tokens.fill;
        animate background { duration: ControlStyle.fast; easing: ControlStyle.ease; }
        Text {
            x: 16px;
            width: parent.width - 48px;
            height: parent.height;
            text: root.version-text;
            color: Tokens.ink;
            font-size: 16px;
            font-weight: 700;
            vertical-alignment: center;
            overflow: elide;
        }
        if root.pack: Image { x: parent.width - 28px; y: (parent.height - self.height) / 2; width: 18px; height: 18px; source: Icons.chevron-down; colorize: Tokens.muted; }
        version-area := TouchArea {
            enabled: root.pack;
            mouse-cursor: pointer;
            clicked => { root.version-opened(self.absolute-position.x, self.absolute-position.y + self.height); }
        }
    }

    Deed {
        x: 20px;
        y: parent.height - 70px;
        width: parent.width - 40px;
        height: 54px;
        size: 22px;""", "Discover detail bottom controls")
    card = _replace(card, 'action: root.item.installed ?', 'action: root.source-name == "CurseForge" ? "Open on CurseForge" : root.item.installed ?', "CurseForge external download")
    card = _replace(card, 'clicked => { root.install-request(root.item.id); }', 'clicked => { if root.source-name == "CurseForge" { root.project-page-request(root.item.id); } else { root.install-request(root.item.id); } }', "CurseForge project link")
    detail.write_text(card, encoding="utf-8")
    page.write_text(text, encoding="utf-8")
    app = ui / "app.slint"
    app.write_text(_replace(app.read_text(), "        PageRoute.current = root.route;", '        PageRoute.current = root.route;\n        if root.route == "discover" && DiscoverState.results.length == 0 { DiscoverState.search-request(DiscoverState.search-text); }', "Discover first visit"))
