"""Bridge methods for launcher-level features: Discord presence, tray, self-update, quitting. Mixed into Api."""
from __future__ import annotations

from .api_util import bridge, require_dict, require_int, require_str
from .services import startup_log
from .services.app_services import AppServices


class AppApi:
    _app: AppServices = None  # provided by Api
    _ctx = None               # provided by Api

    @bridge
    def get_integrations(self):
        return self._app.integrations()

    @bridge
    def get_release_notes(self, version):
        """The notes published on GitHub for exactly this release, or None (Home then shows its bundled text)."""
        return self._app.release_notes.get(require_str(version, "version", max_len=32))

    @bridge
    def check_for_updates(self):
        """Ask the release page now (the automatic check runs at most every 6 hours). Network errors come back as state=error."""
        return self._app.updater.check(force=True)

    @bridge
    def install_update(self):
        """Download, verify the signature and hash, then apply. Returns the task; the result arrives as the update_result event."""
        return self._app.install_update().to_dict()

    @bridge
    def report_startup(self, marks):
        """The page's own start-up timings (first paint, interactive, splash length): logged and kept locally, never sent anywhere."""
        return startup_log.record(self._ctx.paths.root / "startup.json", require_dict(marks, "marks"))

    @bridge
    def window_action(self, action):
        """The drawn title bar's buttons: minimize, maximize (a toggle) or close. Close honors close-to-tray."""
        return self._app.window.frame_action(action)

    @bridge
    def window_resize(self, width, height):
        """The drawn title bar has no system edges to drag, so the page's grips ask for the size here."""
        return self._app.window.frame_resize(require_int(width, "width", 900, 10000), require_int(height, "height", 600, 10000))

    @bridge
    def quit_app(self):
        self._app.window.quit()
        return True
