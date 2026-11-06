# PyInstaller spec. Built by packaging/build.py, or by hand from the repository root:
#   pyinstaller --noconfirm --clean --distpath dist --workpath build/pyinstaller packaging/VortexMC.spec
import sys
from pathlib import Path

from PyInstaller.utils.hooks import collect_submodules

ROOT = Path(SPECPATH).parent
ICON = ROOT / "vortexmc" / "ui" / "assets" / ("vortexmc.ico" if sys.platform == "win32" else "vortexmc.png")

hidden = [*collect_submodules("webview"), *collect_submodules("keyring.backends"),
          "cryptography.hazmat.primitives.asymmetric.ed25519"]
if sys.platform.startswith("linux"):
    hidden += ["gi", "gi.repository.WebKit2"]        # pywebview's GTK backend

a = Analysis([str(ROOT / "packaging" / "entry.py")], pathex=[str(ROOT)], hiddenimports=hidden,
             hookspath=[str(ROOT / "packaging" / "hooks")],
             hooksconfig={"gi": {"module-versions": {"WebKit2": "4.1", "Soup": "3.0"}}},
             datas=[(str(ROOT / "vortexmc" / "ui"), "vortexmc/ui"),
                    (str(ROOT / "THIRD_PARTY_LICENSES"), "THIRD_PARTY_LICENSES"),
                    (str(ROOT / "LICENSE"), ".")],
             runtime_hooks=[str(ROOT / "packaging" / "linux" / "rth_system_gtk.py")] if sys.platform.startswith("linux") else [],
             excludes=["tkinter", "pytest", "playwright", "PIL"])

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
