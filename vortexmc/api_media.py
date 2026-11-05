"""Bridge methods for screenshots and the server list. Mixed into Api."""
from __future__ import annotations

from pathlib import Path

from .api_util import bridge, require_int, require_str
from .core.errors import ValidationError
from .core.osutil import open_path
from .services.game import GameServices


class MediaApi:
    _ctx = None   # provided by Api
    _game: GameServices = None  # provided by Api
    _window = None
    _shots_token = ""   # set by main once the UI server has one; shots are served only under it

    def _mid(self, instance_id) -> str:
        instance_id = require_str(instance_id, "instance_id", max_len=64)
        self._game.instances.get(instance_id)
        return instance_id

    def _shot_urls(self, iid: str, row: dict | None) -> dict | None:
        if row and self._shots_token:
            base = f"/shots/{self._shots_token}/{iid}/{row['id']}"
            row.update(url=base, thumb_url=f"{base}.thumb" if row["thumb"] else "")
        elif row:
            row.update(url="", thumb_url="")
        return row

    @bridge
    def list_screenshots(self, instance_id, limit=0):
        """Newest first, each with an id and a url the page can show (only this window can load it)."""
        iid = self._mid(instance_id)
        return [self._shot_urls(iid, r) for r in self._game.screenshots.list(iid, require_int(limit, "limit", 0, 5000))]

    @bridge
    def screenshots_signature(self, instance_id):
        """Cheap: changes when the folder does. The open gallery polls this."""
        return self._game.screenshots.signature(self._mid(instance_id))

    @bridge
    def latest_screenshot(self, instance_id):
        """The newest screenshot of an instance, or null. For Home and instance cards."""
        iid = self._mid(instance_id)
        return self._shot_urls(iid, self._game.screenshots.latest(iid))

    @bridge
    def get_screenshot_wallpaper(self, instance_id):
        iid = self._mid(instance_id)
        return self._shot_urls(iid, self._game.screenshots.wallpaper(iid))

    @bridge
    def set_screenshot_wallpaper(self, instance_id, shot):
        """Pins a screenshot as this instance's Home picture. "" goes back to the newest one."""
        iid = self._mid(instance_id)
        self._game.screenshots.set_wallpaper(iid, require_str(shot, "shot", max_len=24, allow_empty=True))
        return True

    @bridge
    def put_screenshot_thumb(self, instance_id, shot, data):
        return self._game.screenshots.put_thumb(self._mid(instance_id), shot, data)

    @bridge
    def delete_screenshot(self, instance_id, shot):
        """Moves it to the trash. Returns the trash ids, so the UI can offer Undo."""
        return self._game.screenshots.delete(self._mid(instance_id), shot)

    @bridge
    def delete_screenshots(self, instance_id, shots):
        return self._game.screenshots.delete_many(self._mid(instance_id), shots)

    def _save_dialog(self, name: str, kinds: tuple) -> Path | None:
        if self._window is None:
            raise ValidationError("Saving a file is not available here.")
        import webview   # late: tests and tooling never need a GUI backend

        kind = getattr(getattr(webview, "FileDialog", None), "SAVE", None) or webview.SAVE_DIALOG
        chosen = self._window.create_file_dialog(kind, save_filename=name, file_types=kinds)
        if not chosen:
            return None
        return Path(chosen if isinstance(chosen, str) else chosen[0])

    @bridge
    def save_screenshot_as(self, instance_id, shot):
        """The system's save dialog. Returns true, or null if cancelled."""
        iid = self._mid(instance_id)
        path = self._game.screenshots.file(iid, shot)
        target = self._save_dialog(path.name, (f"Image (*{path.suffix})",))
        if target is None:
            return None
        self._game.screenshots.save_copy(iid, shot, target)
        return True

    @bridge
    def export_screenshots(self, instance_id, shots):
        """Zips the picked screenshots to where the player says. Returns how many, or null if cancelled."""
        iid = self._mid(instance_id)
        target = self._save_dialog("screenshots.zip", ("Zip archive (*.zip)",))
        return None if target is None else self._game.screenshots.export_zip(iid, shots, target)

    @bridge
    def open_screenshots_folder(self, instance_id):
        folder = self._game.screenshots.folder(self._mid(instance_id))
        folder.mkdir(parents=True, exist_ok=True)
        open_path(folder)
        return str(folder)

    @bridge
    def list_servers(self, instance_id):
        return self._game.servers.list(self._mid(instance_id))

    @bridge
    def add_server(self, instance_id, name, address):
        return self._game.servers.add(self._mid(instance_id), name, address)

    @bridge
    def update_server(self, instance_id, index, name, address):
        return self._game.servers.update(self._mid(instance_id), require_int(index, "index", 0, 10_000), name, address)

    @bridge
    def remove_server(self, instance_id, index):
        return self._game.servers.remove(self._mid(instance_id), require_int(index, "index", 0, 10_000))

    @bridge
    def ping_servers(self, instance_id, indices=None):
        """Ask the chosen servers (all when omitted) who is online. Only runs when the player asks. Returns {index: result}."""
        if indices is not None:
            if not isinstance(indices, list) or len(indices) > 64:
                raise ValidationError("indices must be a short list")
            indices = [require_int(i, "index", 0, 10_000) for i in indices]
        return {str(k): v for k, v in self._game.servers.ping(self._mid(instance_id), indices).items()}
