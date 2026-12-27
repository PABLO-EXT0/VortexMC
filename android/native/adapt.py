#!/usr/bin/env python3
"""Adapt a copied VortexMC Slint UI tree for Android landscape.

Usage: python3 adapt.py /path/to/copied/ui

This intentionally modifies only the supplied copy. Re-running it is safe.
"""
from pathlib import Path
import sys


def replace_once(text: str, old: str, new: str, label: str) -> str:
    count = text.count(old)
    if count == 1:
        return text.replace(old, new, 1)
    if count == 0 and (not new or new in text):
        return text
    raise SystemExit(f"{label}: expected one matching desktop fragment, found {count}")


def main() -> None:
    if len(sys.argv) != 2:
        raise SystemExit("usage: adapt.py /path/to/copied/ui")
    ui = Path(sys.argv[1]).resolve()
    app_path = ui / "app.slint"
    ctl_path = ui / "chrome" / "ctl.slint"
    if not app_path.is_file() or not ctl_path.is_file():
        raise SystemExit(f"not a VortexMC Slint UI tree: {ui}")

    app = app_path.read_text(encoding="utf-8")
    app = replace_once(
        app,
        'title: Chrome.window-title; default-font-family: "Nunito"; default-font-weight: 600; no-frame: true; resize-border-width: root.resize-border; preferred-width: 1920px; preferred-height: 1080px;',
        'title: Chrome.window-title; default-font-family: "Nunito"; default-font-weight: 600; no-frame: true; preferred-width: 1920px; preferred-height: 1080px;',
        "app window declaration",
    )
    app = replace_once(
        app,
        '    // Grab strip for resizing, logical px. shell.rs sets it to 6 OS px for the current design scale.\n    in property<length> resize-border: 6px;\n',
        '    // Android owns the window surface; desktop resize handles are omitted.\n',
        "resize-border property",
    )
    app = replace_once(
        app,
        '        // The window moves when you drag its top edge or any empty sky up there.\n        TouchArea {\n            x: 0px; y: 0px; width: root.width; height: root.top-strip;\n            pointer-event(event) => { if event.kind == PointerEventKind.down && event.button == PointerEventButton.left { root.drag-window(); } }\n            double-clicked => { root.window-action("maximize"); }\n        }\n',
        '        // Android has no draggable desktop title strip.\n',
        "desktop drag strip",
    )
    app = replace_once(
        app,
        '        ResizeEdges { x: 0px; y: 0px; visible: !root.window-maximized; width: parent.width; height: parent.height; edge: root.resize-border; resize(edge) => { root.resize-edge(edge); } }\n',
        '',
        "resize edge overlay",
    )
    app = replace_once(app, 'import { ResizeEdges } from "frame/resize-edges.slint";\n', '', "resize edge import")
    app_path.write_text(app, encoding="utf-8")

    ctl = ctl_path.read_text(encoding="utf-8")
    ctl = replace_once(
        ctl,
        '        Rectangle { width: 6px; }\n        IconTap { icon: Icons.minus; mark: 20px; label: "Minimize"; tip: false; clicked => { root.window-action("minimize"); } }\n        IconTap { icon: root.maximized ? Icons.copy : Icons.square; mark: 16px; label: root.maximized ? "Restore" : "Maximize"; tip: false; clicked => { root.window-action("maximize"); } }\n        IconTap { icon: Icons.x; mark: 20px; label: "Close"; danger: true; tip: false; clicked => { root.window-action("close"); } }\n',
        '',
        "desktop window controls",
    )
    ctl_path.write_text(ctl, encoding="utf-8")
    import mobile, discover, library_ui
    library_ui.adapt(ui)
    mobile.adapt(ui)
    discover.adapt(ui)
    instances = ui / "host/instances.slint"
    data = instances.read_text()
    data = replace_once(data, "    callback changed(string, string);",
        "    callback selected-id-changed();\n    changed selected-id => { root.selected-id-changed(); }\n    callback changed(string, string);",
        "instances selection bridge")
    instances.write_text(data)
    print(f"Adapted copied Slint UI for Android landscape: {ui}")
    print("Design target: 1920 x 1080 logical px (16:9); let the Android surface scale to the device.")


if __name__ == "__main__":
    main()
