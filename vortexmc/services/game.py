"""Builds the game services once, around the shared context."""
from __future__ import annotations

from ..core.aioloop import BackgroundLoop
from ..core.context import AppContext
from .accounts import Accounts
from .downloader import Downloader
from .horizon import Horizon
from .horizon_server import HorizonServer
from .instances import Instances
from .java import JavaManager
from .launch import Launcher
from .loaders import Loaders
from .mojang import Mojang
from .msa import MicrosoftAuth
from .sessions import Sessions
from .skins import Skins
from .tokenvault import TokenVault


class GameServices:
    def __init__(self, ctx: AppContext):
        self.loop = BackgroundLoop()
        self.downloader = Downloader(self.loop, lambda: ctx.config.get()["downloads"]["max_parallel"])
        self.mojang = Mojang(ctx.paths, self.downloader)
        self.java = JavaManager(ctx.paths, self.downloader)
        self.loaders = Loaders(ctx.paths, self.downloader, self.mojang)
        self.instances = Instances(ctx.paths.instances_dir)
        self.accounts = Accounts(ctx.paths.root / "accounts.json")
        auth = MicrosoftAuth(lambda: ctx.secrets.require("microsoft_client_id"))
        self.sessions = Sessions(self.accounts, auth, TokenVault(ctx.paths.root / "tokens.json"), ctx.tasks, ctx.bus)
        self.skins = Skins(self.sessions, ctx.paths.root / "skins")
        self.horizon = Horizon(ctx.paths, self.downloader, self.mojang, self.java)
        self.horizon_server = HorizonServer(self.horizon.root / "server", self.horizon)
        self.launcher = Launcher(ctx.bus, ctx.tasks, self.instances, self.accounts, self.mojang, self.java, self.horizon,
                                 self.sessions, self.loaders)
