"""Android instance library controls for a copied VortexMC Slint tree.

This adapter owns only Android UI wiring. The Rust host implements the
LibraryState callbacks and receives user-selected Storage Access Framework
folders; no desktop dialogs are opened from Android actions.
"""
from pathlib import Path


def _replace(path: Path, text: str, old: str, new: str, label: str) -> str:
    count = text.count(old)
    if count == 0 and new in text:
        return text
    if count != 1:
        raise ValueError(f"{path}: expected one {label} fragment, found {count}")
    return text.replace(old, new, 1)


def adapt(ui: Path) -> None:
    """Add Android library state/actions to the copied UI tree at ``ui``."""
    ui = Path(ui)
    app_path = ui / "app.slint"
    side_path = ui / "chrome" / "side.slint"
    instances_path = ui / "host" / "instances.slint"
    for path in (app_path, side_path, instances_path):
        if not path.is_file():
            raise FileNotFoundError(f"missing VortexMC UI file: {path}")

    library_path = ui / "host" / "library.slint"
    library_path.write_text('''// Android-owned instance library operations. The host bridges SAF and storage work.
export global LibraryState {
    in-out property<string> folder: "";
    in-out property<string> message: "";
    in-out property<bool> busy: false;
    in-out property<bool> create-open: false;
    in-out property<string> create-name: "";
    in-out property<string> create-loader: "fabric";
    in-out property<string> create-version: "1.21.4";
    in-out property<[string]> available-versions: ["1.21.5", "1.21.4", "1.21.1", "1.20.6", "1.20.4", "1.20.1", "1.19.4", "1.19.2", "1.18.2", "1.16.5"];
    in-out property<bool> show-snapshots: false;
    in-out property<bool> version-picker-open: false;
    callback choose();
    callback import-folder();
    callback duplicate(string);
    callback manage(string);
    callback create(string, string, string);
    callback toggle-snapshots(bool);
}
''', encoding="utf-8")

    app = app_path.read_text(encoding="utf-8")
    app = _replace(app_path, app,
        'import { NewInstanceState } from "host/new_instance.slint";\n',
        'import { NewInstanceState } from "host/new_instance.slint";\nimport { LibraryState } from "host/library.slint";\nimport { TextField } from "controls/inputs.slint";\n',
        "LibraryState import")
    app = _replace(app_path, app,
        'export { TransferState, TransferItem } from "host/transfer.slint";\n',
        'export { TransferState, TransferItem } from "host/transfer.slint";\nexport { LibraryState } from "host/library.slint";\n',
        "LibraryState export")

    # Home gets a compact folder/status badge; the Instances actions below are
    # inserted into its existing action row, so neither page is covered.
    app = _replace(app_path, app,
        '        SideBar { x: World.arrived ? 16px : -290px;',
        '''        if Nav.route == "home": Rectangle {
            x: root.side-width + 18px; y: root.height - 72px; width: min(580px, root.width - root.side-width - 300px); height: 46px;
            border-radius: 18px; background: Tokens.glass; visible: self.width > 180px && (LibraryState.folder == "" || LibraryState.message != "");
            Text {
                x: 14px; width: parent.width - 150px; height: parent.height;
                text: LibraryState.message != "" ? LibraryState.message : LibraryState.folder == "" ? "Choose where to store games" : LibraryState.folder;
                color: LibraryState.message != "" && !LibraryState.busy ? Tokens.warn : Tokens.ink; font-size: 14px; font-weight: 700; vertical-alignment: center; overflow: elide;
            }
            TouchArea { x: parent.width - 134px; y: 5px; width: 122px; height: 36px; enabled: !LibraryState.busy; mouse-cursor: pointer; clicked => { LibraryState.choose(); }
                Rectangle { width: parent.width; height: parent.height; border-radius: 18px; background: Tokens.fill-2;
                    Text { width: parent.width; height: parent.height; text: "Choose folder"; color: Tokens.ink; font-size: 13px; font-weight: 750; horizontal-alignment: center; vertical-alignment: center; }
                }
            }
        }
        SideBar { x: World.arrived ? 16px : -290px;''',
        "Android library controls")

    # Compact new instance dialog with the desktop visual tokens, but direct
    # Android callbacks rather than opening NewInstanceState's desktop flow.
    app = _replace(app_path, app,
        '    if NewInstanceState.open : NewInstanceDialog { x: 0px; y: 0px; width: parent.width; height: parent.height; }\n',
        '''    if LibraryState.create-open: Rectangle {
        x: 0px; y: 0px; width: parent.width; height: parent.height; background: #00000088;
        TouchArea { width: parent.width; height: parent.height; clicked => { LibraryState.version-picker-open = false; LibraryState.create-open = false; } }
        dialog := Rectangle {
            width: min(640px, parent.width - 40px); height: min(560px, parent.height - 32px);
            x: (parent.width - self.width) / 2; y: (parent.height - self.height) / 2;
            border-radius: 28px; background: Tokens.glass; clip: true;
            TouchArea { width: parent.width; height: parent.height; clicked => { LibraryState.version-picker-open = false; } }
            Text { x: 30px; y: 20px; width: parent.width - 60px; height: 38px; text: "New instance"; color: Tokens.ink; font-size: 27px; font-weight: 850; vertical-alignment: center; }
            Text { x: 30px; y: 60px; width: parent.width - 60px; height: 24px; text: "Choose a name, game type, and Minecraft version."; color: Tokens.muted; font-size: 14px; vertical-alignment: center; }
            Text { x: 30px; y: 98px; width: 120px; height: 22px; text: "Name"; color: Tokens.ink; font-size: 14px; font-weight: 750; vertical-alignment: center; }
            TextField { x: 30px; y: 124px; width: parent.width - 60px; text <=> LibraryState.create-name; placeholder: "My instance"; }
            Text { x: 30px; y: 174px; width: 120px; height: 22px; text: "Game type"; color: Tokens.ink; font-size: 14px; font-weight: 750; vertical-alignment: center; }
            HorizontalLayout {
                x: 30px; y: 200px; width: parent.width - 60px; height: 44px; spacing: 10px;
                for engine[i] in ["vanilla", "fabric", "quilt", "horizon"]: TouchArea {
                    width: (parent.width - 30px) / 4; height: 42px; mouse-cursor: pointer;
                    clicked => { LibraryState.create-loader = engine; if engine == "horizon" { LibraryState.version-picker-open = false; } }
                    Rectangle { width: parent.width; height: parent.height; border-radius: 21px; background: LibraryState.create-loader == engine ? Tokens.accent : Tokens.fill-2;
                        Text { width: parent.width; height: parent.height; text: engine == "horizon" ? "Horizon" : engine == "quilt" ? "Quilt" : engine == "fabric" ? "Fabric" : "Vanilla"; color: LibraryState.create-loader == engine ? Tokens.accent-ink : Tokens.ink; font-size: 15px; font-weight: 750; horizontal-alignment: center; vertical-alignment: center; }
                    }
                }
            }
            if LibraryState.create-loader == "horizon": Text { x: 30px; y: 262px; width: 120px; height: 24px; text: "Version"; color: Tokens.ink; font-size: 14px; font-weight: 750; vertical-alignment: center; }
            if LibraryState.create-loader == "horizon": Text { x: 30px; y: 292px; width: parent.width - 60px; height: 42px; text: "26.3"; color: Tokens.ink; font-size: 19px; vertical-alignment: center; }
            if LibraryState.create-loader != "horizon": Rectangle {
                x: 30px; y: 260px; width: parent.width - 60px; height: 28px;
                Text { x: 0px; y: 0px; width: 100px; height: 28px; text: "Version"; color: Tokens.ink; font-size: 14px; font-weight: 750; vertical-alignment: center; }
                HorizontalLayout {
                    x: parent.width - 226px; y: 0px; width: 226px; height: 28px; spacing: 8px; alignment: end;
                    TouchArea { width: 106px; height: 28px; mouse-cursor: pointer;
                        clicked => { LibraryState.show-snapshots = !LibraryState.show-snapshots; LibraryState.toggle-snapshots(LibraryState.show-snapshots); }
                        Rectangle { width: parent.width; height: parent.height; border-radius: 14px; background: LibraryState.show-snapshots ? Tokens.accent : Tokens.fill-2;
                            Text { width: parent.width; height: parent.height; text: "Snapshots"; color: LibraryState.show-snapshots ? Tokens.accent-ink : Tokens.ink; font-size: 12px; font-weight: 750; horizontal-alignment: center; vertical-alignment: center; }
                        }
                    }
                    TouchArea { width: 112px; height: 28px; mouse-cursor: pointer;
                        clicked => { LibraryState.version-picker-open = !LibraryState.version-picker-open; }
                        Rectangle { width: parent.width; height: parent.height; border-radius: 14px; background: LibraryState.version-picker-open ? Tokens.accent : Tokens.fill-2;
                            Text { width: parent.width; height: parent.height; text: LibraryState.version-picker-open ? "Hide list" : "All versions"; color: LibraryState.version-picker-open ? Tokens.accent-ink : Tokens.ink; font-size: 12px; font-weight: 750; horizontal-alignment: center; vertical-alignment: center; }
                        }
                    }
                }
            }
            if LibraryState.create-loader != "horizon": TextField { x: 30px; y: 294px; width: parent.width - 60px; text <=> LibraryState.create-version; placeholder: "1.21.4"; }
            if LibraryState.create-loader != "horizon": Flickable {
                x: 30px; y: 340px; width: parent.width - 60px; height: 34px;
                viewport-width: 7 * 82px; viewport-height: 34px;
                HorizontalLayout {
                    x: 0px; y: 0px; width: 7 * 82px; height: 34px; spacing: 8px;
                    for qv[qi] in ["1.21.5", "1.21.4", "1.21.1", "1.20.1", "1.19.2", "1.18.2", "1.16.5"]: TouchArea {
                        width: 74px; height: 30px; mouse-cursor: pointer;
                        clicked => { LibraryState.create-version = qv; LibraryState.version-picker-open = false; }
                        Rectangle { width: parent.width; height: parent.height; border-radius: 15px; background: LibraryState.create-version == qv ? Tokens.accent : Tokens.fill-2;
                            Text { width: parent.width; height: parent.height; text: qv; color: LibraryState.create-version == qv ? Tokens.accent-ink : Tokens.ink; font-size: 13px; font-weight: 750; horizontal-alignment: center; vertical-alignment: center; }
                        }
                    }
                }
            }
            if LibraryState.message != "" && !LibraryState.version-picker-open: Text { x: 30px; y: 388px; width: parent.width - 60px; height: 24px; text: LibraryState.message; color: Tokens.warn; font-size: 14px; vertical-alignment: center; overflow: elide; }
            if LibraryState.create-loader != "horizon" && LibraryState.version-picker-open: Rectangle {
                x: 30px; y: 336px; width: parent.width - 60px; height: max(84px, parent.height - 408px);
                border-radius: 16px; background: Tokens.deep; border-width: 1px; border-color: Tokens.border-strong; clip: true;
                Flickable {
                    x: 0px; y: 0px; width: parent.width; height: parent.height;
                    viewport-width: parent.width; viewport-height: LibraryState.available-versions.length * 36px + 8px;
                    for ver[vi] in LibraryState.available-versions: TouchArea {
                        x: 4px; y: 4px + vi * 36px; width: parent.width - 8px; height: 36px; mouse-cursor: pointer;
                        clicked => { LibraryState.create-version = ver; LibraryState.version-picker-open = false; }
                        Rectangle { width: parent.width; height: 34px; y: 1px; border-radius: 10px; background: LibraryState.create-version == ver ? Tokens.accent : transparent;
                            Text { x: 14px; width: parent.width - 28px; height: parent.height; text: ver; color: LibraryState.create-version == ver ? Tokens.accent-ink : Tokens.ink; font-size: 14px; font-weight: 700; vertical-alignment: center; }
                        }
                    }
                }
            }
            HorizontalLayout {
                x: 30px; y: parent.height - 64px; width: parent.width - 60px; height: 48px; spacing: 12px; alignment: end;
                TouchArea { width: 126px; height: 44px; mouse-cursor: pointer; clicked => { LibraryState.version-picker-open = false; LibraryState.create-open = false; }
                    Rectangle { width: parent.width; height: parent.height; border-radius: 22px; background: Tokens.fill-2; Text { width: parent.width; height: parent.height; text: "Cancel"; color: Tokens.ink; font-size: 15px; font-weight: 750; horizontal-alignment: center; vertical-alignment: center; } }
                }
                TouchArea { width: 170px; height: 44px; enabled: !LibraryState.busy && (LibraryState.folder == "" || LibraryState.create-name != ""); mouse-cursor: self.enabled ? pointer : default;
                    clicked => { LibraryState.version-picker-open = false; if LibraryState.folder == "" { LibraryState.choose(); } else { LibraryState.create(LibraryState.create-name, LibraryState.create-loader, LibraryState.create-version); } }
                    Rectangle { width: parent.width; height: parent.height; border-radius: 22px; background: Tokens.accent; opacity: parent.enabled ? 1 : 0.5; Text { width: parent.width; height: parent.height; text: LibraryState.busy ? "Working…" : LibraryState.folder == "" ? "Choose folder" : "Create instance"; color: Tokens.accent-ink; font-size: 15px; font-weight: 800; horizontal-alignment: center; vertical-alignment: center; } }
                }
            }
        }
    }
''',
        "Android create dialog")
    # Desktop account/transfer dialogs remain reachable from other areas, but
    # these library actions never trigger their unbound NewInstanceState path.
    app_path.write_text(app, encoding="utf-8")

    side = side_path.read_text(encoding="utf-8")
    side = _replace(side_path, side,
        'import { NewInstanceState } from "../host/new_instance.slint";\n',
        'import { NewInstanceState } from "../host/new_instance.slint";\nimport { LibraryState } from "../host/library.slint";\n',
        "sidebar LibraryState import")
    side = _replace(side_path, side,
        '            activated => { NewInstanceState.show(0, ""); }\n',
        '            activated => { LibraryState.create-name = ""; LibraryState.message = ""; LibraryState.create-open = true; }\n',
        "sidebar new instance action")
    side_path.write_text(side, encoding="utf-8")

    ctl_path = ui / "chrome" / "ctl.slint"
    ctl = ctl_path.read_text(encoding="utf-8")
    ctl = _replace(ctl_path, ctl,
        'import { NewInstanceState } from "../host/new_instance.slint";\n',
        'import { NewInstanceState } from "../host/new_instance.slint";\nimport { LibraryState } from "../host/library.slint";\n',
        "control LibraryState import")
    ctl = _replace(ctl_path, ctl,
        'IconTap { icon: Icons.plus; label: "New instance"; clicked => { NewInstanceState.show(0, ""); } }',
        'IconTap { icon: Icons.plus; label: "New instance"; clicked => { LibraryState.create-name = ""; LibraryState.message = ""; LibraryState.create-open = true; } }',
        "control new instance action")
    ctl_path.write_text(ctl, encoding="utf-8")

    home_path = ui / "host" / "home.slint"
    home = home_path.read_text(encoding="utf-8")
    home = _replace(home_path, home,
        'import { NewInstanceState } from "new_instance.slint";\n',
        'import { NewInstanceState } from "new_instance.slint";\nimport { LibraryState } from "library.slint";\n',
        "HomeHost LibraryState import")
    home = _replace(home_path, home,
        '    create-instance => { NewInstanceState.show(0, ""); }\n',
        '    create-instance => { LibraryState.create-name = ""; LibraryState.message = ""; LibraryState.create-open = true; }\n',
        "Home create action")
    home_path.write_text(home, encoding="utf-8")

    instances = instances_path.read_text(encoding="utf-8")
    instances = _replace(instances_path, instances,
        'import { NewInstanceState } from "new_instance.slint";\n',
        'import { NewInstanceState } from "new_instance.slint";\nimport { LibraryState } from "library.slint";\n',
        "instances LibraryState import")
    instances = _replace(instances_path, instances,
        '    create-requested => { NewInstanceState.show(0, ""); }\n',
        '    create-requested => { LibraryState.create-name = ""; LibraryState.message = ""; LibraryState.create-open = true; }\n',
        "instances new action")
    instances = _replace(instances_path, instances,
        '    import-requested => { TransferState.open-import(); }\n',
        '    import-requested => { LibraryState.import-folder(); }\n',
        "instances import action")
    instances = instances.replace('NewInstanceState.show(1, id);', 'LibraryState.duplicate(id);')
    instances = instances.replace('play-error: InstancesState.play-error;', 'play-error: LibraryState.message != "" ? LibraryState.message : InstancesState.play-error;')
    instances_path.write_text(instances, encoding="utf-8")

    page_path = ui / "pages" / "instances.slint"
    page = page_path.read_text(encoding="utf-8")
    page = _replace(page_path, page,
        'import { InstanceListRow } from "instances/compact-row.slint";\n',
        'import { InstanceListRow } from "instances/compact-row.slint";\nimport { LibraryState } from "../host/library.slint";\n',
        "InstancesPage LibraryState import")
    page = _replace(page_path, page,
        '        Chip { text: "Import"; icon: Icons.download; clicked => { root.sort-open = false; root.import-requested(); } }\n',
        '''        Chip { text: LibraryState.folder == "" ? "Choose folder" : "Folder"; icon: Icons.folder; clicked => { root.sort-open = false; LibraryState.choose(); } }
        Chip { text: "Import folder"; icon: Icons.download; enabled: LibraryState.folder != "" && !LibraryState.busy; clicked => { root.sort-open = false; LibraryState.import-folder(); } }
        Chip { text: "Manage"; icon: Icons.copy; enabled: root.selected-id != "" && !LibraryState.busy; clicked => { root.sort-open = false; LibraryState.manage(root.selected-id); } }
''',
        "InstancesPage folder and duplicate actions")
    page_path.write_text(page, encoding="utf-8")
