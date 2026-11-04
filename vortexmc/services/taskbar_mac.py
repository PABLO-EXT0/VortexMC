"""macOS dock badge: the percentage as text on the dock icon (NSApplication.dockTile.badgeLabel). The dock tile has no
real progress bar without drawing a custom view, so a badge like "42%" is used. Calls go through the Objective-C
runtime with ctypes and are handed to the main thread with performSelectorOnMainThread. NOT run on a Mac yet.
"""
from __future__ import annotations

import ctypes
import ctypes.util
import logging
import sys

log = logging.getLogger(__name__)


class MacTaskbar:
    name = "macos"

    def __init__(self) -> None:
        self.active = False
        self._send = None
        self._tile = None
        self._objc = None
        self._last: str | None = None

    def start(self, _window=None) -> bool:
        if sys.platform != "darwin":
            return False
        try:
            objc = ctypes.cdll.LoadLibrary(ctypes.util.find_library("objc"))
            ctypes.cdll.LoadLibrary(ctypes.util.find_library("AppKit"))
            objc.objc_getClass.restype = ctypes.c_void_p
            objc.sel_registerName.restype = ctypes.c_void_p
            send = objc.objc_msgSend
            send.restype = ctypes.c_void_p
            send.argtypes = [ctypes.c_void_p, ctypes.c_void_p]
            app = send(objc.objc_getClass(b"NSApplication"), objc.sel_registerName(b"sharedApplication"))
            self._tile = send(app, objc.sel_registerName(b"dockTile"))
            self._objc, self._send, self.active = objc, send, bool(self._tile)
        except Exception:
            log.exception("The macOS dock badge could not start")
        return self.active

    def _string(self, text: str):
        objc, send = self._objc, self._send
        cls = objc.objc_getClass(b"NSString")
        send.argtypes = [ctypes.c_void_p, ctypes.c_void_p, ctypes.c_char_p]
        value = send(cls, objc.sel_registerName(b"stringWithUTF8String:"), text.encode())
        send.argtypes = [ctypes.c_void_p, ctypes.c_void_p]
        return value

    def set(self, state: str, fraction: float) -> None:
        if not self.active:
            return
        label = "" if state == "none" else "..." if state == "indeterminate" else f"{int(round(fraction * 100))}%"
        if label == self._last:
            return
        self._last = label
        try:
            objc, send = self._objc, self._send
            send.argtypes = [ctypes.c_void_p, ctypes.c_void_p, ctypes.c_void_p, ctypes.c_void_p, ctypes.c_bool]
            send(self._tile, objc.sel_registerName(b"performSelectorOnMainThread:withObject:waitUntilDone:"),
                 objc.sel_registerName(b"setBadgeLabel:"), self._string(label), False)
            send.argtypes = [ctypes.c_void_p, ctypes.c_void_p]
        except Exception:
            log.exception("Dock badge update failed")
            self.active = False

    def stop(self) -> None:
        self.set("none", 0)
        self.active = False
