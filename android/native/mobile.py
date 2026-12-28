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
    property<length> rail-inset: max(76px, root.safe-area-insets.left + 8px);
    property<length> right-inset: root.safe-area-insets.right;
    property<length> side-width: 240px + root.rail-inset;"""),
        ("SideBar { x: World.arrived ? 16px", "SideBar { x: World.arrived ? root.rail-inset + 16px"),
        ("y: 16px; width: 266px; height: root.height - 32px;", "y: 16px; width: 228px; height: root.height - 32px;"),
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
    edit("host/library.slint", [("    callback choose();", """    callback choose();
    callback pick-skin();
    callback profile-page();
    callback skins(string);
    in-out property<string> profile-name;
    in-out property<string> profile-status;
    in-out property<image> skin-front;
    in-out property<image> skin-back;
    in-out property<string> skin-error;""")])
    edit("app.slint", [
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
            Chip { x: 0px; y: 282px; text: "New instance"; accent: true; clicked => { root.new-instance(); } }
            if root.instances.length > 0: Chip { x: 245px; y: 282px; text: "Manage instance"; clicked => { root.open-instance(root.chosen-id); } }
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
    ])

    edit("pages/instances.slint", [
        ('["Open", "Settings", "Open folder", "Duplicate", "Remove"]',
         '["Open", "Settings", "Controls & FPS", "Duplicate", "Remove"]'),
    ])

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
        ('items: ["Open folder", "Export pack", "Check for updates", "Settings"];',
         'items: ["Controls & FPS", "Backup Worlds", "Show Logs", "Settings"];'),
    ])

    edit("pages/instance/content.slint", [
        ('? ["Open folder", "Change version", "Information", "Remove"]\n        : ["Open folder", "Information", "Remove"];',
         '? ["Toggle", "Change version", "Information", "Remove"]\n        : ["Toggle", "Information", "Remove"];'),
        ('if root.menu-labels[i] == "Open folder" { root.reveal-item(root.item-files[root.menu-index]); }',
         'if root.menu-labels[i] == "Toggle" { root.toggle-item(root.item-files[root.menu-index], !root.enabled(root.menu-index)); }'),
        ('InstanceActionButton { width: 128px; height: 40px; label: "Open folder"; clicked => { root.open-folder(); } }',
         'InstanceActionButton { width: 152px; height: 40px; label: "Controls & FPS"; clicked => { root.open-folder(); } }'),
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

    edit("app.slint", [
        ('horizon-host := HorizonHost { visible: root.shows("horizon"); y: root.hang("horizon"); width: parent.width; height: parent.height; }',
         """horizon-host := HorizonHost {
                visible: root.shows("horizon"); y: root.hang("horizon");
                x: max(0px, root.width * 5 / 34 - root.side-width);
                width: max(0px, parent.width - self.x - max(0px, root.width * 2 / 34 - root.right-inset));
                height: parent.height;
            }"""),
    ])
