"""Windows notification-area icon with a small menu, written against the Win32 API through ctypes (no dependency).

Why not pystray: it is LGPL-licensed and has had no release since 2023. This is ~120 lines and only does what the
launcher needs: an icon, left click = open, right click = menu. Windows only; elsewhere `supported()` is False and the
launcher simply has no tray. Any failure to create the icon is reported as False, never raised: the launcher works
without a tray. NOT yet run on a real Windows machine (written from the Win32 documentation); see docs/STATE.md.
"""
from __future__ import annotations

import logging
import sys
import threading
from pathlib import Path
from typing import Callable

log = logging.getLogger(__name__)

WM_APP_TRAY = 0x8000 + 1
WM_CLOSE, WM_DESTROY, WM_LBUTTONUP, WM_RBUTTONUP = 0x10, 0x2, 0x202, 0x205
NIM_ADD, NIM_DELETE = 0, 2
NIF_MESSAGE, NIF_ICON, NIF_TIP = 1, 2, 4
MF_STRING, MF_SEPARATOR = 0, 0x800
TPM_BOTTOMALIGN, TPM_RIGHTBUTTON, TPM_RETURNCMD = 0x20, 2, 0x100

Item = tuple[str, str]        # (id, label); an item whose id is "-" is a separator


def supported() -> bool:
    return sys.platform == "win32"


def menu_label(text: str, limit: int = 40) -> str:
    """Win32 menus treat & as an accelerator marker; instance names are free text, so escape it and cap the length."""
    clean = "".join(c for c in text if c.isprintable())[:limit]
    return clean.replace("&", "&&")


