"""Bridge methods for screenshots and the server list. Mixed into Api."""
from __future__ import annotations

from urllib.parse import quote

from .api_util import bridge, require_int, require_str
from .core.errors import ValidationError
from .core.osutil import open_path
from .services.game import GameServices


class MediaApi:
    _ctx = None   # provided by Api
    _game: GameServices = None  # provided by Api
    _shots_token = ""   # set by main once the UI server has one; shots are served only under it

    def _mid(self, instance_id) -> str:
        instance_id = require_str(instance_id, "instance_id", max_len=64)
        self._game.instances.get(instance_id)
        return instance_id

    @bridge
    def list_screenshots(self, instance_id):
        """Screenshots newest first, each with a url the page can show (only this window can load it)."""
        iid = self._mid(instance_id)
        rows = self._game.screenshots.list(iid)
        for r in rows:
            r["url"] = f"/shots/{self._shots_token}/{iid}/{quote(r['name'])}" if self._shots_token else ""
        return rows

    @bridge
    def delete_screenshot(self, instance_id, name):
        """Moves the screenshot to the trash. Returns its trash id, so the UI can offer Undo."""
        return self._game.screenshots.delete(self._mid(instance_id), name)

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
