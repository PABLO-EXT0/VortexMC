# PyInstaller spec. Built by packaging/build.py, or by hand from the repository root:
#   pyinstaller --noconfirm --clean --distpath dist --workpath build/pyinstaller packaging/VortexMC.spec
import sys
from pathlib import Path

from PyInstaller.utils.hooks import collect_submodules

ROOT = Path(SPECPATH).parent
ICON = ROOT / "vortexmc" / "ui" / "assets" / ("vortexmc.ico" if sys.platform == "win32" else "vortexmc.png")

# pywebview ships one backend per toolkit. Only take this OS's own: collecting every backend pulls in whatever the build
# machine has installed for the others (with qtpy present, the Qt backend drags in all of PyQt6, ~470 MB on Linux).
WEBVIEW_BACKENDS = {"linux": ("gtk",), "win32": ("edgechromium", "winforms", "win32", "mshtml"), "darwin": ("cocoa",)}
_own = WEBVIEW_BACKENDS["linux" if sys.platform.startswith("linux") else sys.platform]
_other = [m for m in ("gtk", "qt", "cef", "cocoa", "winforms", "win32", "edgechromium", "mshtml", "android") if m not in _own]
hidden = [*collect_submodules("webview", filter=lambda m: not any(m.startswith(f"webview.platforms.{o}") for o in _other)),
          *collect_submodules("keyring.backends"), "cryptography.hazmat.primitives.asymmetric.ed25519"]
if sys.platform.startswith("linux"):
    hidden += ["gi", "gi.repository.WebKit2"]        # pywebview's GTK backend
# Never bundled, whatever the build machine has installed: other GUI toolkits, and gevent's stack (VortexMC uses threads).
EXCLUDES = ["tkinter", "pytest", "playwright", "PIL",
            "PyQt5", "PyQt6", "PySide2", "PySide6", "qtpy", "cefpython3", "gevent", "greenlet", "zope.event", "zope.interface",
            *(f"webview.platforms.{o}" for o in _other)]

a = Analysis([str(ROOT / "packaging" / "entry.py")], pathex=[str(ROOT)], hiddenimports=hidden,
             hookspath=[str(ROOT / "packaging" / "hooks")],
             hooksconfig={"gi": {"module-versions": {"WebKit2": "4.1", "Soup": "3.0"}}},
             datas=[(str(ROOT / "vortexmc" / "ui"), "vortexmc/ui"),
                    (str(ROOT / "THIRD_PARTY_LICENSES"), "THIRD_PARTY_LICENSES"),
                    (str(ROOT / "LICENSE"), ".")],
             runtime_hooks=[str(ROOT / "packaging" / "linux" / "rth_system_gtk.py")] if sys.platform.startswith("linux") else [],
             excludes=EXCLUDES)

if sys.platform.startswith("linux"):
    # Use the system's GTK, WebKitGTK and graphics stack, as running from source does. Bundled copies from the build
    # distro cannot use the user's GPU driver, so WebKit falls back to slow software rendering. Keep only Python's own
    # runtime and libgirepository (PyGObject's link to it; some newer distributions no longer ship the 1.0 library).
    KEEP = ("libpython3", "libssl.", "libcrypto.", "libbz2.", "libreadline.", "libtinfo.", "libmpdec.", "libgirepository-1.0.")
    def _system_lib(dest):
        name = dest.replace("\\", "/")
        if name.startswith(("gio_modules/", "lib/gdk-pixbuf")):
            return True
        return "/" not in name and name.startswith("lib") and ".so" in name and not name.startswith(KEEP)
    a.binaries = [b for b in a.binaries if not _system_lib(b[0])]
    a.datas = [d for d in a.datas if not d[0].replace("\\", "/").startswith(("gi_typelibs/", "share/", "lib/gdk-pixbuf", "gio_modules/"))]
    a.scripts = [s for s in a.scripts if s[0] not in ("pyi_rth_gi", "pyi_rth_gio", "pyi_rth_glib", "pyi_rth_gtk", "pyi_rth_gdkpixbuf")]
pyz = PYZ(a.pure)
exe = EXE(pyz, a.scripts, [], exclude_binaries=True, name="VortexMC", console=False,
          icon=str(ICON) if sys.platform == "win32" else None)
coll = COLLECT(exe, a.binaries, a.datas, name="VortexMC")
if sys.platform == "darwin":
    app = BUNDLE(coll, name="VortexMC.app", icon=None, bundle_identifier="io.github.vortexmc.launcher")
