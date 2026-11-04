"""Windows taskbar progress: ITaskbarList3 through ctypes (no extra packages).

Written from the Windows API documentation and a public ctypes example (CLSID {56FDF344-FD6D-11d0-958A-006097C9A090},
IID_ITaskbarList3 {EA1AFB91-9E28-4B86-90E9-9E9F8A5EEFAF}; vtable: HrInit = 3, SetProgressValue = 9, SetProgressState = 10).
NOT run on a real Windows machine yet. COM objects belong to the thread that made them, so one worker thread
creates the object and makes every call; the rest of the app only drops the newest wish into a slot.
"""
from __future__ import annotations

import logging
import sys
import threading

log = logging.getLogger(__name__)

NOPROGRESS, INDETERMINATE, NORMAL, ERROR, PAUSED = 0, 1, 2, 4, 8
STATES = {"none": NOPROGRESS, "indeterminate": INDETERMINATE, "normal": NORMAL, "error": ERROR, "paused": PAUSED}
SCALE = 1000


def supported() -> bool:
    return sys.platform == "win32"


def find_window(window) -> int:
    """The main window's handle: from pywebview when it offers one, else the process's first visible top-level window."""
    try:
        return int(window.native.Handle.ToInt64())
    except Exception:
        pass
    import ctypes
    from ctypes import wintypes as w
    user32, pid, found = ctypes.windll.user32, __import__("os").getpid(), []
    proc = ctypes.WINFUNCTYPE(w.BOOL, w.HWND, w.LPARAM)

    def each(hwnd, _):
        owner = w.DWORD()
        user32.GetWindowThreadProcessId(hwnd, ctypes.byref(owner))
        if owner.value == pid and user32.IsWindowVisible(hwnd) and user32.GetWindowTextLengthW(hwnd) > 0:
            found.append(hwnd)
        return True
    user32.EnumWindows(proc(each), 0)
    return int(found[0]) if found else 0


class WinTaskbar:
    name = "windows"

    def __init__(self) -> None:
        self._wish: tuple[str, float] = ("none", 0.0)
        self._wake = threading.Event()
        self._stop = False
        self._hwnd = 0
        self._thread: threading.Thread | None = None
        self.active = False

    def start(self, window) -> bool:
        if not supported():
            return False
        try:
            self._hwnd = find_window(window)
        except Exception:
            log.exception("Could not find the window for taskbar progress")
        if not self._hwnd:
            return False
        self._thread = threading.Thread(target=self._run, name="taskbar", daemon=True)
        self._thread.start()
        self.active = True
        return True

    def set(self, state: str, fraction: float) -> None:
        self._wish = (state, max(0.0, min(1.0, fraction)))
        self._wake.set()

    def stop(self) -> None:
        self._stop, self.active = True, False
        self._wake.set()

    def _run(self) -> None:
        import ctypes
        from ctypes import HRESULT, POINTER, WINFUNCTYPE, byref, c_int, c_short, c_ubyte, c_uint, c_ulonglong, c_void_p, cast
        from ctypes import wintypes as w

        class GUID(ctypes.Structure):
            _fields_ = [("a", c_uint), ("b", c_short), ("c", c_short), ("d", c_ubyte * 8)]

        try:
            ole32 = ctypes.oledll.ole32
            ole32.CoInitialize(None)

            def guid(text: str) -> GUID:
                g = GUID()
                ole32.CLSIDFromString(text, byref(g))
                return g
            ptr = c_void_p()
            ole32.CoCreateInstance(byref(guid("{56FDF344-FD6D-11d0-958A-006097C9A090}")), None, 1,
                                   byref(guid("{EA1AFB91-9E28-4B86-90E9-9E9F8A5EEFAF}")), byref(ptr))
            table = cast(cast(ptr, POINTER(POINTER(c_void_p)))[0], POINTER(c_void_p))
            WINFUNCTYPE(HRESULT, c_void_p)(table[3])(ptr)   # HrInit
            set_value = WINFUNCTYPE(HRESULT, c_void_p, w.HWND, c_ulonglong, c_ulonglong)(table[9])
            set_state = WINFUNCTYPE(HRESULT, c_void_p, w.HWND, c_int)(table[10])
        except Exception:
            log.exception("The Windows taskbar progress could not start")
            self.active = False
            return
        last = None
        while not self._stop:
            self._wake.wait(1.0)
            self._wake.clear()
            wish = self._wish
            if wish == last:
                continue
            last = wish
            try:
                state, fraction = wish
                set_state(ptr, self._hwnd, STATES.get(state, NOPROGRESS))
                if state in ("normal", "error", "paused"):
                    set_value(ptr, self._hwnd, int(fraction * SCALE), SCALE)
            except Exception:
                log.exception("Taskbar progress call failed")
                self.active = False
                return
