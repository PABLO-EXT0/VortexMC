"""Keep Android controls clear of cutouts without letterboxing the scenery."""
def adapt(ui):
    def edit(path, replacements):
        path = ui / path
        text = path.read_text()
        for old, new in replacements:
            if text.count(old) != 1:
                raise ValueError(f"{path}: expected one occurrence of {old}")
            text = text.replace(old, new)
        path.write_text(text)

    edit("app.slint", [
        # scenery::paint uses 34 columns for its 1280x720 drawing. The mine
        # in vx-world/ground.rs reserves five on the left and two on the right.
        ('DiscoverPage { visible: root.shows("discover"); y: root.hang("discover"); width: parent.width; height: parent.height; }',
         """DiscoverPage {
                visible: root.shows("discover"); y: root.hang("discover");
                x: max(0px, root.width * 5 / 34 - root.side-width);
                width: max(0px, parent.width - self.x - max(0px, root.width * 2 / 34 - root.right-inset));
                height: parent.height;
            }"""),
        ("property<length> side-width: 282px;", """// Reserve left-notch clearance without dwarfing the workspace at phone DPI.
    property<length> rail-inset: max(12px, root.safe-area-insets.left + 8px);
    property<length> right-inset: max(12px, root.safe-area-insets.right + 8px);
    property<length> side-width: clamp(root.width * 0.165, 196px, 240px) + root.rail-inset;"""),
        ("SideBar { x: World.arrived ? 16px", "SideBar { x: World.arrived ? root.rail-inset + 12px"),
        ("y: 16px; width: 266px; height: root.height - 32px;", "y: 16px; width: clamp(root.width * 0.155, 184px, 228px); height: root.height - 32px;"),
        ("x: root.side-width; y: 0px; width: max(0px, root.width - self.x);",
         "x: root.side-width; y: 0px; width: max(0px, root.width - self.x - root.right-inset);"),
        ("x: root.width - self.width - 16px; y: World.arrived",
         "x: root.width - root.right-inset - self.width - 16px; y: World.arrived"),
        ("World.travel = root.reduce-motion || far == 0 ? 0ms : root.subtle-motion ? 260ms : min(1200ms, 420ms + 150ms * far);",
         "World.travel = root.reduce-motion || far != 1 || World.moving ? 0ms : 150ms;"),
        ("running: World.awake && !root.reduce-motion", "running: World.awake && !World.moving && !root.reduce-motion"),
    ])
    edit("controls/style.slint", [
        ("0ms : 260ms;", "0ms : 150ms;"),
        ("0ms : 30ms;", "0ms : 8ms;"),
    ])
    edit("pages/settings/state.slint", [
        ('motion-style: "lively";', 'motion-style: "subtle";'),
    ])
    from pathlib import Path
    (ui / "pages/skin.slint").write_text(Path(__file__).with_name("player.slint").read_text())
    edit("host/library.slint", [("export global LibraryState {", """export struct SkinThumb {
    id: string,
    name: string,
    meta: string,
    preview: image,
    fav: bool,
    equipped: bool,
}

export global LibraryState {"""),
        ("    callback choose();", """    callback choose();
    callback pick-skin();
    callback profile-page();
    callback skins(string);
    callback skin-browse(string, int);
    callback skin-pick(string, string);
    in-out property<string> profile-name;
    in-out property<string> profile-status;
    in-out property<image> skin-front;
    in-out property<image> skin-back;
    in-out property<string> skin-error;
    in-out property<[SkinThumb]> skin-items: [];
    in-out property<string> skin-section: "Catalog";
    in-out property<int> skin-page: 0;
    in-out property<bool> skin-has-more: false;
    in-out property<bool> skin-loading: false;
    in-out property<string> skin-selected-id: "";
    in-out property<string> skin-selected-name: "";
    in-out property<string> skin-gallery-note: "";""")])
    edit("app.slint", [
        ('export { LibraryState } from "host/library.slint";', 'export { LibraryState, SkinThumb } from "host/library.slint";'),
        ('        World.goal = World.screen(root.route);\n        root.last-route = root.route;',
         '        World.goal = World.screen(root.route);\n        root.last-route = root.route;\n        if root.route == "skin" && LibraryState.skin-items.length == 0 && !LibraryState.skin-loading { LibraryState.skin-browse(LibraryState.skin-section, 0); }'),
        ('skin-page := SkinPage { visible: root.shows("skin"); y: root.hang("skin"); width: parent.width; height: parent.height; }',
         '''skin-page := SkinPage {
            visible: root.shows("skin"); y: root.hang("skin");
            x: max(0px, root.width * 5 / 34 - root.side-width);
            width: max(0px, parent.width - self.x - max(0px, root.width * 2 / 34 - root.right-inset));
            height: parent.height;
         }'''),
    ])
    edit("chrome/side.slint", [
        ("text: root.label; color: root.on || area.has-hover ? Tokens.ink : Tokens.muted; font-size: 18px; font-weight: 700;",
         "text: root.label; color: root.on || area.has-hover ? Tokens.ink : Tokens.muted; font-size: 18px; font-weight: 700;"),
        ("x: root.text-x; width: parent.width - self.x - 34px; height: parent.height;",
         "x: root.text-x; width: parent.width - self.x - 16px; height: parent.height;"),
        ("property<length> row-h: 55px;\n    property<length> top: 88px;", "property<length> row-h: 46px;\n    property<length> top: 72px;"),
        ('Image { x: 15px; y: 10px; width: 42px; height: 42px; source: @image-url("vortex-swirl.png"); colorize: Tokens.ink; image-fit: contain; }\n        Text { x: 70px; y: 0px; height: parent.height; text: "VortexMC"; font-size: 24px; font-weight: 900; color: Tokens.ink; vertical-alignment: center; }',
         'Image { x: 8px; y: 13px; width: 36px; height: 36px; source: @image-url("vortex-swirl.png"); colorize: Tokens.ink; image-fit: contain; }\n        Text { x: 52px; y: 0px; height: parent.height; text: "VortexMC"; font-size: 22px; font-weight: 900; color: Tokens.ink; vertical-alignment: center; }'),
        ("x: 76px; y: root.slot-y + 2px; width: parent.width - 76px - 17px; height: 51px;", "x: 68px; y: root.slot-y + 2px; width: parent.width - 68px - 12px; height: 42px;"),
        ("x: 76px; y: 2px; width: parent.width - 76px - 17px; height: 51px;", "x: 68px; y: 2px; width: parent.width - 68px - 12px; height: 42px;"),
        ("text: root.level(tab.id);", 'text: "";'),
        ("x: 25px; y: 0px; width: 38px; height: parent.height; clip: true;", "x: 20px; y: 5px; width: 36px; height: parent.height - 10px; clip: true; border-radius: 10px;"),
        ("width: 38px; height: root.row-h; source: World.map;", "x: 0px; y: 0px; width: parent.width; height: parent.height; source: World.map;"),
        ("source-clip-y: root.slice(tab.id); source-clip-height: 304;", "source-clip-y: root.slice(tab.id) + 76; source-clip-height: 152;"),
        ("x: 21px; y: root.slot-y; width: 46px; height: root.row-h; border-radius: 14px;",
         "x: 16px; y: root.slot-y + 1px; width: 44px; height: root.row-h - 2px; border-radius: 12px;"),
        ("size: 45px; x: 7px;", "size: 36px; x: 10px;"),
        ("x: 20px; y: parent.height - 60px; height: 47px; width: parent.width - 40px; spacing: 6px; alignment: start;",
         "x: 12px; y: parent.height - 56px; height: 47px; width: parent.width - 24px; spacing: 0px; alignment: space-between;"),
    ])
    (ui / "widgets/scroll.slint").write_text("""import { ControlStyle } from "../controls/style.slint";

export component BouncyScroll inherits Rectangle {
    in property<length> content-width: root.width;
    in property<length> content-height: 800px;
    in-out property<length> content-y <=> flick.viewport-y;
    in property<bool> interactive: true;
    in property<bool> disabled: false;
    in property<length> max-pull: 24px;
    out property<length> max-scroll: max(0px, root.content-height - root.height);
    out property<length> drawn-y: flick.viewport-y;

    public pure function sees(y: length, h: length) -> bool {
        y + h > -flick.viewport-y - 300px && y < root.height - flick.viewport-y + 300px
    }

    property<length> clamp-y: max(-root.max-scroll, min(0px, flick.viewport-y));
    property<length> thumb-len: max(28px, (root.height - 8px) * min(1, root.height / max(1px, root.content-height)));
    property<length> thumb-y: root.max-scroll <= 0px ? 0px : (-root.clamp-y / root.max-scroll) * (root.height - 8px - root.thumb-len);

    changed max-scroll => {
        if flick.viewport-y < -root.max-scroll {
            flick.viewport-y = -root.max-scroll;
        }
    }

    clip: true;
    background: transparent;

    flick := Flickable {
        width: parent.width;
        height: parent.height;
        viewport-width: max(self.width, root.content-width);
        viewport-height: max(self.height, root.content-height);
        interactive: root.interactive && !root.disabled;
        changed viewport-y => {
            bar-timer.restart();
        }
        @children
    }

    bar-timer := Timer {
        interval: 800ms;
        triggered => { self.running = false; }
    }

    thumb := Rectangle {
        x: parent.width - self.width - 3px;
        y: 4px + root.thumb-y;
        width: 4px;
        height: root.thumb-len;
        border-radius: self.width / 2;
        background: #FFFFFF59;
        opacity: (root.max-scroll > 0px && bar-timer.running) ? 1 : 0;
        animate opacity { duration: ControlStyle.fast; easing: ControlStyle.ease; }
    }

    opacity: root.disabled ? 0.55 : 1;
}
""", encoding="utf-8")
    edit("host/horizon.slint", [
        ('import { NewInstanceState } from "new_instance.slint";', 'import { LibraryState } from "library.slint";'),
        ('NewInstanceState.show-horizon();', 'LibraryState.create-name = ""; LibraryState.create-loader = "horizon"; LibraryState.create-open = true;'),
    ])
    edit("pages/horizon.slint", [
        ("property<bool> step-1-done: root.builds.length > 0;", "property<bool> step-1-done: root.tools-done;"),
        ("property<bool> builds-installed: root.builds.length > 0;", "property<bool> builds-installed: root.tools-done;"),
        ('"Open Accounts"', '"View profile"'),
        ('"Horizon is not set up"', '"Horizon needs the ARM64 build"'),
        ('"It runs Minecraft natively, without Java. Setup needs about 2 GB."', '"Use the ARM64 developer APK on a compatible phone."'),
        ('"Set up Horizon"', '"Details"'),
        ('root.instance-name + " needs a build"', 'root.instance-name + " needs resources"'),
        ('"Prepare the game files before you launch."', '"Play downloads and verifies game resources on this device."'),
        ('"Prepare game"', '"Prepare and play"'),
    ])
    # Retain the desktop steps, action bar and instance card. The packaged
    # Android client has no desktop compiler, local server or build console.
    page = ui / "pages/horizon.slint"
    source = page.read_text()
    start = source.index("        tabs := Rectangle {")
    end = source.index("        HorizonInstancesCard {",start)
    tail = source.index("        HorizonServerCard {",end)
    source = source[:start] + '''        HorizonTab {
            x: 20px; y: 20px; height: 47px; label: "Engine"; chosen: root.active-view == "builds";
            clicked => { root.active-view = "builds"; }
        }
        HorizonTab {
            x: 174px; y: 20px; height: 47px; label: "Instances"; chosen: root.active-view == "instances";
            clicked => { root.active-view = "instances"; }
        }
        if root.active-view == "builds": Rectangle {
            x: 30px; y: 102px; width: parent.width - 60px; height: parent.height - 120px;
            Text { x: 0px; y: 0px; text: "Horizon 26.3"; font-size: 34px; font-weight: 850; color: Tokens.ink; }
            Text { y: 62px; width: parent.width; wrap: word-wrap; color: Tokens.muted; font-size: 22px;
                text: root.tools-done ? "The ARM64 engine is included with this developer build. Update VortexMC to update the engine." : "The native engine requires the ARM64 developer APK. This emulator can manage instances."; }
            Text { y: 168px; width: parent.width; wrap: word-wrap; color: Tokens.ink; font-size: 21px;
                text: root.instances.length == 0 ? "Create a Horizon instance and press Play to prepare it. You can also import existing resources and compatible .hmod files from Manage." : root.notice; }
            HorizontalLayout {
                x: 0px; y: 282px; width: parent.width; height: 48px; spacing: 10px; alignment: start;
                Chip { text: "New instance"; accent: true; clicked => { root.new-instance(); } }
                if root.instances.length > 0: Chip { text: "Manage instance"; clicked => { root.open-instance(root.chosen-id); } }
            }
        }
''' + source[end:tail] + "    }\n}\n"
    source = source.replace("min(1536px, root.width - 38px)", "root.width - 38px")
    source = source.replace("""    Chip {
        x: root.right-edge - self.width; y: 84px; height: 47px;
        text: root.update-available ? root.update-label : "Check for new build";
        icon: Icons.refresh-cw;
        enabled: !root.busy;
        clicked => { if root.update-available { root.install-update(); } else { root.check-update(); } }
    }""", "")
    source = source.replace('return "Install a managed build";','return "Requires ARM64";')
    source = source.replace('return root.base-build-version == "" ? root.base-build-title : root.base-build-title + " for " + root.base-build-version;', 'return "Horizon 26.3 · ARM64";')
    source = source.replace('"Install the tools Horizon needs"', '"Requires the ARM64 APK"')
    page.write_text(source)
    edit("pages/horizon.slint", [
        ("background: transparent;\n    caption := Text {", "border-radius: 24px; background: root.chosen ? Tokens.ink : transparent;\n    caption := Text {"),
    ])

    edit("tokens.slint", [
        ("out property<length> section-heading: 22px;", "out property<length> section-heading: 24px;"),
        ("out property<length> row-label: 19.5px;", "out property<length> row-label: 21.5px;"),
        ("out property<length> control-value: 17px;", "out property<length> control-value: 19px;"),
        ("out property<length> control-label: 15px;", "out property<length> control-label: 17px;"),
        ("out property<length> segment-label: 14px;", "out property<length> segment-label: 16px;"),
        ("out property<length> hint: 15px;", "out property<length> hint: 17px;"),
    ])

    edit("pages/home.slint", [
        ('IconTap { size: 71px; mark: 26px; solid: true; icon: Icons.folder-open; label: "Open folder"; tip-above: true; clicked => { root.open-folder(root.here.id); } }',
         'IconTap { size: 71px; mark: 26px; solid: true; icon: Icons.gamepad-2; label: "Controls & FPS"; tip-above: true; clicked => { root.open-folder(root.here.id); } }'),
        ('    if !root.some && !root.loading: Rectangle {\n        Scene {\n            isle: root.error-text != "" ? "lost" : "fresh"; size: 420px;',
         '    if !root.some && !root.loading: Rectangle {\n        y: 0px; height: max(0px, parent.height - 84px);\n        Scene {\n            isle: root.error-text != "" ? "lost" : "fresh"; size: min(320px, max(150px, (root.height - 350px) * 0.65));'),
    ])

    edit("pages/instances.slint", [
        ('["Open", "Settings", "Open folder", "Duplicate", "Remove"]',
         '["Open", "Settings", "Controls & FPS", "Duplicate", "Remove"]'),
        ('property<length> isle-size: min(252px, root.col-w * 0.64);',
         'property<length> isle-size: min(210px, min(root.col-w * 0.64, max(112px, (root.bar-y - 200px) * 0.65)));'),
        ('property<length> row-h: 430px * root.scale;\n    property<length> grid-top: 76px * root.scale;',
         'property<length> row-h: max(root.isle-size * 1.48 + 58px, 240px);\n    property<length> grid-top: 16px;'),
        ('isles := BouncyScroll {\n        x: 0px; y: 0px; width: root.width; height: root.grid-h;',
         'isles := BouncyScroll {\n        x: 0px; y: 152px; width: root.width; height: max(0px, root.bar-y - 156px);'),
        ('opacity: clamp((self.y + self.height + isles.drawn-y - 120px) / 90px, 0, 1);',
         'opacity: 1;'),
        ('if !root.loading && root.instances.length == 0 && root.error-message != "": Scene {\n        x: root.left; y: 0px; width: root.content-w; height: root.grid-h;',
         'if !root.loading && root.instances.length == 0 && root.error-message != "": Scene {\n        x: root.left; y: 160px; width: root.content-w; height: max(0px, root.height - 176px); size: min(230px, max(140px, (root.height - 390px) * 0.65));'),
        ('if !root.loading && root.instances.length == 0 && root.error-message == "" && root.query == "" && root.filter-index == 0: Scene {\n        x: root.left; y: 0px; width: root.content-w; height: root.grid-h;',
         'if !root.loading && root.instances.length == 0 && root.error-message == "" && root.query == "" && root.filter-index == 0: Scene {\n        x: root.left; y: 160px; width: root.content-w; height: max(0px, root.height - 176px); size: min(230px, max(140px, (root.height - 390px) * 0.65));'),
        ('if !root.loading && root.instances.length == 0 && root.error-message == "" && (root.query != "" || root.filter-index != 0): Scene {\n        x: root.left; y: 0px; width: root.content-w; height: root.grid-h;',
         'if !root.loading && root.instances.length == 0 && root.error-message == "" && (root.query != "" || root.filter-index != 0): Scene {\n        x: root.left; y: 160px; width: root.content-w; height: max(0px, root.height - 176px); size: min(230px, max(140px, (root.height - 390px) * 0.65));'),
    ])

    edit("pages/accounts.slint", [
        ('''    if root.menu-open: ContextMenu {
        x: 160px; y: 962px - self.height - 8px;
        items: ["Sign out", "Remove account", "Change skin"];
        disabled-index: root.skin-disabled;
        chosen(i) => {
            root.menu-open = false;
            if i == 0 { root.sign-out(root.chosen-id); }
            if i == 1 { root.request-remove(root.chosen-id); }
            if i == 2 { root.change-skin(root.chosen-id); }
        }
    }''',
         '''    if root.menu-open && root.chosen-provider == "Offline": ContextMenu {
        x: 160px; y: 962px - self.height - 8px;
        items: ["Change skin"];
        disabled-index: -1;
        chosen(i) => {
            root.menu-open = false;
            if i == 0 { root.change-skin(root.chosen-id); }
        }
    }
    if root.menu-open && root.chosen-provider != "Offline": ContextMenu {
        x: 160px; y: 962px - self.height - 8px;
        items: ["Sign out", "Remove account", "Change skin"];
        disabled-index: root.skin-disabled;
        chosen(i) => {
            root.menu-open = false;
            if i == 0 { root.sign-out(root.chosen-id); }
            if i == 1 { root.request-remove(root.chosen-id); }
            if i == 2 { root.change-skin(root.chosen-id); }
        }
    }'''),
    ])

    edit("pages/settings.slint", [
        ('property<length> panel-x: 359px;\n    property<length> panel-w: max(0px, root.width - 50px - root.panel-x);\n    property<length> panel-h: max(480px, root.height - 127px);',
         'property<length> nav-w: clamp(root.width * 0.24, 200px, 296px);\n    property<length> panel-x: root.nav-w + 28px;\n    property<length> panel-w: max(0px, root.width - 20px - root.panel-x);\n    property<length> panel-h: max(360px, root.height - 104px);'),
        ('i == 0 ? 840px : i == 2 ? 380px : i == 3 ? 468px : i == 4 ? 508px\n            : i == 5 ? 560px - (SettingsMoreState.tray-supported ? 0px : 184px)\n            : i == 6 ? 96px + max(1, SettingsMoreState.java-names.length) * 80px\n            : i == 7 ? 200px : i == 8 ? 728px : i == 9 ? 580px : i == 10 ? 380px : i == 11 ? 510px : 0px',
         'i == 0 ? 644px : i == 2 ? 380px : i == 3 ? 468px : i == 4 ? 508px\n            : i == 5 ? 596px\n            : i == 6 ? 196px + max(1, SettingsMoreState.java-names.length) * 80px\n            : i == 7 ? 240px : i == 8 ? 740px : i == 9 ? 610px : i == 10 ? 410px : i == 11 ? 510px : 0px'),
        ('x: 40px; y: 27px; width: 290px; height: 53px; border-radius: 26px; background: Tokens.glass;',
         'x: 16px; y: 20px; width: root.nav-w; height: 50px; border-radius: 25px; background: Tokens.glass;'),
        ('''    sheet := Rectangle {
        x: 40px; y: 97px; width: 290px; height: min(625px, max(0px, root.height - 127px)); border-radius: 30px; background: Tokens.glass;
        // The light pill slides to the chosen section.
        Rectangle {
            x: 11px; y: 11px + root.current * 50px; width: 268px; height: 46px; border-radius: 23px; background: Tokens.ink;
            animate y { duration: ControlStyle.normal; easing: ControlStyle.spring; }
        }
        for name[i] in root.names: Rectangle {
            x: 11px; y: 11px + i * 50px; width: 268px; height: 46px; border-radius: 23px;
            background: sec-area.has-hover && root.current != i ? Tokens.fill : transparent;
            animate background { duration: ControlStyle.fast; easing: ControlStyle.ease; }
            Image {
                x: 16px; y: (parent.height - 20px) / 2 + (sec-area.pressed ? 1.5px : 0px); width: 20px; height: 20px;
                colorize: root.current == i ? Tokens.base : Tokens.muted;
                source: i == 0 ? Icons.palette : i == 1 ? Icons.image : i == 2 ? Icons.sparkles : i == 3 ? Icons.house
                    : i == 4 ? Icons.panel-left : i == 5 ? Icons.sliders-horizontal : i == 6 ? Icons.cpu : i == 7 ? Icons.download
                    : i == 8 ? Icons.hard-drive : i == 9 ? Icons.shield : i == 10 ? Icons.refresh-bold : Icons.info;
            }
            Text {
                x: 52px; y: sec-area.pressed ? 1.5px : 0px; width: parent.width - 64px; height: parent.height; text: name;
                color: root.current == i ? Tokens.base : Tokens.ink; font-size: 18px; font-weight: root.current == i ? 800 : 700;
                vertical-alignment: center; overflow: elide;
            }
            sec-area := TouchArea { mouse-cursor: pointer; clicked => { root.select(i); } }
        }
    }''',
         '''    sheet := Rectangle {
        x: 16px; y: 84px; width: root.nav-w; height: max(280px, root.height - 104px); border-radius: 28px; background: Tokens.glass; clip: true;
        BouncyScroll {
            x: 0px; y: 8px; width: parent.width; height: parent.height - 16px;
            content-height: root.names.length * 48px + 12px;
            Rectangle {
                x: 11px; y: 4px + root.current * 48px; width: parent.width - 22px; height: 44px; border-radius: 22px; background: Tokens.ink;
                animate y { duration: ControlStyle.normal; easing: ControlStyle.spring; }
            }
            for name[i] in root.names: Rectangle {
                x: 11px; y: 4px + i * 48px; width: parent.width - 22px; height: 44px; border-radius: 22px;
                background: sec-area.has-hover && root.current != i ? Tokens.fill : transparent;
                animate background { duration: ControlStyle.fast; easing: ControlStyle.ease; }
                Image {
                    x: 16px; y: (parent.height - 20px) / 2 + (sec-area.pressed ? 1.5px : 0px); width: 20px; height: 20px;
                    colorize: root.current == i ? Tokens.base : Tokens.muted;
                    source: i == 0 ? Icons.palette : i == 1 ? Icons.image : i == 2 ? Icons.sparkles : i == 3 ? Icons.house
                        : i == 4 ? Icons.panel-left : i == 5 ? Icons.sliders-horizontal : i == 6 ? Icons.cpu : i == 7 ? Icons.download
                        : i == 8 ? Icons.hard-drive : i == 9 ? Icons.shield : i == 10 ? Icons.refresh-bold : Icons.info;
                }
                Text {
                    x: 50px; y: sec-area.pressed ? 1.5px : 0px; width: parent.width - 62px; height: parent.height; text: name;
                    color: root.current == i ? Tokens.base : Tokens.ink; font-size: 17.5px; font-weight: root.current == i ? 800 : 700;
                    vertical-alignment: center; overflow: elide;
                }
                sec-area := TouchArea { mouse-cursor: pointer; clicked => { root.select(i); } }
            }
        }
    }'''),
        ('x: root.panel-x; y: 97px; width: root.panel-w; height: root.panel-h; border-radius: 30px; background: Tokens.glass; clip: true;',
         'x: root.panel-x; y: 84px; width: root.panel-w; height: root.panel-h; border-radius: 28px; background: Tokens.glass; clip: true;'),
    ])

    edit("pages/settings/look.slint", [
        ('''    SetRow {
        y: 552px; width: parent.width; label: "Your themes"; hint: "Save this look, share it, or bring one in";
        HorizontalLayout {
            x: 0px; y: (parent.height - 47px) / 2; width: parent.width - 4px; height: 47px; alignment: end; spacing: 8px;
            Chip { text: "Save look"; icon: Icons.save; quiet: true; clicked => { root.action("save_preset", SettingsState.theme-name); } }
            Chip { text: "Import"; icon: Icons.download; quiet: true; clicked => { root.action("import_preset", ""); } }
            Chip { text: "Share"; icon: Icons.upload; quiet: true; clicked => { root.action("export_preset", SettingsState.theme-name); } }
            Chip { text: "Folder"; icon: Icons.folder-open; quiet: true; clicked => { root.action("open_presets_folder", ""); } }
        }
    }
    SetRow {
        y: 644px; width: parent.width; label: "Theme name"; hint: "Used when you save or share this look";
        TextField {
            x: parent.width - 260px - 4px; y: (parent.height - 40px) / 2; width: 260px; height: 40px;
            placeholder: "My look"; text <=> SettingsState.theme-name;
            edited(value) => { root.changed("appearance.theme_name", value); }
        }
    }
    SetRow {
        y: 736px; width: parent.width; label: "Start over"; hint: "Puts everything above back, except your saved themes"; last: true;''',
         '''    SetRow {
        y: 552px; width: parent.width; label: "Start over"; hint: "Puts accent, blur, opacity and theme back to defaults"; last: true;'''),
    ])

    edit("pages/settings/wallpapers.slint", [
        ('property<int> columns: 4;', 'property<int> columns: 2;'),
        ('''    SetRow {
        y: 92px; width: parent.width; label: "Your own pictures"; hint: "JPG or PNG, 1920 by 1080 or larger"; last: true;
        Chip { x: parent.width - self.width - 4px; y: (parent.height - 47px) / 2; text: "Add image"; icon: Icons.plus; quiet: true; clicked => { root.action("add_wallpaper", ""); } }
    }''', ''),
        ('if SettingsState.wallpaper-ids.length > 0: BouncyScroll {\n        x: 0px; y: 184px; width: parent.width; height: parent.height - 184px;',
         'if SettingsState.wallpaper-ids.length > 0: BouncyScroll {\n        x: 0px; y: 100px; width: parent.width; height: parent.height - 100px;'),
    ])

    edit("pages/settings_more/state.slint", [
        ('in-out property<bool> cfg-prefetch: false;',
         'in-out property<bool> cfg-prefetch: false;\n    in-out property<bool> cfg-fps-bypass: false;\n    in-out property<bool> cfg-show-fps: true;\n    in-out property<bool> cfg-double-swipe: true;\n    in-out property<bool> cfg-gamepad-hide: true;'),
    ])

    (ui / "pages/settings_more/launcher.slint").write_text("""import { SetRow as Row, SetSwitch } from "../settings/row.slint";
import { SettingsMoreState } from "state.slint";
import { Chip } from "../../controls/kit.slint";
import { Icons } from "../../icons/icons.slint";

// Android Launcher & Controls section (replaces desktop-only Discord RPC and system tray rows).
export component LauncherSection inherits Rectangle {
    callback setting-changed(string, string);
    background: transparent;
    Row {
        y: 0px; width: parent.width; label: "Controls, FPS & resolution"; hint: "Touch layouts, opacity, scale, FPS cap and Java resolution";
        Chip { x: parent.width - self.width - 4px; y: (parent.height - 47px) / 2; text: "Configure"; icon: Icons.gamepad-2; accent: true; clicked => { SettingsMoreState.action-requested("controls"); } }
    }
    Row {
        y: 92px; width: parent.width; label: "Bypass 120 FPS cap (Uncapped)"; hint: "Disable VSync and SurfaceFlinger cap for >120 FPS";
        SetSwitch { x: parent.width - self.width - 4px; y: (parent.height - self.height) / 2; checked <=> SettingsMoreState.cfg-fps-bypass; toggled(v) => { root.setting-changed("android.fps_bypass", v ? "true" : "false"); } }
    }
    Row {
        y: 184px; width: parent.width; label: "Show FPS counter"; hint: "Display live FPS pill in Java and Horizon";
        SetSwitch { x: parent.width - self.width - 4px; y: (parent.height - self.height) / 2; checked <=> SettingsMoreState.cfg-show-fps; toggled(v) => { root.setting-changed("android.fps", v ? "true" : "false"); } }
    }
    Row {
        y: 276px; width: parent.width; label: "Double-swipe guard"; hint: "Require two swipes to leave the game or pull notification shade";
        SetSwitch { x: parent.width - self.width - 4px; y: (parent.height - self.height) / 2; checked <=> SettingsMoreState.cfg-double-swipe; toggled(v) => { root.setting-changed("android.double_swipe", v ? "true" : "false"); } }
    }
    Row {
        y: 368px; width: parent.width; label: "Auto-hide touch UI with gamepad"; hint: "Hide on-screen buttons when a physical controller is connected";
        SetSwitch { x: parent.width - self.width - 4px; y: (parent.height - self.height) / 2; checked <=> SettingsMoreState.cfg-gamepad-hide; toggled(v) => { root.setting-changed("android.gamepad_hide", v ? "true" : "false"); } }
    }
    Row {
        y: 460px; width: parent.width; label: "Get version lists early"; hint: "Makes new instances quicker to create"; last: true;
        SetSwitch { x: parent.width - self.width - 4px; y: (parent.height - self.height) / 2; checked <=> SettingsMoreState.cfg-prefetch; toggled(v) => { root.setting-changed("launcher.prefetch", v ? "true" : "false"); } }
    }
}
""", encoding="utf-8")

    edit("pages/logs/viewer.slint", [
        ('''                Button {
                    label: root.game ? "Export" : "Open logs folder"; kind: "secondary";
                    width: root.game ? 110px : 170px; height: 40px;
                    clicked => { LogViewerState.export(); }
                }
                if root.game: Button {
                    label: "Open folder"; kind: "secondary"; width: 130px; height: 40px;
                    clicked => { LogViewerState.open-folder(); }
                }''',
         '''                Button {
                    label: "Copy / Share"; kind: "secondary";
                    width: 148px; height: 40px;
                    clicked => { LogViewerState.export(); }
                }'''),
    ])

    edit("pages/instance_more/saves.slint", [
        ('in property<string> header-label: root.section == "Worlds" || root.section == "Screenshots" ? "Open folder" : root.section == "Servers" ? "Add server" : "Create backup";',
         'in property<string> header-label: root.section == "Worlds" ? "Backup Worlds" : root.section == "Screenshots" ? "Refresh" : root.section == "Servers" ? "Add server" : "Create backup";'),
        ('in property<[string]> menu-actions: root.section == "Worlds" ? ["Copy to…", "Move to…", "Open folder", "Delete"] : root.section == "Screenshots" ? ["Save as…", "Delete"] : root.section == "Servers" ? ["Edit", "Remove"] : ["Open folder", "Delete"];',
         'in property<[string]> menu-actions: root.section == "Worlds" ? ["Back up", "Delete"] : root.section == "Screenshots" ? ["Delete"] : root.section == "Servers" ? ["Edit", "Remove"] : ["Restore", "Delete"];'),
    ])

    edit("pages/instance.slint", [
        ('    out property<length> panel-x: max(330px, root.width - 1104px);\n'
         '    out property<length> panel-w: root.width - root.panel-x - 18px;\n'
         '    property<length> panel-y: 92px;\n'
         '    property<length> panel-h: max(0px, root.height - root.panel-y - 18px);',
         '    out property<length> panel-x: clamp(root.width * 0.28, 250px, 410px);\n'
         '    out property<length> panel-w: max(0px, root.width - root.panel-x - 16px);\n'
         '    property<length> panel-y: 84px;\n'
         '    property<length> panel-h: max(0px, root.height - root.panel-y - 16px);'),
        ('    property<length> tabs-gap: max(0px, (root.panel-w - 28px - 988px) / 9);',
         '    property<length> tabs-strip-w: max(0px, root.panel-w - 28px);\n'
         '    property<length> tabs-content-w: max(root.tabs-strip-w, 988px);\n'
         '    property<length> tabs-gap: max(0px, (root.tabs-content-w - 988px) / 9);'),
        ('function slot-x(i: int) -> length { return 14px + root.slots[i].x0 + i * root.tabs-gap; }',
         'function slot-x(i: int) -> length { return root.slots[i].x0 + i * root.tabs-gap; }'),
        ('''    property<length> hero-cx: 270px * root.wx;
    property<length> hero-w: round(480px * root.sc / 1phx) * 1phx;
    property<bool> still: ControlStyle.reduced-motion || SettingsState.lite || SettingsState.motion-style == "subtle";
    hub := Floating {
        property<length> size: root.hero-w;
        width: self.size; height: isle.height;
        x: round((root.hero-cx - self.size / 2) / 1phx) * 1phx;
        y: round((665px * root.wy - isle.height) / 1phx) * 1phx + self.lift;''',
         '''    property<length> hero-col-w: root.panel-x - 16px;
    property<length> hero-cx: root.hero-col-w / 2;
    property<length> hero-w: round(min(root.hero-col-w - 32px, root.height * 0.42) / 1phx) * 1phx;
    property<length> actions-y: root.height - 64px;
    property<length> play-y: root.actions-y - 76px;
    property<length> sub-y: root.play-y - 30px;
    property<length> title-y: root.sub-y - 52px;
    property<bool> still: ControlStyle.reduced-motion || SettingsState.lite || SettingsState.motion-style == "subtle";
    hub := Floating {
        property<length> size: root.hero-w;
        width: self.size; height: isle.height;
        x: round((root.hero-cx - self.size / 2) / 1phx) * 1phx;
        y: round(max(16px, root.title-y - isle.height - 8px) / 1phx) * 1phx + self.lift;'''),
        ('''    SkyText {
        x: round((root.hero-cx - root.hero-w / 2) / 1phx) * 1phx; y: round(664px * root.wy / 1phx) * 1phx; width: root.hero-w; height: 96px;
        text: root.instance-name; weight: 900; align: center; depth: 0.3;
        size: root.name-len <= 10 ? 53px : root.name-len <= 14 ? 43px : root.name-len <= 20 ? 35px : 29px;
    }
    SkyText {
        x: round((root.hero-cx - root.hero-w / 2) / 1phx) * 1phx; y: round(754px * root.wy / 1phx) * 1phx; width: root.hero-w; height: 28px;
        text: (root.loader == "" ? "" : root.loader + " ") + root.minecraft-version
            + (root.last-played == "" ? ", not played yet" : ", last opened " + root.last-played);
        size: 18px; weight: 700; align: center;
    }
    // The big action: Play, Stop, Preparing (busy) or Repair, from the Play flow.
    PlayPill {
        x: round((root.hero-cx - 161px) / 1phx) * 1phx; y: round(805px * root.wy / 1phx) * 1phx;
        width: 322px; height: 84px; text-size: 36px;
        kind: root.play-kind; label: root.play-label; progress: -1;
        play => { root.launch-instance(); }
        stop => { root.stop-instance(); }
    }
    HorizontalLayout {
        x: round((root.hero-cx - self.preferred-width / 2) / 1phx) * 1phx; y: round(905px * root.wy / 1phx) * 1phx;
        height: 52px; spacing: 11px; alignment: start;
        Chip { text: "Logs"; icon: Icons.terminal; clicked => { root.open-log(); } }
        Chip { text: "Change version"; icon: Icons.git-branch; clicked => { root.navigate-content("mods"); root.navigate-tab("content"); } }
        more-tap := IconTap { size: 48px; mark: 20px; solid: true; icon: Icons.ellipsis; label: "More actions"; tip: false;
            clicked => { root.more-open = !root.more-open; } }
    }
    // A line for a save that failed, under the hero, so nothing about the page goes quiet when it fails.
    if root.save-error != "": Text {
        x: round((root.hero-cx - root.hero-w / 2) / 1phx) * 1phx; y: round(964px * root.wy / 1phx) * 1phx; width: root.hero-w; height: 22px;
        text: root.save-error; color: Tokens.error; font-size: 15px; horizontal-alignment: center; overflow: elide;
    }''',
         '''    SkyText {
        x: 10px; y: root.title-y; width: root.hero-col-w - 20px; height: 50px;
        text: root.instance-name; weight: 900; align: center; depth: 0.3;
        size: root.name-len <= 10 ? 38px : root.name-len <= 14 ? 32px : root.name-len <= 20 ? 26px : 22px;
    }
    SkyText {
        x: 10px; y: root.sub-y; width: root.hero-col-w - 20px; height: 24px;
        text: (root.loader == "" ? "" : root.loader + " ") + root.minecraft-version
            + (root.last-played == "" ? ", not played yet" : ", last opened " + root.last-played);
        size: 14.5px; weight: 700; align: center;
    }
    // The big action: Play, Stop, Preparing (busy) or Repair, from the Play flow.
    PlayPill {
        x: round((root.hero-cx - min(256px, root.hero-col-w - 32px) / 2) / 1phx) * 1phx; y: root.play-y;
        width: min(256px, root.hero-col-w - 32px); height: 64px; text-size: 28px;
        kind: root.play-kind; label: root.play-label; progress: -1;
        play => { root.launch-instance(); }
        stop => { root.stop-instance(); }
    }
    HorizontalLayout {
        x: round((root.hero-cx - self.preferred-width / 2) / 1phx) * 1phx; y: root.actions-y;
        height: 44px; spacing: 8px; alignment: start;
        Chip { height: 44px; size: 15px; text: "Logs"; icon: Icons.terminal; clicked => { root.open-log(); } }
        Chip { height: 44px; size: 15px; text: "Version"; icon: Icons.git-branch; clicked => { root.navigate-content("mods"); root.navigate-tab("content"); } }
        more-tap := IconTap { size: 44px; mark: 18px; solid: true; icon: Icons.ellipsis; label: "More actions"; tip: false;
            clicked => { root.more-open = !root.more-open; } }
    }
    // A line for a save that failed, under the hero, so nothing about the page goes quiet when it fails.
    if root.save-error != "": Text {
        x: 10px; y: root.height - 20px; width: root.hero-col-w - 20px; height: 18px;
        text: root.save-error; color: Tokens.error; font-size: 13px; horizontal-alignment: center; overflow: elide;
    }'''),
        ('''    // The light pill slides to the chosen tab.
    Rectangle {
        x: root.panel-x + root.slot-x(root.sel-index); y: root.panel-y + 14px;
        width: root.slots[root.sel-index].w; height: 48px; border-radius: 24px; background: Tokens.ink;
        animate x, width { duration: ControlStyle.slow; easing: ControlStyle.spring; }
    }
    for slot[i] in root.slots: Rectangle {
        x: root.panel-x + root.slot-x(i); y: root.panel-y + 14px; width: slot.w; height: 48px; border-radius: 24px;
        background: i == root.sel-index ? #00000000 : tab-area.has-hover ? Tokens.fill : #00000000;
        animate background { duration: ControlStyle.fast; easing: ControlStyle.ease; }
        Text {
            width: parent.width; height: parent.height; text: slot.label;
            color: i == root.sel-index ? Tokens.base : Tokens.ink;
            font-size: 17px; font-weight: 700; horizontal-alignment: center; vertical-alignment: center;
            animate color { duration: ControlStyle.fast; }
        }
        tab-area := TouchArea {
            width: parent.width; height: parent.height; mouse-cursor: pointer;
            accessible-role: button; accessible-label: slot.label;
            clicked => {
                root.more-open = false;
                if slot.id == "overview" || slot.id == "diagnostics" || slot.id == "settings" { root.navigate-tab(slot.id); }
                else if slot.id == "mods" || slot.id == "resource-packs" || slot.id == "shaders" { root.navigate-tab("content"); root.navigate-content(slot.id); }
                else { root.navigate-tab("saves"); root.navigate-more(slot.id == "saved-servers" ? "Servers" : slot.id == "worlds" ? "Worlds" : slot.id == "screenshots" ? "Screenshots" : "Backups"); }
            }
        }
    }''',
         '''    // The light pill slides to the chosen tab inside a horizontal strip clipped cleanly to the panel.
    Flickable {
        x: root.panel-x + 14px; y: root.panel-y + 12px; width: root.tabs-strip-w; height: 52px;
        content-width: root.tabs-content-w; content-height: 52px;
        interactive: root.tabs-content-w > root.tabs-strip-w;
        Rectangle {
            x: root.slot-x(root.sel-index); y: 2px;
            width: root.slots[root.sel-index].w; height: 48px; border-radius: 24px; background: Tokens.ink;
            animate x, width { duration: ControlStyle.slow; easing: ControlStyle.spring; }
        }
        for slot[i] in root.slots: Rectangle {
            x: root.slot-x(i); y: 2px; width: slot.w; height: 48px; border-radius: 24px;
            background: i == root.sel-index ? #00000000 : tab-area.has-hover ? Tokens.fill : #00000000;
            animate background { duration: ControlStyle.fast; easing: ControlStyle.ease; }
            Text {
                width: parent.width; height: parent.height; text: slot.label;
                color: i == root.sel-index ? Tokens.base : Tokens.ink;
                font-size: 16.5px; font-weight: 700; horizontal-alignment: center; vertical-alignment: center;
                animate color { duration: ControlStyle.fast; }
            }
            tab-area := TouchArea {
                width: parent.width; height: parent.height; mouse-cursor: pointer;
                accessible-role: button; accessible-label: slot.label;
                clicked => {
                    root.more-open = false;
                    if slot.id == "overview" { root.navigate-tab(slot.id); }
                    else if slot.id == "diagnostics" { root.navigate-more("Diagnostics"); root.navigate-tab("diagnostics"); }
                    else if slot.id == "settings" { root.navigate-more("Settings"); root.navigate-tab("settings"); }
                    else if slot.id == "mods" || slot.id == "resource-packs" || slot.id == "shaders" { root.navigate-tab("content"); root.navigate-content(slot.id); }
                    else { root.navigate-tab("saves"); root.navigate-more(slot.id == "saved-servers" ? "Servers" : slot.id == "worlds" ? "Worlds" : slot.id == "screenshots" ? "Screenshots" : "Backups"); }
                }
            }
        }
    }'''),
        ('open-diagnostics() => { root.navigate-tab("diagnostics"); }',
         'open-diagnostics() => { root.navigate-more("Diagnostics"); root.navigate-tab("diagnostics"); }'),
        ('items: ["Open folder", "Export pack", "Check for updates", "Settings"];',
         'items: ["Controls & FPS", "Backup Worlds", "Show Logs", "Settings"];'),
        ('else { root.navigate-tab("settings"); }',
         'else { root.navigate-more("Settings"); root.navigate-tab("settings"); }'),
    ])

    edit("pages/instance/content.slint", [
        ('? ["Open folder", "Change version", "Information", "Remove"]\n        : ["Open folder", "Information", "Remove"];',
         '? ["Toggle", "Change version", "Information", "Remove"]\n        : ["Toggle", "Information", "Remove"];'),
        ('if root.menu-labels[i] == "Open folder" { root.reveal-item(root.item-files[root.menu-index]); }',
         'if root.menu-labels[i] == "Toggle" { root.toggle-item(root.item-files[root.menu-index], !root.enabled(root.menu-index)); }'),
        ('''    SearchField {
        x: 0px; y: 0px; width: min(340px, max(120px, root.width - 230px)); height: 44px;
        placeholder: root.mods ? "Search installed mods" : root.selected-content == "shaders" ? "Search shaders" : "Search resource packs";
        text <=> root.item-query; edited(t) => { root.search-items(t); }
    }
    HorizontalLayout {
        x: 356px; y: 0px; height: 44px; spacing: 8px; alignment: start;
        visible: root.width >= 620px;
        for label[i] in (root.mods ? ["All", "Enabled", "Disabled", "Issues"] : ["All", "Enabled", "Disabled"]): Chip {
            text: label; quiet: true; on: root.filter == i; height: 44px;
            clicked => { root.filter = i; }
        }
    }
    Dropdown {
        x: root.width - 186px; y: 0px; width: 186px; height: 44px; value <=> root.sort; open <=> root.sort-open;
        options: root.mods ? ["Installed order", "Issues first", "Enabled first", "Disabled first"] : ["Installed order", "Enabled first", "Disabled first"];
        opened(opened) => { if opened { root.close-overlays(); } }
        z: root.sort-open ? 10 : 0;
    }

    // Row two: build controls on the left (Horizon), the actions of this tab on the right.
    if root.is-horizon: InstanceActionButton {
        x: 0px; y: 56px; width: 196px; height: 40px;
        label: root.horizon-controls-open ? "Hide build controls" : "Build controls";
        clicked => { root.horizon-controls-open = !root.horizon-controls-open; }
    }
    HorizontalLayout {
        x: 0px; y: 56px; width: parent.width; height: 40px; spacing: 8px; alignment: end;
        if root.filtered: InstanceActionButton { width: 80px; height: 40px; label: "Clear";
            clicked => { root.filter = 0; root.sort = "Installed order"; root.item-query = ""; root.search-items(""); } }
        if root.mods: InstanceActionButton { width: 176px; height: 40px;
            label: root.operation-state == "checking" ? "Checking…" : "Check for updates";
            disabled: root.operation-state != "" || root.list-state != "ready"; clicked => { root.check-updates(); } }
        InstanceActionButton { width: 128px; height: 40px; label: "Open folder"; clicked => { root.open-folder(); } }
        if root.mods: InstanceActionButton { width: 132px; height: 40px; label: "Export pack";
            disabled: root.list-state != "ready" || root.operation-state != ""; clicked => { root.export-content(); } }
        if !(root.is-nightly && root.mods): InstanceActionButton { width: 150px; height: 40px; primary: true;
            label: root.selected-content == "mods" ? "Add mods" : root.selected-content == "shaders" ? "Add shaders" : "Add packs";
            disabled: root.operation-state != ""; clicked => { root.add-content(); } }
    }''',
         '''    SearchField {
        x: 0px; y: 0px; width: root.width >= 680px ? min(220px, max(120px, root.width - 490px)) : max(120px, root.width - 180px); height: 44px;
        placeholder: root.mods ? "Search mods" : root.selected-content == "shaders" ? "Search shaders" : "Search packs";
        text <=> root.item-query; edited(t) => { root.search-items(t); }
    }
    HorizontalLayout {
        x: min(232px, max(132px, root.width - 478px)); y: 0px; height: 44px; spacing: 6px; alignment: start;
        visible: root.width >= 680px;
        for label[i] in (root.mods ? ["All", "Enabled", "Disabled", "Issues"] : ["All", "Enabled", "Disabled"]): Chip {
            text: label; quiet: true; on: root.filter == i; height: 44px; size: 15px;
            clicked => { root.filter = i; }
        }
    }
    Dropdown {
        width: min(172px, max(140px, root.width * 0.24));
        x: root.width - self.width; y: 0px; height: 44px; value <=> root.sort; open <=> root.sort-open;
        options: root.mods ? ["Installed order", "Issues first", "Enabled first", "Disabled first"] : ["Installed order", "Enabled first", "Disabled first"];
        opened(opened) => { if opened { root.close-overlays(); } }
        z: root.sort-open ? 10 : 0;
    }

    // Row two: build controls on the left (Horizon), the actions of this tab on the right.
    if root.is-horizon: InstanceActionButton {
        x: 0px; y: 56px; width: min(148px, max(116px, root.width * 0.20)); height: 40px;
        label: root.horizon-controls-open ? "Hide controls" : "Build controls";
        clicked => { root.horizon-controls-open = !root.horizon-controls-open; }
    }
    HorizontalLayout {
        x: root.is-horizon ? min(156px, max(124px, root.width * 0.21)) : 0px; y: 56px; width: root.is-horizon ? max(0px, parent.width - self.x) : parent.width; height: 40px; spacing: 6px; alignment: end;
        if root.filtered: InstanceActionButton { width: 64px; height: 40px; label: "Clear";
            clicked => { root.filter = 0; root.sort = "Installed order"; root.item-query = ""; root.search-items(""); } }
        if root.mods: InstanceActionButton { width: min(144px, max(112px, root.width * 0.20)); height: 40px;
            label: root.operation-state == "checking" ? "Checking…" : "Check updates";
            disabled: root.operation-state != "" || root.list-state != "ready"; clicked => { root.check-updates(); } }
        InstanceActionButton { width: min(144px, max(112px, root.width * 0.20)); height: 40px; label: "Controls & FPS"; clicked => { root.open-folder(); } }
        if root.mods: InstanceActionButton { width: 84px; height: 40px; label: "Export";
            disabled: root.list-state != "ready" || root.operation-state != ""; clicked => { root.export-content(); } }
        if !(root.is-nightly && root.mods): InstanceActionButton { width: min(116px, max(96px, root.width * 0.16)); height: 40px; primary: true;
            label: root.selected-content == "mods" ? "Add mods" : root.selected-content == "shaders" ? "Add shaders" : "Add packs";
            disabled: root.operation-state != ""; clicked => { root.add-content(); } }
    }'''),
    ])

    edit("pages/instance/mod_information.slint", [
        ('''    InstanceActionButton {
        x: 176px; y: parent.height - 56px; width: 140px; height: 44px; label: "Open folder"; visible: root.mod-state == "ready";
        clicked => { root.open-folder(); }
    }''', ''),
    ])

    edit("pages/settings_more/about.slint", [
        ('text: "Desktop launcher, made with Rust and Slint"', 'text: "Android launcher, made with Rust and Slint"'),
        ('label: "Application data"; hint: "Where VortexMC keeps its files";\n        Chip { x: parent.width - self.width - 4px; y: (parent.height - 47px) / 2; text: "Open folder"; icon: Icons.folder-open; quiet: true; clicked => { root.action-requested("open_folder:data"); } }',
         'label: "Touch Controls & FPS"; hint: "Bedrock layouts, opacity, scale, FPS & resolution";\n        Chip { x: parent.width - self.width - 4px; y: (parent.height - 47px) / 2; text: "Configure"; icon: Icons.gamepad-2; quiet: true; clicked => { root.action-requested("controls"); } }'),
    ])

    edit("chrome/command_palette.slint", [
        ('''    property<[JumpAction]> extras: [
        {label: "Settings", id: "settings", kind: "route"},
        {label: "Trash", id: "trash", kind: "route"},
        {label: "New instance", id: "", kind: "new"},
        {label: "Quick settings", id: "settings", kind: "panel"},
        {label: "Check for updates", id: "refresh", kind: "panel"}
    ];''',
         '''    property<[JumpAction]> extras: [
        {label: "Controls & FPS", id: "controls", kind: "android"},
        {label: "Logs & Crashes", id: "logs", kind: "android"},
        {label: "Settings", id: "settings", kind: "route"},
        {label: "Trash", id: "trash", kind: "route"},
        {label: "New instance", id: "", kind: "new"},
        {label: "Quick settings", id: "settings", kind: "panel"},
        {label: "Check for updates", id: "refresh", kind: "panel"}
    ];'''),
        ('else if item.kind == "new" { NewInstanceState.show(0, ""); }',
         'else if item.kind == "new" { NewInstanceState.show(0, ""); }\n        else if item.kind == "android" { if item.id == "logs" { Nav.open-panel("logs"); } else { Nav.open-panel("controls"); } }'),
    ])

    edit("pages/panels.slint", [
        ('    if root.drawn-panel == "downloads": DownloadsPanel {',
         '    if root.drawn-panel == "downloads": DownloadsPanel {\n        room-w: root.width - 32px; room-h: root.height - 108px;'),
        ('    if root.drawn-panel == "notifications": NotificationsPanel {',
         '    if root.drawn-panel == "notifications": NotificationsPanel {\n        room-w: root.width - 32px;'),
        ('    if root.drawn-panel == "refresh": RefreshMenu {',
         '    if root.drawn-panel == "refresh": RefreshMenu {\n        room-w: root.width - 32px;'),
    ])
    edit("pages/panels/notifications.slint", [
        ('    width: 520px;', '    in property<length> room-w: 520px;\n    width: min(520px, max(300px, root.room-w));'),
    ])
    edit("pages/panels/refresh_menu.slint", [
        ('    width: 420px;', '    in property<length> room-w: 420px;\n    width: min(420px, max(300px, root.room-w));'),
    ])

    edit("app.slint", [
        ('horizon-host := HorizonHost { visible: root.shows("horizon"); y: root.hang("horizon"); width: parent.width; height: parent.height; }',
         """horizon-host := HorizonHost {
                visible: root.shows("horizon"); y: root.hang("horizon");
                x: max(0px, root.width * 5 / 34 - root.side-width);
                width: max(0px, parent.width - self.x - max(0px, root.width * 2 / 34 - root.right-inset));
                height: parent.height;
            }"""),
    ])
