"""Bridge methods for the first-run setup, the data folder and the notification center. Mixed into Api."""
from __future__ import annotations

import threading
from pathlib import Path

from .api_util import bridge, require_str
from .core import relaunch
from .core.errors import ValidationError
from .services.app_services import AppServices

RESTART_DELAY = 0.6      # seconds: the reply reaches the page before the window closes


class HomeApi:
    _app: AppServices = None   # provided by Api
    _game = None               # provided by Api
    _window = None             # set by main once the window exists; None in tests

    # --- first-run setup ---
    @bridge
    def get_onboarding(self):
        return self._app.onboarding.view()

    @bridge
    def set_onboarding_step(self, step):
        return self._app.onboarding.set_step(require_str(step, "step", max_len=16))

    @bridge
    def finish_onboarding(self, skipped=False):
        return self._app.onboarding.finish(skipped is True)

    @bridge
    def restart_onboarding(self):
        return self._app.onboarding.restart()

    # --- data folder ---
    @bridge
    def get_data_folder(self):
        return self._app.data_folder.view()

    @bridge
    def choose_data_folder(self):
        """Ask for a folder with the system dialog and use it from the next start. Returns the new view, or null if cancelled."""
        window = self._window
        if window is None:
            raise ValidationError("Choosing a folder is not available here.")
        import webview   # late: tests and tooling never need a GUI backend

        kind = getattr(getattr(webview, "FileDialog", None), "FOLDER", None) or webview.FOLDER_DIALOG
        chosen = window.create_file_dialog(kind, allow_multiple=False)
        if not chosen:
            return None
        return self._app.data_folder.apply(Path(chosen[0]))

    @bridge
    def reset_data_folder(self):
        return self._app.data_folder.reset()

    @bridge
    def restart_app(self):
        """Start a new copy of the launcher and close this one."""
        relaunch.start_new_copy()
        threading.Timer(RESTART_DELAY, self._app.window.quit).start()
        return True

    # --- notification center ---
    @bridge
    def list_notifications(self):
        return self._app.notifications.view()

    @bridge
    def mark_notification_read(self, notification_id):
        self._app.notifications.mark_read(require_str(notification_id, "notification_id", max_len=64))
        return self._app.notifications.view()

    @bridge
    def mark_all_notifications_read(self):
        self._app.notifications.mark_all_read()
        return self._app.notifications.view()

    @bridge
    def dismiss_notification(self, notification_id):
        self._app.notifications.dismiss(require_str(notification_id, "notification_id", max_len=64))
        return self._app.notifications.view()

    @bridge
    def clear_notifications(self):
        self._app.notifications.clear()
        return self._app.notifications.view()

    # --- "Your servers" on Home: only addresses the player typed here ---
    @bridge
    def list_home_servers(self):
        return self._game.home_servers.list()

    @bridge
    def add_home_server(self, name, address):
        return self._game.home_servers.add(name, address)

    @bridge
    def remove_home_server(self, server_id):
        return self._game.home_servers.remove(require_str(server_id, "server_id", max_len=16))

    @bridge
    def ping_home_servers(self):
        """{id: ping result} for the saved servers. Runs on Home open and on the refresh button, never for anything else."""
        return self._game.home_servers.ping()
