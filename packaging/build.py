"""Build VortexMC into dist/: the app folder, a portable zip, and (where the tools exist) the installer or AppImage.

    python packaging/build.py                 build everything this machine can
    python packaging/build.py --app-only      just the PyInstaller app folder

Needs: pip install -r requirements-build.txt. Windows installer needs Inno Setup 6 (ISCC.exe); AppImage needs appimagetool on PATH.
Nothing here signs or uploads anything: see packaging/README.md for the release steps (make_update.py signs).
"""
from __future__ import annotations

import argparse
import os
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT))
from vortexmc import __version__  # noqa: E402
sys.path.insert(0, str(Path(__file__).resolve().parent))
import sync_whatsnew  # noqa: E402

DIST, WORK = ROOT / "dist", ROOT / "build"
BUILD_KEYS = ROOT / "vortexmc" / "_build_keys.py"   # gitignored; exists only while PyInstaller runs


def run(cmd: list[str], **kw) -> None:
    print("+", " ".join(str(c) for c in cmd))
    subprocess.run([str(c) for c in cmd], check=True, **kw)   # argument lists only, never a shell


def write_build_keys() -> bool:
    """Put VORTEX_CF_API_KEY into this build only. Never printed; the file is removed again after PyInstaller."""
    key = os.environ.get("VORTEX_CF_API_KEY", "").strip()
    if not key:
        print("VORTEX_CF_API_KEY is not set: this build has no CurseForge key (CurseForge search shows 'not configured').")
        return False
    BUILD_KEYS.write_text(f"CURSEFORGE_API_KEY = {key!r}\n", encoding="utf-8")
    print("CurseForge key: included from VORTEX_CF_API_KEY.")
    return True


def pyinstaller() -> Path:
    run([sys.executable, "-m", "PyInstaller", "--noconfirm", "--clean", "--distpath", DIST, "--workpath", WORK / "pyinstaller",
         ROOT / "packaging" / "VortexMC.spec"])
    return DIST / "VortexMC"


def portable_zip(app: Path) -> Path:
    plat = {"win32": "windows-x64", "darwin": "macos"}.get(sys.platform, "linux-x64")
    out = shutil.make_archive(str(DIST / f"VortexMC-{__version__}-{plat}-portable"), "zip", DIST, "VortexMC")
    return Path(out)


def windows_installer() -> Path | None:
    iscc = shutil.which("ISCC") or next((p for p in (r"C:\Program Files (x86)\Inno Setup 6\ISCC.exe",
                                                      r"C:\Program Files\Inno Setup 6\ISCC.exe") if Path(p).exists()), None)
    if not iscc:
        print("Inno Setup 6 (ISCC.exe) not found: skipping the installer. Install it from jrsoftware.org.")
        return None
    sign = os.environ.get("VORTEX_SIGN_COMMAND", "")     # e.g. signtool sign /tr http://timestamp.digicert.com /td sha256 /fd sha256 /a $f
    flags = ["/DSign", f"/Ssigntool={sign}"] if sign else []
    run([iscc, *flags, f"/DAppVersion={__version__}", f"/DRoot={ROOT}", ROOT / "packaging" / "windows" / "vortexmc.iss"])
    return DIST / f"VortexMC-{__version__}-setup.exe"


def linux_appimage() -> Path | None:
    if not shutil.which("appimagetool"):
        print("appimagetool not found on PATH: skipping the AppImage (github.com/AppImage/appimagetool).")
        return None
    run(["bash", ROOT / "packaging" / "linux" / "build_appimage.sh", __version__, DIST, ROOT])
    return DIST / f"VortexMC-{__version__}-x86_64.AppImage"


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--app-only", action="store_true", help="only build the PyInstaller app folder")
    args = ap.parse_args()
    write_build_keys()
    sync_whatsnew.main_write()   # the Home card's bundled notes come from CHANGELOG.md
    try:
        app = pyinstaller()
    finally:
        BUILD_KEYS.unlink(missing_ok=True)
    made = [app]
    if not args.app_only:
        made.append(portable_zip(app))
        extra = windows_installer() if sys.platform == "win32" else linux_appimage() if sys.platform.startswith("linux") else None
        if extra:
            made.append(extra)
    print("\nBuilt:\n  " + "\n  ".join(str(p.relative_to(ROOT)) for p in made))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
