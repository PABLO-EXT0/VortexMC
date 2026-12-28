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
        ("property<length> side-width: 282px;", """// The user's front camera overlaps the left rail. Some OEMs report zero
    // while immersive, so reserve at least 80 design pixels plus the normal gap.
    property<length> rail-inset: max(80px, root.safe-area-insets.left);
    property<length> right-inset: root.safe-area-insets.right;
    property<length> side-width: 282px + root.rail-inset;"""),
        ("SideBar { x: World.arrived ? 16px", "SideBar { x: World.arrived ? root.rail-inset + 16px"),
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
        ("x: 25px; y: 0px; width: 38px; height: parent.height; clip: true;", "x: 25px; y: 5px; width: 38px; height: parent.height - 10px; clip: true; border-radius: 10px;"),
        ("width: 38px; height: root.row-h; source: World.map;", "x: 0px; y: 0px; width: parent.width; height: parent.height; source: World.map;"),
        ("source-clip-y: root.slice(tab.id); source-clip-height: 304;", "source-clip-y: root.slice(tab.id) + 76; source-clip-height: 152;"),
        ("size: 45px; x: 7px;", "size: 38px; x: 11px;"),
    ])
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
        ('"Prepare the game files before you launch."', '"Choose a prepared Android 26.3 resource folder."'),
        ('"Prepare game"', '"Import folder"'),
    ])
