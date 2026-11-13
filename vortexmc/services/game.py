"""Builds the game services once, around the shared context."""
from __future__ import annotations

import logging
import shutil
import time

from ..core.aioloop import BackgroundLoop
from ..core.audit import AuditLog
from ..core.config import microsoft_login_enabled
from ..core.context import AppContext
from .account_sessions import AccountSessions
from .accounts import Accounts
from .authlib_injector import AuthlibInjector
from .offline_skin_server import OfflineSkinServer
from .ely_sessions import ElySessions
from .ely_skins import ElySkins
from .elyby import ElyAuth
from .content import Content
from .home_servers import HomeServers
from .apicache import ApiCache
from .local_skins import LocalSkins, SkinRouter
from .saved_skins import SavedSkins
from .skin_catalog import SkinCatalog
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
from .horizon_channels import HorizonChannels
from .horizon_config import HorizonConfig
from .horizon_mods import HorizonMods
from .horizon_native import HorizonNative
from .horizon_packs import HorizonPacks
from .horizon_sets import Sets
from .horizon_store import ModStore
from .horizon_server import HorizonServer
from .importers import Importers
from .instance_import import InstanceImport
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
from .pack_engines import Engines
from .pack_formats import PackFormats
from .pack_horizon import HorizonResourcePacks
from .pack_install import PackInstall
from .pack_presets import ShaderPresets
from .pack_scan import PackScan
from .pack_updates import PackUpdates
from .packs import Packs
from .perf import Perf
from .prefetch import Prefetcher
from .removal import Removal
from .provenance import Provenance
from .repair import Repair
from .safe_mode import SafeMode
from .mod_icons import ModIcons
from .screenshots import Screenshots
from .servers import Servers
from .storage_usage import StorageUsage
from .trash import Trash
from .sessions_offline import OfflineSessions, OfflineSkins
from .verify import Verifier
from .worlds import Worlds
from .world_transfer import WorldTransfer
from .world_trash import WorldTrash


log = logging.getLogger(__name__)
TMP_KEEP = 86400
TMP_PREFIXES = ("content-", "modpack-", "import-", "restore-", "backup-", "horizon-")


