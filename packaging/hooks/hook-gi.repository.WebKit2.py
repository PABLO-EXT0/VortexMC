# PyInstaller ships no hook for WebKit2, which pywebview's GTK backend imports. Without it the frozen app cannot find the
# WebKit2 typelib and the window never opens. Collects WebKit2 4.1 (Soup 3) and its JavaScriptCore dependency.
from PyInstaller.utils.hooks.gi import GiModuleInfo

binaries, datas, hiddenimports = [], [], []
for name, version in (("WebKit2", "4.1"), ("JavaScriptCore", "4.1"), ("Soup", "3.0")):
    info = GiModuleInfo(name, version)
    if info.available:
        b, d, h = info.collect_typelib_data()
        binaries += b; datas += d; hiddenimports += h
