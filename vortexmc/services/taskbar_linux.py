"""Linux launcher progress: the com.canonical.Unity.LauncherEntry D-Bus signal (Unity, GNOME's Ubuntu dock, KDE
Plasma, Plank and others listen for it). Sent with the `gdbus` command (part of GLib) as an argument list, so there is
no Python D-Bus dependency. If `gdbus` or a session bus is missing the backend is simply inactive.
Signal: Update(s app_uri, a{sv} properties) with `progress` (double 0..1) and `progress-visible` (bool); the URI is
application://<desktop file id>. NOT run on a real desktop yet: the desktop file must be installed as vortexmc.desktop.
"""
from __future__ import annotations

import logging
import os
import shutil
import subprocess
import sys
import time

log = logging.getLogger(__name__)

DESKTOP_ID = "vortexmc.desktop"
OBJECT_PATH = "/com/vortexmc/launcher"
MIN_GAP = 0.5          # seconds between signals: the dock does not need more


class LinuxTaskbar:
    name = "linux"

    def __init__(self, run=subprocess.run) -> None:
        self._run, self._last_sent, self._last = run, 0.0, None
        self.active = False
        self._gdbus: str | None = None

    def start(self, _window=None) -> bool:
        self._gdbus = shutil.which("gdbus") if sys.platform.startswith("linux") else None
        self.active = bool(self._gdbus and os.environ.get("DBUS_SESSION_BUS_ADDRESS", "x"))
        return self.active

    def set(self, state: str, fraction: float) -> None:
        if not self.active:
            return
        visible = state in ("normal", "indeterminate", "paused", "error")
        value = 0.0 if state == "indeterminate" else max(0.0, min(1.0, fraction))
        wish = (visible, round(value, 2))
        now = time.monotonic()
        if wish == self._last or (visible and now - self._last_sent < MIN_GAP):
            return
        self._last, self._last_sent = wish, now
        props = f"{{'progress': <{value}>, 'progress-visible': <{'true' if visible else 'false'}>}}"
        try:
            self._run([self._gdbus, "emit", "--session", "--object-path", OBJECT_PATH,
                       "--signal", "com.canonical.Unity.LauncherEntry.Update", f"application://{DESKTOP_ID}", props],
                      capture_output=True, timeout=3, check=False)
        except (OSError, subprocess.SubprocessError) as e:
            log.info("Launcher progress is not available: %s", e)
            self.active = False

    def stop(self) -> None:
        self.set("none", 0)
        self.active = False
