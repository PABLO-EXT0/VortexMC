"""Builds the game services once, around the shared context."""
from __future__ import annotations

from ..core.aioloop import BackgroundLoop
from ..core.audit import AuditLog
from ..core.config import microsoft_login_enabled
from ..core.context import AppContext
from .accounts import Accounts
from .content import Content
from .home_servers import HomeServers
from .local_skins import LocalSkins, SkinRouter
from .quickplay import QuickPlay
from .backups import Backups
from .crash import Crashes
from .download_center import DownloadCenter
from .download_queue import DownloadQueue
from .downloader import Downloader
from .fast_mode import FastMode
from .health import Health
from .health_cache import HealthCache
from .health_fixes import Fixes
from .health_remote import Remote
from .health_scan import ModIndex
from .horizon import Horizon
from .horizon_server import HorizonServer
from .instances import Instances
from .java import JavaManager
from .launch import Launcher
from .loaders import Loaders
from .mod_updates import ModUpdates
from .modpack_export import Exporter
from .modpack_update import ModpackUpdates
from .modpacks import Modpacks
from .mods import Mods
from .mojang import Mojang
from .perf import Perf
from .prefetch import Prefetcher
from .removal import Removal
from .repair import Repair
from .screenshots import Screenshots
from .servers import Servers
from .trash import Trash
from .sessions_offline import OfflineSessions, OfflineSkins
from .worlds import Worlds


class GameServices:
    def __init__(self, ctx: AppContext):
        self.loop = BackgroundLoop()
        self.audit = AuditLog(ctx.paths.audit_file)
        self.queue = DownloadQueue(ctx.paths.downloads_db, ctx.paths.root, self.audit)
        self.downloader = Downloader(self.loop, lambda: ctx.config.get()["downloads"]["max_parallel"],
                                     queue=self.queue, staging=ctx.paths.staging_dir)
        self.downloads = DownloadCenter(self.queue, self.downloader, ctx.tasks, ctx.bus,
                                        lambda: ctx.config.get()["downloads"], self.audit)
        self.mojang = Mojang(ctx.paths, self.downloader)
        self.java = JavaManager(ctx.paths, self.downloader)
        self.loaders = Loaders(ctx.paths, self.downloader, self.mojang)
        self.instances = Instances(ctx.paths.instances_dir)
        self.accounts = Accounts(ctx.paths.root / "accounts.json")
        if microsoft_login_enabled():
            self.sessions, self.skins = _microsoft(ctx, self.accounts)
        else:  # no Microsoft module is even imported
            self.sessions, self.skins = OfflineSessions(self.accounts, ctx.bus), OfflineSkins()
        # Offline profiles can show a custom skin in VortexMC; Microsoft ones keep their own service.
        self.skins = SkinRouter(self.accounts, LocalSkins(ctx.paths.root / "skins_local", self.accounts, lambda: self.sessions.publish()), self.skins)
        self.horizon = Horizon(ctx.paths, self.downloader, self.mojang, self.java)
        self.horizon_server = HorizonServer(self.horizon.root / "server", self.horizon)
        self.launcher = Launcher(ctx.bus, ctx.tasks, self.instances, self.accounts, self.mojang, self.java, self.horizon,
                                 self.sessions, self.loaders)
        self.content = Content(ctx.paths, self.downloader, self.instances, self.launcher.is_active,
                               lambda: ctx.secrets.get("curseforge_api_key"))
        self.trash = Trash(ctx.paths, self.audit, lambda: ctx.config.get()["trash"], ctx.bus, self.launcher.is_active)
        self.worlds = Worlds(self.instances, self.launcher.is_active)
        self.backups = Backups(ctx.paths, self.instances, self.worlds, self.launcher.is_active)
        self.removal = Removal(self.instances, self.worlds, self.backups, self.trash, self.audit, self.launcher.is_active)
        self.screenshots = Screenshots(self.instances, self.trash)
        self.servers = Servers(self.instances, self.launcher.is_active)
        self.home_servers = HomeServers(ctx.paths.root / "home_servers.json")
        self.quickplay = QuickPlay(self.worlds, self.servers, self.home_servers)
        self.perf = Perf(self.instances, self.launcher.is_active)
        self.fast = FastMode(self.content, self.instances, self.launcher.is_active)
        self.mods = Mods(self.instances, self.content.store, self.content.snapshots, self.launcher.is_active, self.trash)
        self.mod_updates = ModUpdates(self.content, self.mods)
        self.prefetch = Prefetcher(self.content, self.mod_updates, self.instances,
                                   lambda: {**ctx.config.get()["launcher"], "lite": ctx.config.get()["ui"]["lite"]})
        self.crashes = Crashes(self.instances)
        self.repair = Repair(self.instances, self.mojang, self.loaders, self.launcher.java_for, self.launcher.is_active)
        cache = HealthCache(ctx.paths.root / "health.db")
        self.mod_index = ModIndex(cache)
        self.health = Health(self.instances, self.content.store, self.repair, self.crashes, cache,
                             Remote(cache, lambda: self.content.clients["modrinth"]), ctx.bus, self.mod_index)
        self.fixes = Fixes(self.health, self.instances, self.mods, self.mod_updates, self.loaders, self.mojang, self.java,
                           self.repair, ctx.tasks, self.launcher.java_for, self.launcher.is_active)
        self.mods.problems = self.health.problems_by_mod
        self.launcher.gate, self.launcher.crashes = self.health.gate, self.crashes
        self.modpacks = Modpacks(ctx.paths, self.downloader, self.instances, self.content, self.mojang, self.loaders.meta, self.launcher.is_active)
        self.modpack_updates = ModpackUpdates(self.modpacks)
        self.exporter = Exporter(ctx.paths, self.instances, self.content.store, self.content.clients["modrinth"], self.launcher.is_active)


    def maintain(self) -> None:
        """Housekeeping after start (off the UI's critical path): expire the trash, drop old undo history."""
        self.trash.enforce()
        self.content.snapshots.purge_old(self.trash.keep_seconds, self.instances)


def _microsoft(ctx: AppContext, accounts: Accounts):
    """The Microsoft stack, imported only when the flag is on."""
    from .msa import MicrosoftAuth
    from .sessions import Sessions
    from .skins import Skins
    from .tokenvault import TokenVault

    auth = MicrosoftAuth(lambda: ctx.secrets.require("microsoft_client_id"))
    sessions = Sessions(accounts, auth, TokenVault(ctx.paths.root / "tokens.json"), ctx.tasks, ctx.bus)
    return sessions, Skins(sessions, ctx.paths.root / "skins")
