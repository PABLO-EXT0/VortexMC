"""Bridge methods for the Security & privacy page, safe mode, file verification, the audit log and instance imports."""
from __future__ import annotations

from pathlib import Path

from .api_util import bridge, require_dict, require_int, require_str
from .core.errors import ValidationError
from .services.game import GameServices

MAX_AUDIT = 1000


def _iid(value) -> str:
    return require_str(value, "instance_id", max_len=64)


class SecurityApi:
    _ctx = None   # provided by Api
    _game: GameServices = None  # provided by Api
    _window = None  # set by main once the window exists; None in tests

    # --- the page ---
    @bridge
    def get_security_status(self):
        return self._security.status()

    @bridge
    def clear_caches(self):
        """Empty the web-answer and check caches and old temp files. Nothing the player made is touched."""
        return self._security.clear_caches()

    @bridge
    def clear_stored_tokens(self):
        """Forget every stored sign-in token. Accounts stay listed and ask to sign in again when used."""
        return self._security.clear_tokens()

    @bridge
    def preview_diagnostics(self):
        """Build the redacted diagnostics in memory: {handle, files: [{name, size, redactions}], system, notes}."""
        return self._diagnostics.preview()

    @bridge
    def save_diagnostics(self, handle):
        """Write exactly what was previewed to a zip in the exports folder."""
        return self._diagnostics.save(require_str(handle, "handle", max_len=32))

    # --- audit log ---
    @bridge
    def list_audit_log(self, limit=200):
        return self._game.audit.tail(require_int(limit, "limit", 1, MAX_AUDIT))

    @bridge
    def clear_audit_log(self):
        """Empty the audit log. The clearing itself is the first entry of the new log."""
        n = self._game.audit.clear()
        self._game.audit.record("clear_audit", entries=n)
        return n

    # --- safe mode and verification ---
    @bridge
    def launch_safe_mode(self, instance_id):
        """Start with every mod off and the launcher's own JVM defaults. Mods come back when the game ends."""
        iid = _iid(instance_id)
        return self._game.launcher.launch(iid, True, None, True)

    @bridge
    def verify_instance_files(self, instance_id):
        """Read-only integrity check of the game files and installed mods. A task; the report is get_verify_report."""
        iid = _iid(instance_id)
        name = self._game.instances.get(iid)["name"]
        self._not_running(iid)
        return self._ctx.tasks.start(f"Verifying {name}", lambda t: self._game.verifier.run(iid, t)).to_dict()

    @bridge
    def get_verify_report(self, instance_id):
        return self._game.verifier.last(_iid(instance_id))

    def _not_running(self, instance_id: str) -> None:
        if self._game.launcher.is_active(instance_id):
            raise ValidationError("Stop the game first")

    # --- importing an instance from a zip ---
    @bridge
    def pick_instance_zip(self):
        """System file dialog for an instance .zip. Returns {handle, name, size}, or null if cancelled."""
        window = self._window
        if window is None:
            raise ValidationError("Choosing a file is not available here.")
        import webview   # late: tests and tooling never need a GUI backend

        kind = getattr(getattr(webview, "FileDialog", None), "OPEN", None) or webview.OPEN_DIALOG
        chosen = window.create_file_dialog(kind, allow_multiple=False, file_types=("Instance zip (*.zip)", "All files (*.*)"))
        return self._game.modpacks.pick(Path(chosen[0])) if chosen else None

    @bridge
    def review_instance_import(self, handle):
        return self._game.instance_import.review(require_str(handle, "handle", max_len=32))

    @bridge
    def install_instance_import(self, handle, options):
        """Create a NEW instance from a reviewed zip. options: name, mc_version, accept_programs, use_args. Returns {instance, task}."""
        o = require_dict(options, "options")
        for key in ("name", "mc_version"):
            if not isinstance(o.get(key, ""), str) or len(o.get(key, "")) > 64:
                raise ValidationError(f"{key} must be text of up to 64 characters")
        clean = {"name": o.get("name", "").strip(), "mc_version": o.get("mc_version", "").strip(),
                 "accept_programs": o.get("accept_programs") is True, "use_args": o.get("use_args") is True}
        instance, run = self._game.instance_import.prepare_install(require_str(handle, "handle", max_len=32), clean)
        task = self._ctx.tasks.start(f"Importing {instance['name']}", run)
        return {"instance": {**instance, "state": self._game.launcher.state(instance["id"])}, "task": task.to_dict()}
