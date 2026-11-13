"""Prepare and start a game: files, Java, command line."""
from __future__ import annotations

import logging
import os
import re
import threading
import time
from dataclasses import dataclass
from pathlib import Path
from typing import Callable, Protocol

from .. import APP_NAME, __version__
from ..core.config import owner_gate_enabled
from ..core.errors import FileSystemError, NotFoundError, TaskCancelled, ValidationError, VortexError
from ..core.events import EventBus
from ..core.security import redact_text
from ..core.tasks import Task, TaskManager
from .accounts import Accounts
from .gameproc import GameSession
from .health import LaunchBlocked
from .horizon import Horizon, exit_hint
from .instances import Instances, split_args
from .java import JavaManager
from .java_detect import probe
from .loaders import Loaders
from .mojang import Mojang
from .mojang_rules import OsInfo, expand_args
from .quickplay import supported as quick_play_supported
from .skin_override import skin_mod_in


class SessionsLike(Protocol):
    """What the launcher needs from Sessions or OfflineSessions."""

    def require_owner(self) -> None: ...
    def game_auth(self, account: dict) -> dict: ...
    def owner_launch(self, selected: str | None = None) -> tuple: ...


log = logging.getLogger(__name__)

TOKEN = re.compile(r"\$\{([A-Za-z0-9_]+)\}")
SECRET_FLAGS = {"--accessToken", "--session", "--xuid"}
ACTIVE = ("preparing", "running")
STOP_ALL_WAIT = 9.0   # a little over gameproc.STOP_WAIT, so a game that ignores the request is forced first


@dataclass
class LaunchPlan:
    meta: dict
    java: str
    account: dict
    game_dir: Path
    natives_dir: Path
    classpath: list[Path]
    client_jar: Path
    assets_root: Path
    log_arg: str = ""
    log_config: Path | None = None
    memory_mb: int = 4096
    width: int = 0
    height: int = 0
    jvm_args: str = ""
    libraries_dir: Path | None = None
    quick: dict | None = None      # {"singleplayer": folder} or {"multiplayer": "host:port"}, already resolved
    agents: tuple[str, ...] = ()   # JVM agent options (Ely.by's authlib-injector), added as they are: never filled in


def fill(arg: str, values: dict[str, str]) -> str:
    return TOKEN.sub(lambda m: values.get(m.group(1), m.group(0)), arg)


def legacy_jvm(os_info: OsInfo) -> list[str]:
    """Versions before 1.13 list no JVM arguments, so these are the launcher's to supply."""
    out = []
    if os_info.name == "osx":
        out.append("-XstartOnFirstThread")
    elif os_info.name == "windows":
        out.append("-XX:HeapDumpPath=MojangTricksIntelDriversForPerformance_javaw.exe_minecraft.exe.heapdump")
    return out + ["-Djava.library.path=${natives_directory}", "-Dminecraft.launcher.brand=${launcher_name}",
                  "-Dminecraft.launcher.version=${launcher_version}", "-cp", "${classpath}"]


def build_command(plan: LaunchPlan, os_info: OsInfo) -> list[str]:
    meta = plan.meta
    account = plan.account
    sized = bool(plan.width and plan.height)
    index_id = str((meta.get("assetIndex") or {}).get("id", meta.get("assets", "legacy")))
    assets_virtual = plan.assets_root / "virtual" / index_id
    values = {
        "auth_player_name": account["name"], "auth_uuid": account["uuid"], "auth_access_token": account["token"],
        "auth_session": f"token:{account['token']}:{account['uuid']}" if account["online"] else "0",
        "auth_xuid": account["xuid"], "clientid": "0", "user_type": account["user_type"],
        "user_properties": "{}", "version_name": str(meta.get("id", "")),
        "version_type": str(meta.get("type", "release")), "game_directory": str(plan.game_dir),
        "assets_root": str(plan.assets_root), "game_assets": str(assets_virtual),
        "assets_index_name": index_id, "natives_directory": str(plan.natives_dir),
        "launcher_name": APP_NAME, "launcher_version": __version__,
        "classpath": os.pathsep.join(str(p) for p in [*plan.classpath, plan.client_jar]),
        "library_directory": str(plan.libraries_dir or ""), "classpath_separator": os.pathsep,
        "resolution_width": str(plan.width), "resolution_height": str(plan.height),
    }
    features = {"has_custom_resolution": sized}
    if plan.quick:
        features.update({"has_quick_plays_support": True, "is_quick_play_singleplayer": "singleplayer" in plan.quick,
                         "is_quick_play_multiplayer": "multiplayer" in plan.quick, "is_quick_play_realms": False})
        values.update({"quickPlayPath": "quickPlay/vortexmc.json", "quickPlaySingleplayer": plan.quick.get("singleplayer", ""),
                       "quickPlayMultiplayer": plan.quick.get("multiplayer", ""), "quickPlayRealms": ""})
    arguments = meta.get("arguments")
    custom = split_args(plan.jvm_args) if plan.jvm_args else None
    if isinstance(arguments, dict):
        defaults = expand_args(arguments.get("default-user-jvm"), os_info, features)
        jvm = expand_args(arguments.get("jvm"), os_info, features)
        game = expand_args(arguments.get("game"), os_info, features)
    else:
        defaults, jvm = [], legacy_jvm(os_info)
        game = str(meta.get("minecraftArguments", "")).split()
        if sized:
            game += ["--width", "${resolution_width}", "--height", "${resolution_height}"]
    if plan.log_arg and plan.log_config:
        jvm = [fill(plan.log_arg, {"path": str(plan.log_config)}), *jvm]
    # The explicit -Xmx wins over the heap-percentage defaults some versions ship.
    user = custom if custom is not None else defaults
    return [plan.java, *user, f"-Xmx{plan.memory_mb}M", *plan.agents, *[fill(a, values) for a in jvm],
            str(meta["mainClass"]), *[fill(a, values) for a in game]]


