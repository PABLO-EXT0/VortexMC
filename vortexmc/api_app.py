"""Bridge methods for launcher-level features: Discord presence, tray, self-update, quitting. Mixed into Api."""
from __future__ import annotations

from .api_util import bridge
from .services.app_services import AppServices


class AppApi:
    _app: AppServices = None  # provided by Api

    @bridge
    def get_integrations(self):
        return self._app.integrations()

    @bridge
    def check_for_updates(self):
        """Ask the release page now (the automatic check runs at most every 6 hours). Network errors come back as state=error."""
        return self._app.updater.check(force=True)

    @bridge
    def install_update(self):
        """Download, verify the signature and hash, then apply. Returns the task; the result arrives as the update_result event."""
        return self._app.install_update().to_dict()

    @bridge
    def quit_app(self):
        self._app.window.quit()
        return True
