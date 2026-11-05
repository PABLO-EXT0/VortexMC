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
             excludes=["tkinter", "pytest", "playwright", "PIL"])
pyz = PYZ(a.pure)
exe = EXE(pyz, a.scripts, [], exclude_binaries=True, name="VortexMC", console=False,
          icon=str(ICON) if sys.platform == "win32" else None)
coll = COLLECT(exe, a.binaries, a.datas, name="VortexMC")
if sys.platform == "darwin":
    app = BUNDLE(coll, name="VortexMC.app", icon=None, bundle_identifier="io.github.vortexmc.launcher")
