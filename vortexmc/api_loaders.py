"""Bridge methods for mod loaders. Mixed into Api."""
from __future__ import annotations

from .api_util import bridge, require_str
from .core.errors import ValidationError
from .services.game import GameServices
from .services.loader_meta import LOADERS, check_loader


class LoaderApi:
    _ctx = None   # provided by Api
    _game: GameServices = None  # provided by Api

    @bridge
    def list_loader_games(self, loader, refresh=False):
        """Minecraft versions a loader supports."""
        return self._game.loaders.meta.games(check_loader(loader), refresh is True)

    @bridge
    def list_loader_versions(self, loader, mc_version, refresh=False):
        """Loader builds for one Minecraft version, newest first, the recommended one marked."""
        return self._game.loaders.meta.versions(check_loader(loader), require_str(mc_version, "mc_version", max_len=64),
                                                refresh is True)

    @bridge
    def set_instance_loader(self, instance_id, loader="", version=""):
        """Switch an instance to another loader or loader build ("" for plain Minecraft). Runs as a task."""
        instance_id = require_str(instance_id, "instance_id", max_len=64)
        loader = loader if isinstance(loader, str) else ""
        loader = "" if loader == "vanilla" else loader
        if loader:
            check_loader(loader)
        if not isinstance(version, str):
            raise ValidationError("version must be text")
        game = self._game
        if game.launcher.is_active(instance_id):
            raise ValidationError("Stop the game first")
        instance = game.instances.get(instance_id)

        def run(task):
            meta = game.mojang.meta(instance["mc_version"])
            java = game.launcher.java_for(instance, meta, task, (0.0, 0.05)) if loader in ("forge", "neoforge") else ""
            updated = game.loaders.switch(game.instances, instance, loader, version, java, task)
            return {**updated, "state": game.launcher.state(instance_id)}

        name = f"Installing {LOADERS[loader]} for {instance['name']}" if loader else f"Removing the loader from {instance['name']}"
        return self._ctx.tasks.start(name, run).to_dict()
