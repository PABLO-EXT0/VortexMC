"""Apply a verified update. Called only with a file whose size, sha256 and signed manifest have all been checked.

Windows: run the per-user installer (never elevated). Linux AppImage: swap the running file atomically. Anything else
(running from source, a zip): leave the file in the updates folder and say so.
Argument lists only, never a shell.
"""
from __future__ import annotations

import os
import shutil
import subprocess
import sys
from pathlib import Path

from .update_manifest import UpdateError

DETACHED = 0x00000008 | 0x00000200   # DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP: outlives this process
INSTALLER_ARGS = ("/SILENT", "/SUPPRESSMSGBOXES", "/CLOSEAPPLICATIONS", "/NORESTART")


def apply(kind: str, staged: Path, environ=None) -> dict:
    env = os.environ if environ is None else environ
    if kind == "installer" and sys.platform == "win32":
        try:
            subprocess.Popen([str(staged), *INSTALLER_ARGS], creationflags=DETACHED, close_fds=True)
        except OSError as e:
            raise UpdateError(f"Could not start the installer: {e}") from e
        return {"result": "installer_started"}
    if kind == "appimage":
        target = Path(env.get("APPIMAGE", ""))
        if target.name.lower().endswith(".appimage") and target.is_file() and os.access(target.parent, os.W_OK):
            fresh = target.with_name(target.name + ".update")
            try:
                shutil.copyfile(staged, fresh)
                fresh.chmod(0o755)
                os.replace(fresh, target)
            except OSError as e:
                fresh.unlink(missing_ok=True)
                raise UpdateError(f"Could not replace the app file: {e}") from e
            return {"result": "replaced", "path": str(target)}
    return {"result": "downloaded", "path": str(staged)}
