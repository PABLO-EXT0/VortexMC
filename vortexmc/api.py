"""pywebview bridge. Thin: validate args, call services, return JSON.

Every public method is exposed to JS as window.pywebview.api.<name>. Keep all state in
underscore-prefixed attributes (pywebview would otherwise try to expose them too).
"""
from __future__ import annotations

import logging
import platform
import sys
import time

from . import APP_NAME, __version__
from .api_accounts import AccountsApi
from .api_app import AppApi
from .api_appearance import AppearanceApi
from .api_content import ContentApi
from .api_feel import FeelApi
from .api_game import GameApi
from .api_health import HealthApi
from .api_home import HomeApi
from .api_home_media import HomeMediaApi
from .api_horizon import HorizonApi
from .api_horizon_mods import HorizonModsApi
from .api_horizon_native import HorizonNativeApi
from .api_import import ImportApi
from .api_loaders import LoaderApi
from .api_media import MediaApi
from .api_mods import ModsApi
from .api_modpacks import ModpacksApi
from .api_packs import PacksApi
from .api_perf import PerfApi
from .api_security import SecurityApi
from .api_skins import SkinsApi
from .api_worlds import WorldsApi
from .api_world_transfer import WorldTransferApi
from .api_util import bridge, require_dict, require_int, require_str
from .core.config import microsoft_login_enabled, owner_gate_enabled
from .core.context import AppContext
from .core.errors import ValidationError
from .core.osutil import open_path
from .core.tasks import Task
from .services.app_services import AppServices
from .services.diagnostics import Diagnostics
from .services.game import GameServices
from .services.security_center import SecurityCenter

log = logging.getLogger("vortexmc.ui")


def _demo_task(seconds: int):
    def run(task: Task) -> None:
        steps = max(1, seconds * 10)
        for i in range(steps):
            task.check_cancelled()
            time.sleep(0.1)
            task.update((i + 1) / steps, f"Step {i + 1} of {steps}")
    return run


class Api(AppApi, AppearanceApi, HomeMediaApi, AccountsApi, GameApi, HorizonApi, HorizonNativeApi, HorizonModsApi, LoaderApi, ContentApi, ModsApi, PacksApi, ModpacksApi, HealthApi, PerfApi, WorldsApi, MediaApi, HomeApi, FeelApi, SecurityApi, ImportApi, WorldTransferApi, SkinsApi):
    def __init__(self, ctx: AppContext):
        self._ctx = ctx
        self._game = GameServices(ctx)
        self._app = AppServices(ctx, self._game)
        self._security = SecurityCenter(ctx, self._game.audit, self._game.sessions)
        self._diagnostics = Diagnostics(ctx, self._game, self._game.audit)

    @bridge
    def app_info(self):
        c = self._ctx
        return {"name": APP_NAME, "version": __version__, "platform": sys.platform,
                "python": platform.python_version(), "data_dir": str(c.paths.root),
                "configured": c.secrets.status(), "microsoft_problem": c.secrets.microsoft_problem(), "features": {"microsoft_login": microsoft_login_enabled(), "owner_gate": microsoft_login_enabled() and owner_gate_enabled()},
                "warnings": list(c.config.warnings)}

    @bridge
    def get_config(self):
        return self._ctx.config.get()

    @bridge
    def set_config(self, patch):
        config = self._ctx.config.update(require_dict(patch, "patch"))
        self._app.apply_config()   # tray and Discord presence follow their settings at once
        return config

    @bridge
    def get_paths(self):
        return self._ctx.paths.as_dict()

    @bridge
    def open_folder(self, which):
        key = require_str(which, "which", max_len=32)
        path = self._ctx.paths.folder(key)
        if path is None:
            raise ValidationError(f"Unknown folder: {key}")
        path.mkdir(parents=True, exist_ok=True)
        open_path(path)
        return str(path)

    @bridge
    def get_log_tail(self, limit=200):
        return self._ctx.logs.tail(require_int(limit, "limit", 1, 1000))

    @bridge
    def list_tasks(self):
        return self._ctx.tasks.list()

    @bridge
    def start_demo_task(self, seconds=3):
        n = require_int(seconds, "seconds", 1, 60)
        return self._ctx.tasks.start(f"Demo task ({n}s)", _demo_task(n)).to_dict()

    @bridge
    def cancel_task(self, task_id):
        return self._ctx.tasks.cancel(require_str(task_id, "task_id", max_len=64))

    @bridge
    def report_ui_error(self, message, stack=""):
        log.error("UI error: %s\n%s", require_str(message, "message", max_len=2000),
                  stack[:8000] if isinstance(stack, str) else "")
        return True
