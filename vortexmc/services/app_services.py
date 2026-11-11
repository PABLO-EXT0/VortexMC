"""Launcher-level services that live next to the window: Discord presence, tray, window behavior, self-update.

Built once by Api. `attach_window` runs in main() after the window exists; everything here also works without one
(tests), and every piece degrades alone: no tray on Linux, no presence without Discord, no update without a release.
"""
from __future__ import annotations

import logging
import threading

from ..core.context import AppContext
from ..core.paths import ui_dir
from . import tray_win
from .data_folder import DataFolder
from .game import GameServices
from .notifications import Notifications
from .onboarding import Onboarding
from .presence import Presence
from .taskbar import Taskbar
from .release_notes import ReleaseNotes
from .updater import Updater
from .window_ctl import WindowController
from .world_trash_clock import WorldTrashClock

log = logging.getLogger(__name__)
FIRST_CHECK_DELAY = 6.0       # seconds after start: the window and the first page get the network first


class NullTray:
    active = False

    def start(self, *_a) -> bool:
        return False

    def stop(self) -> None:
        pass


class AppServices:
    def __init__(self, ctx: AppContext, game: GameServices, tray=None):
        self.ctx, self.game = ctx, game
        settings = lambda: ctx.config.get()["launcher"]   # noqa: E731
        self.tray = tray if tray is not None else (
            tray_win.WinTray(ui_dir() / "assets" / "vortexmc.ico") if tray_win.supported() else NullTray())
        self.presence = Presence(ctx.bus, settings, lambda: ctx.secrets.get("discord_client_id"), self._describe)
        self.updater = Updater(ctx.paths.updates_dir, ctx.bus, busy=game.launcher.any_active)
        self.release_notes = ReleaseNotes(ctx.paths.updates_dir, enabled=lambda: ctx.config.get()["launcher"]["check_updates"])
        self.window = WindowController(ctx.bus, settings, self.tray, self._last_played, self._play)
        self.taskbar = Taskbar(ctx.bus, set_title=self.window.set_title)
        self.notifications = Notifications(ctx.paths.root / "notifications.json", ctx.bus)
        self.notifications.attach()
        game.crashes.on_crash = self.notifications.crash
        game.health.on_repair = self.notifications.repair_suggested
        self.onboarding = Onboarding(ctx.config, self._has_data)
        self.data_folder = DataFolder(ctx.paths.root)
        self._timer: threading.Timer | None = None
        game.world_trash.notify = self._world_trash_notice
        self.world_trash_clock = WorldTrashClock(game.world_trash.tick, game.world_trash.next_event, game.world_trash.clock)

    # --- lifecycle -------------------------------------------------------
    def start(self, window) -> None:
        self.window.attach(window)
        self.taskbar.start(window)
        self.presence.start()
        threading.Thread(target=self._housekeeping, name="housekeeping", daemon=True).start()
        self.world_trash_clock.start()
        self.apply_config()
        self._timer = threading.Timer(FIRST_CHECK_DELAY, self._auto_check)
        self._timer.daemon = True
        self._timer.start()

    def stop(self) -> None:
        if self._timer:
            self._timer.cancel()
        self.world_trash_clock.stop()
        self.game.downloads.stop()
        self.game.launcher.shutdown()
        left = self.ctx.tasks.shutdown()
        if left:
            log.warning("%d background task(s) were still running at exit", left)
        self.presence.stop()
        self.tray.stop()
        self.taskbar.stop()
        self.game.close()

    def apply_config(self) -> None:
        """Called after any settings change: start or stop the tray, tell presence to look again."""
        want = self.ctx.config.get()["launcher"]["tray"] and tray_win.supported()
        if want and not self.tray.active:
            if not self.tray.start(self.window.tray_items, self.window.show, self.window.tray_select):
                log.warning("The tray icon is not available")
        elif not want and self.tray.active:
            self.tray.stop()
        self.presence.poke()
        self.world_trash_clock.poke()     # retention or the size limit may have changed

    def _housekeeping(self) -> None:
        """Trash expiry, interrupted downloads: after the window is up, never blocking it."""
        try:
            self.game.downloads.startup()
        except Exception:
            log.exception("Could not read the download queue")
        self.game.maintain()

    def _world_trash_notice(self, title: str, body: str, tone: str, key: str) -> None:
        self.notifications.add("trash", title, body, tone=tone, action={"type": "open_world_trash"}, key=key)

    def _auto_check(self) -> None:
        if not self.ctx.config.get()["launcher"]["check_updates"]:
            return
        try:
            self.updater.check(force=False)
        except Exception:
            log.exception("Update check failed")

    # --- views and actions -------------------------------------------------
    def integrations(self) -> dict:
        return {"discord": self.presence.status(),
                "tray": {"supported": tray_win.supported(), "active": self.tray.active},
                "update": self.updater.status(), "taskbar": self.taskbar.status()}

    def install_update(self):
        def run(task):
            result = self.updater.install(task)
            self.ctx.bus.emit("update_result", result)
            if result["result"] == "installer_started":   # the installer replaces our files: get out of its way
                threading.Timer(2.0, self.window.quit).start()
            return result
        return self.ctx.tasks.start("Updating VortexMC", run)

    # --- glue ------------------------------------------------------------
    def _has_data(self) -> bool:
        """Instances or players from before the setup existed: that person has already set VortexMC up."""
        found, broken = self.game.instances.list()
        return bool(found or broken or self.game.accounts.list().get("accounts"))

    def _describe(self, instance_id: str) -> dict | None:
        return self.game.instances.get(instance_id)

    def _last_played(self) -> dict | None:
        found, _broken = self.game.instances.list()
        return next((i for i in found if i.get("last_played")), None)

    def _play(self, instance_id: str) -> None:
        self.game.launcher.launch(instance_id, False)