class WinTray:
    def __init__(self, icon_path: Path, tooltip: str = "VortexMC"):
        self._icon_path, self._tip = Path(icon_path), tooltip[:120]
        self._thread: threading.Thread | None = None
        self._hwnd = None
        self._ready = threading.Event()
        self._ok = False
        self._user32 = None

    @property
    def active(self) -> bool:
        return self._ok

    def start(self, items: Callable[[], list[Item]], on_open: Callable[[], None], on_select: Callable[[str], None]) -> bool:
        if not supported() or self._thread is not None:
            return self._ok
        self._thread = threading.Thread(target=self._loop, args=(items, on_open, on_select), name="tray", daemon=True)
        self._thread.start()
        self._ready.wait(5)
        if not self._ok:
            self._thread = None
        return self._ok

    def stop(self) -> None:
        if self._ok and self._user32 and self._hwnd:
            self._user32.PostMessageW(self._hwnd, WM_CLOSE, 0, 0)
        if self._thread:
            self._thread.join(timeout=3)
        self._thread, self._ok = None, False

    def _loop(self, items, on_open, on_select) -> None:
        try:
            self._run(items, on_open, on_select)
        except Exception:
            log.exception("The tray icon could not be created")
        finally:
            self._ok = False
            self._ready.set()

    def _run(self, items, on_open, on_select) -> None:   # pragma: no cover - needs Windows
        import ctypes
        from ctypes import wintypes as w
        user32, shell32, kernel32 = ctypes.windll.user32, ctypes.windll.shell32, ctypes.windll.kernel32
        lresult = ctypes.c_ssize_t
        wndproc_t = ctypes.WINFUNCTYPE(lresult, w.HWND, w.UINT, w.WPARAM, w.LPARAM)

        class WNDCLASS(ctypes.Structure):
            _fields_ = [("style", w.UINT), ("lpfnWndProc", wndproc_t), ("cbClsExtra", ctypes.c_int),
                        ("cbWndExtra", ctypes.c_int), ("hInstance", w.HINSTANCE), ("hIcon", w.HICON),
                        ("hCursor", w.HANDLE), ("hbrBackground", w.HBRUSH), ("lpszMenuName", w.LPCWSTR),
                        ("lpszClassName", w.LPCWSTR)]

        class NOTIFYICONDATA(ctypes.Structure):
            _fields_ = [("cbSize", w.DWORD), ("hWnd", w.HWND), ("uID", w.UINT), ("uFlags", w.UINT),
                        ("uCallbackMessage", w.UINT), ("hIcon", w.HICON), ("szTip", w.WCHAR * 128),
                        ("dwState", w.DWORD), ("dwStateMask", w.DWORD), ("szInfo", w.WCHAR * 256),
                        ("uVersion", w.UINT), ("szInfoTitle", w.WCHAR * 64), ("dwInfoFlags", w.DWORD),
                        ("guidItem", ctypes.c_byte * 16), ("hBalloonIcon", w.HICON)]

        user32.DefWindowProcW.argtypes = [w.HWND, w.UINT, w.WPARAM, w.LPARAM]
        user32.DefWindowProcW.restype = lresult
        user32.CreateWindowExW.argtypes = [w.DWORD, w.LPCWSTR, w.LPCWSTR, w.DWORD, ctypes.c_int, ctypes.c_int,
                                           ctypes.c_int, ctypes.c_int, w.HWND, w.HMENU, w.HINSTANCE, w.LPVOID]
        user32.CreateWindowExW.restype = w.HWND
        user32.PostMessageW.argtypes = [w.HWND, w.UINT, w.WPARAM, w.LPARAM]
        user32.LoadImageW.argtypes = [w.HINSTANCE, w.LPCWSTR, w.UINT, ctypes.c_int, ctypes.c_int, w.UINT]
        user32.LoadImageW.restype = w.HANDLE
        user32.LoadIconW.argtypes = [w.HINSTANCE, w.LPCWSTR]
        user32.LoadIconW.restype = w.HICON
        user32.CreatePopupMenu.restype = w.HMENU
        user32.AppendMenuW.argtypes = [w.HMENU, w.UINT, ctypes.c_size_t, w.LPCWSTR]
        user32.TrackPopupMenu.argtypes = [w.HMENU, w.UINT, ctypes.c_int, ctypes.c_int, ctypes.c_int, w.HWND, w.LPVOID]
        user32.DestroyMenu.argtypes = [w.HMENU]
        user32.SetForegroundWindow.argtypes = [w.HWND]
        user32.DestroyWindow.argtypes = [w.HWND]
        shell32.Shell_NotifyIconW.argtypes = [w.DWORD, ctypes.POINTER(NOTIFYICONDATA)]
        kernel32.GetModuleHandleW.argtypes = [w.LPCWSTR]
        kernel32.GetModuleHandleW.restype = w.HMODULE

        small = user32.GetSystemMetrics(49)    # SM_CXSMICON
        icon = user32.LoadImageW(None, str(self._icon_path), 1, small, small, 0x10)   # IMAGE_ICON, LR_LOADFROMFILE
        if not icon:
            icon = user32.LoadIconW(None, ctypes.cast(32512, w.LPCWSTR))              # IDI_APPLICATION
        taskbar_created = user32.RegisterWindowMessageW("TaskbarCreated")
        nid = NOTIFYICONDATA()

        def add_icon() -> None:
            nid.cbSize, nid.hWnd, nid.uID = ctypes.sizeof(NOTIFYICONDATA), self._hwnd, 1
            nid.uFlags, nid.uCallbackMessage, nid.hIcon, nid.szTip = NIF_MESSAGE | NIF_ICON | NIF_TIP, WM_APP_TRAY, icon, self._tip
            shell32.Shell_NotifyIconW(NIM_ADD, ctypes.byref(nid))

        def popup(hwnd) -> None:
            menu = user32.CreatePopupMenu()
            ids: dict[int, str] = {}
            for n, (key, label) in enumerate(items(), start=1):
                if key == "-":
                    user32.AppendMenuW(menu, MF_SEPARATOR, 0, None)
                else:
                    ids[n] = key
                    user32.AppendMenuW(menu, MF_STRING, n, label)
            pt = w.POINT()
            user32.GetCursorPos(ctypes.byref(pt))
            user32.SetForegroundWindow(hwnd)   # without this the menu does not close when you click elsewhere
            chosen = user32.TrackPopupMenu(menu, TPM_RIGHTBUTTON | TPM_RETURNCMD | TPM_BOTTOMALIGN, pt.x, pt.y, 0, hwnd, None)
            user32.DestroyMenu(menu)
            user32.PostMessageW(hwnd, 0, 0, 0)
            if chosen in ids:
                on_select(ids[chosen])

        def proc(hwnd, msg, wparam, lparam):
            try:
                if msg == WM_APP_TRAY:
                    if lparam == WM_LBUTTONUP:
                        on_open()
                    elif lparam == WM_RBUTTONUP:
                        popup(hwnd)
                    return 0
                if msg == taskbar_created:      # Explorer restarted: the icon is gone, add it again
                    add_icon()
                    return 0
                if msg == WM_DESTROY:
                    shell32.Shell_NotifyIconW(NIM_DELETE, ctypes.byref(nid))
                    user32.PostQuitMessage(0)
                    return 0
            except Exception:
                log.exception("Tray callback failed")
            return user32.DefWindowProcW(hwnd, msg, wparam, lparam)

        callback = wndproc_t(proc)    # kept alive for the life of the window
        wc = WNDCLASS()
        wc.lpfnWndProc, wc.hInstance, wc.lpszClassName = callback, kernel32.GetModuleHandleW(None), "VortexMCTray"
        user32.RegisterClassW(ctypes.byref(wc))
        self._hwnd = user32.CreateWindowExW(0, "VortexMCTray", "VortexMC", 0, 0, 0, 0, 0, None, None, wc.hInstance, None)
        if not self._hwnd:
            raise OSError("CreateWindowExW failed")
        self._user32 = user32
        add_icon()
        self._ok = True
        self._ready.set()
        msg = w.MSG()
        while user32.GetMessageW(ctypes.byref(msg), None, 0, 0) > 0:
            user32.TranslateMessage(ctypes.byref(msg))
            user32.DispatchMessageW(ctypes.byref(msg))