def redact(command: list[str]) -> str:
    out = list(command)
    for i, arg in enumerate(out[:-1]):
        if arg in SECRET_FLAGS:
            out[i + 1] = "***"
    return " ".join(out)


class Launcher:
    def __init__(self, bus: EventBus, tasks: TaskManager, instances: Instances, accounts: Accounts,
                 mojang: Mojang, java: JavaManager, horizon: Horizon | None = None, sessions: SessionsLike | None = None,
                 loaders: Loaders | None = None):
        self.bus, self.tasks, self.instances = bus, tasks, instances
        self.accounts, self.mojang, self.java, self.horizon = accounts, mojang, java, horizon
        self.sessions, self.loaders = sessions, loaders
        self._sessions: dict[str, GameSession] = {}
        self._lock = threading.Lock()
        self.gate: Callable[[str, bool], dict] | None = None     # the compatibility check, set by GameServices
        self.crashes = None                                      # crash history, set by GameServices
        self.safe = None                                         # SafeMode, set by GameServices
        self.audit = None                                        # local audit log, set by GameServices
        self.offline_skins = None                                # OfflineSkinServer, set by GameServices
        self.injector = None                                     # AuthlibInjector, for Ely.by accounts, set by GameServices
        self.look = None                                         # account -> {"skin", "model"} for Horizon's offline skins, set by GameServices

    def state(self, instance_id: str) -> str:
        session = self._sessions.get(instance_id)
        return session.state if session else "idle"

    def is_active(self, instance_id: str) -> bool:
        return self.state(instance_id) in ACTIVE

    def any_active(self) -> bool:
        return any(s.state in ACTIVE for s in list(self._sessions.values()))

    def launch(self, instance_id: str, confirmed: bool = False, quick: dict | None = None, safe: bool = False) -> dict:
        instance = self.instances.get(instance_id)
        if self.safe is not None and not safe and not self.is_active(instance_id) and self.safe.active(instance_id):
            self.safe.restore(instance_id)   # a previous safe-mode run was cut short: put the mods back first
        if quick and instance.get("type") == "horizon":
            raise ValidationError("Horizon starts from its own menu: quick play is for Java Edition instances")
        account = self.accounts.active()
        if account is None:
            raise NoAccount("Add a player profile on the Accounts page first")
        if instance.get("type") == "horizon":
            self.sessions.require_owner()
        elif account.get("needs_login") and account["type"] == "microsoft" and owner_gate_enabled():
            from .msa import SignInExpired  # only reachable with a Microsoft account, i.e. with login switched on
            raise SignInExpired(f"The sign-in for {account['name']} has expired. Sign in again on the Accounts page.")
        health = None
        if self.gate is not None and not safe:   # safe mode has no mods to check
            try:
                health = self.gate(instance_id, confirmed)
            except LaunchBlocked:
                raise
            except Exception:   # a broken checker must never stop someone from playing
                log.exception("Compatibility check failed; launching anyway")
        if instance.get("type") == "horizon":     # after the check, so a stale build reads as a finding with its fix
            self.horizon.require_prepared(instance, plain=safe)
        session = GameSession(instance_id, self.bus,
                              lambda seconds: self.instances.record_play(instance_id, seconds))
        if self.crashes is not None:
            session.on_finish = lambda code, crashed, lines: self.crashes.record_exit(
                instance_id, session.started, code, crashed, lines)
        with self._lock:
            if self.is_active(instance_id):
                raise ValidationError(f"{instance['name']} is already running")
            self._sessions[instance_id] = session
        if safe and self.safe is not None:
            session.on_end = lambda: self.safe.restore(instance_id)   # whatever way the run ends
            instance = {**instance, **self.safe.settings(instance)}
        if self.audit is not None:
            self.audit.record("launch", instance=instance_id, label=instance.get("name", ""), safe=safe, quick=bool(quick))

        def run(task: Task) -> None:
            try:
                if safe and self.safe is not None:
                    session.note("Safe mode: mods are turned off for this run and come back afterwards")
                    self.safe.begin(instance_id)
                self._prepare_and_start(task, session, instance, account, quick)
            except TaskCancelled:
                session.abort()
                raise
            except VortexError as e:
                session.fail(e.message)
                raise
            except OSError as e:
                session.fail(f"File error: {e}")
                raise FileSystemError(f"File error: {e}") from e
            except Exception as e:
                session.fail(f"Unexpected error: {e}")
                raise

        task = self.tasks.start(f"Launching {instance['name']}", run)
        session.task_id = task.id
        self.bus.emit("game", session.to_dict())
        return {**session.to_dict(), "health": health}

    def _prepare_and_start(self, task: Task, session: GameSession, instance: dict, account: dict, quick: dict | None = None) -> None:
        if instance.get("type") == "horizon":
            self._start_horizon(task, session, instance, account)
            return
        version = instance["mc_version"]
        game_dir = self.instances.folder(instance["id"])
        session.note(f"Preparing Minecraft {version}")
        task.update(0.0, "Reading version data", "files")
        meta = self.mojang.meta(version)
        if quick and not quick_play_supported(meta):
            raise ValidationError("Quick play needs Minecraft 1.20 or newer. Start this instance normally instead.")
        if instance.get("loader"):
            java = self.java_for(instance, meta, task, (0.0, 0.1), session.note)
            session.note(f"Preparing {instance['loader'].capitalize()} {instance.get('loader_version', '')}")
            meta = self.loaders.prepare(instance, meta, java, task, (0.1, 0.4))
        task.update(None, None, "files")
        libs, log_item, log_arg = self.mojang.install(meta, game_dir, task)
        task.check_cancelled()
        if not instance.get("loader"):
            java = self.java_for(instance, meta, task, (0.8, 1.0), session.note)
        task.check_cancelled()
        task.update(1.0, "Checking your sign-in", "command")
        identity = self.sessions.game_auth(account)
        if identity["online"]:
            session.secrets.append(identity["token"])
        elif account["type"] in ("microsoft", "elyby"):
            session.note("Could not renew the sign-in, starting without it: online-mode servers will refuse this player", "WARN")
        agents = ()
        if identity.get("injector") and identity["online"]:
            task.update(1.0, "Preparing Ely.by sign-in support", "command")
            agents = (self.injector.agent_arg(self.injector.ensure(task, (1.0, 1.0))),)
            session.note("Signed in with Ely.by: skins and servers use your Ely.by account")
        elif not identity["online"] and account["type"] == "offline" and self.look and self.offline_skins and (look := self.look(account)):
            # The launcher's skin for an offline player; a skin-loading mod in the instance takes priority.
            if skin_mod := skin_mod_in(game_dir):
                session.note(f"{skin_mod} is installed: its skin is used instead of the launcher's")
            else:
                try:
                    jar = self.injector.ensure(task, (1.0, 1.0))
                    root = self.offline_skins.register(account["uuid"], account["name"], look["skin"], look["model"], look.get("cape", ""))
                    agents = (self.injector.agent_arg(jar, root),)
                    session.note("Launcher skin and cape applied to this offline player" if look.get("cape") else "Launcher skin applied to this offline player")
                except (VortexError, OSError) as e:
                    session.note(f"Could not apply the launcher skin: {e}", "WARN")
        plan = LaunchPlan(
            meta=meta, java=java, account=identity, game_dir=game_dir,
            natives_dir=self.mojang.natives_dir(version), classpath=libs.classpath,
            client_jar=self.mojang.client_jar(version), assets_root=self.mojang.assets_dir,
            log_arg=log_arg, log_config=log_item.dest if log_item else None,
            memory_mb=instance.get("memory_mb", 4096), width=instance.get("width", 0),
            height=instance.get("height", 0), jvm_args=instance.get("jvm_args", ""),
            libraries_dir=self.mojang.libraries_dir, quick=quick, agents=agents)
        command = build_command(plan, self.mojang.os)
        session.note(f"Starting as {account['name']} with {java}")
        log.info("Launching %s: %s", instance["id"], redact(command))
        task.update(1.0, "Starting", "start")
        session.attach(command, game_dir)

    def _start_horizon(self, task: Task, session: GameSession, instance: dict, account: dict) -> None:
        game_dir = self.instances.folder(instance["id"])
        if self.horizon.channels:
            self.horizon.channels.before_launch(instance, task, session.note)
            instance = self.instances.get(instance["id"])
        session.note("Checking Horizon's resources")
        task.update(0.2, "Checking resources", "files")
        gate = self.sessions.owner_launch(account["id"])
        secret = gate.session           # the selected account's own, or none: an offline name plays behind the owner
        if gate.offline:
            session.note(gate.offline, "WARN")
        if secret:
            session.secrets.append(secret["access_token"])
        look = self.look(account, refresh=True) if self.look else {}   # only offline and Ely.by names have one; a session brings its own
        if look and (skin_mod := skin_mod_in(game_dir)):
            look = {}   # the mod's skin wins over the launcher's
            session.note(f"{skin_mod} is installed: its skin is used instead of the launcher's")
        plan = self.horizon.plan(instance, account, game_dir, secret, look)
        if look:
            session.note(f"Offline skin{' and cape' if look.get('cape') else ''} handed to Horizon (builds that predate them ignore them)")
        task.check_cancelled()
        online = plan.stdin is not None
        session.note(f"Starting {plan.build['title']} as {account['name']}"
                     + ("" if online else " (offline: online-mode servers will refuse this player)"))
        log.info("Launching %s: %s", instance["id"], " ".join(plan.command))
        session.exit_hint = exit_hint
        task.update(1.0, "Starting", "start")
        session.attach(plan.command, plan.cwd, plan.stdin, plan.env)

    def java_for(self, instance: dict, meta: dict, task: Task, span: tuple[float, float], note=None) -> str:
        major = int((meta.get("javaVersion") or {}).get("majorVersion") or 8)
        task.update(None, None, "java")
        override = instance.get("java_path")
        if override:
            info = probe(Path(override))
            if info is None:
                raise VortexError(f"The Java set for this instance does not run: {override}")
            if info["major"] != major:
                warning = f"This version expects Java {major}, the instance uses Java {info['major']}"
                if note:
                    note(warning, "WARN")
                else:
                    log.warning(warning)
            return override
        return self.java.ensure(major, meta, task, span)["path"]

    def stop(self, instance_id: str) -> None:
        session = self._sessions.get(instance_id)
        if session is None or session.state not in ACTIVE:
            return
        if session.state == "preparing" and session.task_id:
            self.tasks.cancel(session.task_id)
        else:
            session.stop()

    def shutdown(self, timeout: float = STOP_ALL_WAIT) -> None:
        """The launcher is closing: stop every game and wait for its exit hooks (playtime, crash record, safe mode)."""
        running = [s for s in list(self._sessions.values()) if s.state in ACTIVE]
        for session in running:
            self.stop(session.instance_id)
        deadline = time.monotonic() + timeout
        for session in running:
            if not session.wait_ended(max(0.0, deadline - time.monotonic())):
                log.warning("%s did not stop in time", session.instance_id)

    def console(self, instance_id: str, after: int = 0) -> list[dict]:
        session = self._sessions.get(instance_id)
        return session.lines(after) if session else []

    def export_console(self, instance_id: str) -> str:
        session = self._sessions.get(instance_id)
        if session is None:
            raise NotFoundError("There is no console output to export yet")
        folder = self.instances.folder(instance_id) / "logs"
        path = folder / f"vortexmc-console-{time.strftime('%Y%m%d-%H%M%S')}.log"
        names = [a.get("name", "") for a in self.accounts.list().get("accounts", []) if isinstance(a, dict)]
        text = redact_text("\n".join(line["text"] for line in session.lines()), names)
        try:
            folder.mkdir(parents=True, exist_ok=True)
            path.write_text(text + "\n", encoding="utf-8")
        except OSError as e:
            raise FileSystemError(f"Could not save the log: {e}") from e
        return str(path)


class NoAccount(VortexError):
    code = "no_account"