class GameServices:
    def __init__(self, ctx: AppContext):
        self.ctx = ctx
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
            self.sessions, self.skins = _microsoft(ctx, self.accounts, self.audit)
        else:  # no Microsoft module is even imported
            self.sessions, self.skins = OfflineSessions(self.accounts, ctx.bus), OfflineSkins()
        # Ely.by accounts: their own sign-in, kept beside Microsoft's. Its vault is Microsoft's when there is one.
        base_sessions, self._ely_vault = self.sessions, None
        publish = lambda: self.sessions.publish()
        ely_skins = ElySkins(ctx.paths.root / "skins_ely", self.accounts, publish)
        self.sessions = AccountSessions(base_sessions, ElySessions(self.accounts, ElyAuth(), self._vault, publish, self.audit, ely_skins), ctx.bus)
        # Offline profiles can show a custom skin in VortexMC; Microsoft ones keep their own service.
        self.skins = SkinRouter(self.accounts, LocalSkins(ctx.paths.root / "skins_local", self.accounts, publish), self.skins, ely_skins)
        self.skin_catalog, self.saved_skins = SkinCatalog(ApiCache(ctx.paths.db_file)), SavedSkins(ctx.paths.root / "skins_saved")
        self.horizon = Horizon(ctx.paths, self.downloader, self.mojang, self.java)
        self.horizon_server = HorizonServer(self.horizon.root / "server", self.horizon)
        self.launcher = Launcher(ctx.bus, ctx.tasks, self.instances, self.accounts, self.mojang, self.java, self.horizon,
                                 self.sessions, self.loaders)
        self.horizon_native = HorizonNative(ctx.paths, self.horizon, self.instances, self.downloader, self.audit, self.launcher.is_active)
        self.horizon.native = self.horizon_native
        self.horizon_channels = self.horizon.channels = HorizonChannels(self.horizon, self.horizon_native, self.instances, self.audit, self.launcher.is_active)
        self.content = Content(ctx.paths, self.downloader, self.instances, self.launcher.is_active,
                               lambda: ctx.secrets.get("curseforge_api_key"))
        self.trash = Trash(ctx.paths, self.audit, lambda: ctx.config.get()["trash"], ctx.bus, self.launcher.is_active)
        self.worlds = Worlds(self.instances, self.launcher.is_active)
        self.storage_usage = StorageUsage(ctx.paths, self.instances)
        self.backups = Backups(ctx.paths, self.instances, self.worlds, self.launcher.is_active)
        self.world_trash = WorldTrash(ctx.paths, self.instances, self.audit, lambda: ctx.config.get()["world_trash"], ctx.bus, self.launcher.is_active)
        self.removal = Removal(self.instances, self.worlds, self.backups, self.trash, self.audit, self.launcher.is_active, self.world_trash)
        self.world_transfer = WorldTransfer(self.instances, self.worlds, self.world_trash, self.backups, self.audit,
                                            self.launcher.is_active, self.mojang.client_jar)
        self.screenshots = Screenshots(self.instances, self.trash, ctx.paths.cache_dir / "thumbs")
        self.mod_icons = ModIcons(ctx.paths.cache_dir / "modicons", self.instances.game_dir)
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
        self.health.native_mods = lambda game_dir: ModStore(game_dir).enabled_native()
        self.horizon_native.on_changed = self.health.check   # a finished build re-checks the instance and tells the UI
        self.mods.problems = self.health.problems_by_mod
        self.provenance = Provenance(self.instances, self.content.store)
        self.mods.provenance = self.provenance
        self.verifier = Verifier(self.instances, self.repair, self.provenance, self.audit)
        self.launcher.gate, self.launcher.crashes = self.health.gate, self.crashes
        self.launcher.injector, self.launcher.look = AuthlibInjector(ctx.paths.root / "authlib", self.downloader), self.skins.look
        self.launcher.offline_skins = OfflineSkinServer()
        self.safe_mode = SafeMode(self.instances, self.audit)
        self.pack_formats = PackFormats(self.mojang.client_jar)
        self.pack_scan = PackScan(self.instances, self.content.store, self.pack_formats)
        self.pack_scan.provenance = self.provenance
        self.pack_engines = Engines(self.instances, self.mods, self.content.clients)
        self.packs = Packs(self.pack_scan, self.pack_engines, ShaderPresets(self.pack_engines), self.content.store, self.content.snapshots,
                           self.trash, self.pack_formats, self.audit, self.launcher.is_active, self.instances)
        self.pack_install = PackInstall(self.instances, self.audit, self.launcher.is_active)
        self.horizon_mods = HorizonMods(self.horizon_native, self.instances, self.audit, self.launcher.is_active)
        self.horizon_packs = HorizonPacks(ctx.paths, self.horizon_mods, self.audit)
        self.pack_scan.registry = self.horizon_mods.registry
        self.pack_scan.horizon_rows = lambda instance: self.horizon_mods.rows(instance, self.horizon_native.store(instance["id"]))
        self.horizon_mods.resource_packs = HorizonResourcePacks(self.horizon_mods.registry, self.instances, self.content.snapshots, self.packs, self.audit)
        self.pack_updates = PackUpdates(self.content, self.mod_updates, self.packs, self.horizon_mods.resource_packs)
        self.horizon_sets = Sets(self.horizon_native, self.launcher.is_active, self.audit)
        self.horizon_config = HorizonConfig(self.instances, self.launcher.is_active)
        self.horizon_native.keep_sets = self.horizon_sets.keep_builds
        self.fixes.horizon_mods, self.fixes.trash = self.horizon_mods, self.trash
        self.health.horizon_facts = self._horizon_facts
        self.launcher.safe, self.launcher.audit = self.safe_mode, self.audit
        self.modpacks = Modpacks(ctx.paths, self.downloader, self.instances, self.content, self.mojang, self.loaders.meta, self.launcher.is_active)
        self.modpack_updates = ModpackUpdates(self.modpacks)
        self.instance_import = InstanceImport(ctx.paths, self.instances, self.mojang, self.modpacks.files)
        self.instance_import.audit = self.audit
        self.importers = Importers(ctx.paths, self.instances, self.mojang, self.content.store, self.content.clients["modrinth"],
                                   loaders=self.loaders, prepare=self.repair.verify)
        self.importers.audit = self.audit
        self.content.applier.audit = self.modpacks.applier.audit = self.modpacks.audit = self.audit
        self.exporter = Exporter(ctx.paths, self.instances, self.content.store, self.content.clients["modrinth"], self.launcher.is_active)


    def _vault(self):
        """The keychain vault the sign-ins share: Microsoft's when it is on, else one built on first use."""
        shared = getattr(self.sessions.base, "vault", None)
        if shared is not None:
            return shared
        if self._ely_vault is None:
            from .tokenvault import TokenVault   # only when an Ely.by sign-in needs a keychain
            self._ely_vault = TokenVault()
        return self._ely_vault

    def _horizon_facts(self, instance_id: str) -> dict:
        native = self.horizon_native
        instance, store = native._instance(instance_id)
        on = self.horizon_mods._on_native(store)
        return {"rows": self.horizon_mods.rows(instance, store), "status": native._status(store, on), "requires": self.horizon_packs.requires(store)}

    def maintain(self) -> None:
        """Housekeeping after start (off the UI's critical path). One failing step never skips the next: putting
        safe-mode mods back matters more than expiring the trash."""
        steps = (self.safe_mode.recover_all, self.sessions.renew_due, self.trash.enforce, self.sweep_tmp,
                 lambda: self.content.snapshots.purge_old(self.trash.keep_seconds, self.instances),
                 self.world_transfer.sweep, self.world_trash.tick)
        for step in steps:
            try:
                step()
            except Exception:
                log.exception("A startup housekeeping step failed")

    def sweep_tmp(self) -> None:
        """Working folders a crash left in tmp/. Partial downloads have their own rules (Downloader.sweep_staging)."""
        cutoff = time.time() - TMP_KEEP
        for path in self.ctx.paths.tmp_dir.glob("*"):
            if path.name.startswith(TMP_PREFIXES) and path.stat().st_mtime < cutoff:
                shutil.rmtree(path, ignore_errors=True) if path.is_dir() else path.unlink(missing_ok=True)

    def close(self) -> None:
        """Let go of network clients at exit."""
        for client in self.content.clients.values():
            http = getattr(client, "http", None)
            if http is not None:
                http.close()


def _microsoft(ctx: AppContext, accounts: Accounts, audit):
    """The Microsoft stack, imported only when the flag is on."""
    from .msa import MicrosoftAuth
    from .sessions import Sessions
    from .skins import Skins
    from .tokenvault import TokenVault

    auth = MicrosoftAuth(ctx.secrets.microsoft)
    vault = TokenVault()
    vault.adopt_file(ctx.paths.root / "tokens.json")
    sessions = Sessions(accounts, auth, vault, ctx.tasks, ctx.bus, audit)
    return sessions, Skins(sessions, ctx.paths.root / "skins")
