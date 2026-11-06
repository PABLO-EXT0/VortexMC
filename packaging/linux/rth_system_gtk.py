# PyInstaller runtime hook (Linux). The build bundles PyGObject but not GTK/WebKitGTK (see VortexMC.spec), so point
# GObject introspection at the system's typelibs. Distributions keep them in different folders.
import os

_dirs = [d for d in ("/usr/lib64/girepository-1.0", "/usr/lib/x86_64-linux-gnu/girepository-1.0",
                     "/usr/lib/girepository-1.0", "/usr/local/lib/girepository-1.0") if os.path.isdir(d)]
_old = os.environ.get("GI_TYPELIB_PATH")
os.environ["GI_TYPELIB_PATH"] = os.pathsep.join(([_old] if _old else []) + _dirs)
