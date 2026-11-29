"""Python oracle for Rust contract tests: one JSON request per line on stdin, one JSON answer per line on stdout.

Rust tests (crates/*/tests/*oracle*.rs) start this once and feed it the same inputs they give the Rust code, then require
identical output. Ops are thin calls into the real Python modules, so the Python source stays the spec.
"""
from __future__ import annotations

import json
import os
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT))
os.environ.setdefault("VORTEX_MS_LOGIN", "0")
os.environ.setdefault("VORTEXMC_TOKEN_STORE", "memory")

import logging  # noqa: E402

logging.disable(logging.CRITICAL)

from vortexmc.core import config as cfg  # noqa: E402
from vortexmc.core import config_migrate, fsutil, security, secrets  # noqa: E402
from vortexmc.core.errors import VortexError  # noqa: E402


def op_sanitize(raw):
    warnings: list[str] = []
    up = raw if not isinstance(raw, dict) else config_migrate.migrate(raw)
    return {"data": cfg._sanitize(up, cfg.DEFAULTS, cfg.SCHEMA, "", warnings), "warnings": warnings,
            "migrated": isinstance(raw, dict) and up is not raw}


def op_merge(cur, patch):
    try:
        return {"ok": cfg._merge(cur, patch, cfg.SCHEMA)}
    except VortexError as e:
        return {"err": e.message}


def op_migrate(raw):
    out = config_migrate.migrate(raw)
    return {"changed": out is not raw, "out": out}


def op_store(files: dict, patches: list):
    """Write files into a temp dir, load a ConfigStore, apply patches; return every file's bytes and the warnings."""
    with tempfile.TemporaryDirectory() as d:
        p = Path(d)
        for name, text in files.items():
            (p / name).write_bytes(text.encode("utf-8", "surrogateescape"))
        store = cfg.ConfigStore(p / "config.json")
        store.load()
        results = []
        for patch in patches:
            try:
                results.append({"ok": store.update(patch)})
            except VortexError as e:
                results.append({"err": e.message})
        out = {}
        for f in sorted(p.iterdir()):
            name = f.name if ".bad-" not in f.name else "config.json.bad-<t>"
            out[name] = f.read_text("utf-8", "replace")
        return {"files": out, "warnings": [w.split(" A copy was kept")[0] for w in store.warnings], "get": store.get(),
                "results": results}


def op_dumps(value, style):
    if style == "indent2":
        return json.dumps(value, indent=2)
    if style == "compact":
        return json.dumps(value, separators=(",", ":"))
    return json.dumps(value)


def op_redact(text, extra=()):
    return list(security.redact_counted(text, extra))


def op_safe_relative(path):
    try:
        return {"ok": security.safe_relative(path)}
    except VortexError as e:
        return {"err": e.message}


def op_external_host(url):
    try:
        return {"ok": security.external_host(url)}
    except VortexError as e:
        return {"err": e.message}


def op_host_in(url, hosts):
    return security.host_in(url, hosts)


def op_clean_file_name(name):
    return security.clean_file_name(name)


def op_risky(args):
    return security.risky_jvm_args(args)


def op_redirect(value):
    return secrets.check_redirect_uri(value)


def op_scope(value):
    return secrets.check_scope(value)


def op_dotenv(text):
    return secrets.parse_dotenv(text)


def op_clean_name(x):
    from vortexmc.core.appearance_schema import clean_name
    try:
        return {"ok": clean_name(x)}
    except ValueError as e:
        return {"err": str(e)}


def op_inside(rel):
    with tempfile.TemporaryDirectory() as d:
        try:
            return {"ok": fsutil.inside(Path(d), rel).relative_to(d).as_posix()}
        except VortexError as e:
            return {"err": e.message}


def op_boot_query(ui, splash):
    from vortexmc.main import boot_query
    return boot_query(ui, splash)


def op_window_bg(ui):
    from vortexmc.main import window_bg
    from vortexmc.core.config import DEFAULTS
    return window_bg({**DEFAULTS["ui"], **ui})


def op_placement(saved, screens, min_size):
    from types import SimpleNamespace as NS
    from vortexmc.services.window_state import placement
    return placement(saved, [NS(**s) for s in screens], tuple(min_size))


_API = None


def op_bridge_arity(method, args):
    """Only for calls with a wrong argument count: Python raises before the method body runs."""
    global _API
    if _API is None:
        from vortexmc.api import Api
        from vortexmc.core.context import AppContext
        _API = Api(AppContext.create(Path(tempfile.mkdtemp(prefix="vx-oracle-"))))
    return getattr(_API, method)(*args)


def op_gdbus(state, fraction):
    from vortexmc.services.taskbar_linux import LinuxTaskbar
    calls = []
    t = LinuxTaskbar(run=lambda args, **kw: calls.append(args))
    t._gdbus, t.active = "/usr/bin/gdbus", True
    t.set(state, fraction)
    return calls


def op_taskbar_compute(running, failed):
    from vortexmc.services.taskbar import Taskbar
    return list(Taskbar.compute(running, failed))


def op_hosts():
    from vortexmc.services import download_hosts as dh
    return {k: list(getattr(dh, k)) for k in ("ALLOWED_HOSTS", "AUTH_HOSTS", "ELY_AUTH_HOSTS", "SIGN_IN_PAGE_HOSTS", "MAX_REDIRECTS")
            if k != "MAX_REDIRECTS"} | {"MAX_REDIRECTS": dh.MAX_REDIRECTS}


def op_url_checks(urls):
    from vortexmc.services import download_hosts as dh
    from vortexmc.core.errors import VortexError
    out = []
    for u in urls:
        row = {"allowed": dh.url_allowed(u), "sign_in_page": dh.sign_in_page(u)}
        for name in ("trusted_url", "auth_url", "ely_auth_url"):
            try:
                row[name] = {"ok": getattr(dh, name)(u)}
            except VortexError as e:
                row[name] = {"err": e.message}
        out.append(row)
    return out


def op_offline_uuid(names):
    from vortexmc.services.accounts import offline_uuid
    return [offline_uuid(n) for n in names]


class _DictRing:
    def __init__(self, items=None):
        self.items = dict(items or {})

    def get_password(self, service, user):
        return self.items.get(f"{service}|{user}")

    def set_password(self, service, user, value):
        self.items[f"{service}|{user}"] = value

    def delete_password(self, service, user):
        self.items.pop(f"{service}|{user}")


def op_vault_write(account, secrets, chunk, items=None):
    from vortexmc.services.tokenvault import TokenVault
    ring = _DictRing(items)
    TokenVault(ring, chunk=chunk).put(account, secrets)
    return ring.items


def op_vault_read(account, items):
    from vortexmc.services.tokenvault import TokenVault
    return TokenVault(_DictRing(items)).get(account)


def _os(o):
    from vortexmc.services.mojang_rules import OsInfo
    return OsInfo(o["name"], o["arch"], o["version"])


def op_build_command(plan, os):
    """services/launch.py build_command on the same plan (the launch-command matrix, tools for phase 4b)."""
    from vortexmc.services.launch import LaunchPlan, build_command
    P = Path
    fields = dict(plan)
    for k in ("game_dir", "natives_dir", "client_jar", "assets_root"):
        fields[k] = P(fields[k])
    fields["classpath"] = [P(c) for c in fields["classpath"]]
    fields["log_config"] = P(fields["log_config"]) if fields.get("log_config") else None
    fields["libraries_dir"] = P(fields["libraries_dir"]) if fields.get("libraries_dir") else None
    fields["agents"] = tuple(fields.get("agents") or ())
    try:
        return {"ok": build_command(LaunchPlan(**fields), _os(os))}
    except VortexError as e:
        return {"err": e.message}


def op_redact_command(command):
    from vortexmc.services.launch import redact
    return redact(command)


def op_libraries(meta, os, root):
    from vortexmc.services.mojang import Mojang
    from vortexmc.core.paths import Paths
    m = Mojang(Paths(Path(root)), None, _os(os))
    try:
        libs = m.libraries(meta)
    except VortexError as e:
        return {"err": e.message}
    item = lambda i: {"url": i.url, "dest": str(i.dest), "size": i.size, "sha1": i.sha1}
    return {"items": [item(i) for i in libs.items], "classpath": [str(p) for p in libs.classpath],
            "natives": [[str(j), ex] for j, ex in libs.natives], "local": [str(p) for p in libs.local]}


def op_split_args(text):
    from vortexmc.services.instances import split_args
    try:
        return {"ok": split_args(text)}
    except VortexError as e:
        return {"err": e.message}


def op_logparse(lines):
    from vortexmc.services.logparse import LogParser
    p = LogParser()
    out = []
    for line in lines:
        out.extend([[x.level, x.text] for x in p.feed(line)])
    return out


def op_major_of(versions):
    from vortexmc.services.java_detect import major_of
    return [major_of(v) for v in versions]


def op_health(ctx):
    """Run every health rule on a fixture context (the engine's per-jar step included) and return the findings."""
    from vortexmc.services.health_rules import Ctx, Mod, per_mod_check, run_all
    mods = [Mod(path=m["path"], file=m["file"], enabled=m["enabled"], size=m.get("size", 0), mtime=m.get("mtime", 0.0), sha1=m.get("sha1", ""),
                variants=m.get("variants", {}), error=m.get("error"), entry=m.get("entry", {})) for m in ctx["mods"]]
    c = Ctx(instance=ctx["instance"], game_dir=Path("/nowhere"), mc=ctx["mc"], loader=ctx["loader"], loader_version=ctx.get("loader_version", ""), mods=mods,
            version_meta=ctx.get("version_meta"), java_required=ctx.get("java_required"), java_info=ctx.get("java_info"), java_failed=ctx.get("java_failed", False),
            system_mb=ctx.get("system_mb"), crashes=ctx.get("crashes", []), remote=ctx.get("remote", {}), files=ctx.get("files"))
    for m in c.enabled:
        c.per_mod[m.path] = per_mod_check(m, c.mc, c.loader, c.loader_version, c.accepted)
    return run_all(c)


def op_ranges(cases):
    """[kind, spec, version, loader] -> match answer (kind: match | parse)."""
    from vortexmc.services import health_ranges as hr
    out = []
    for kind, spec, version, loader in cases:
        if kind == "parse":
            v = hr.parse(version, maven=loader == "maven")
            out.append(None if v is None else [list(v[0]), list(v[1])])
        else:
            out.append(hr.matches(loader, spec, version))
    return out


def _err(e):
    return {"err": {"code": e.code, "message": e.message}}


def op_import_formats(cases):
    """[kind, ...args] -> answers of import_formats (kind: cfg | mmc | loader | profile | memory | profiles)."""
    from vortexmc.services import import_formats as f
    out = []
    for kind, *a in cases:
        if kind == "cfg":
            out.append(f.parse_cfg(a[0]))
        elif kind == "mmc":
            out.append(f.map_mmc(a[0], f.parse_cfg(a[1])))
        elif kind == "loader":
            versions = a[1]
            out.append(f.read_loader(a[0], lambda v: versions.get(v)))
        elif kind == "profile":
            versions = a[1]
            out.append(f.map_profile(a[0], lambda v: versions.get(v)))
        elif kind == "memory":
            out.append(list(f.memory_from_args(a[0])))
        elif kind == "profiles":
            out.append(f.read_profiles(a[0]))
    return out


def _public(s):
    return {"id": s["id"], "kind": s["kind"], "name": s["name"], "root": str(s["root"]) if s["root"] else None, "mapped": s["mapped"], "problem": s["problem"]}


def op_import_classify(folder, places=None, kind_hint=""):
    """The sources a picked folder (or a list of standard places [[kind, path]]) holds, and what a scan of each would take."""
    from vortexmc.services import import_sources, import_tree
    found = import_sources.detect([(k, Path(p)) for k, p in places]) if places else import_sources.classify(Path(folder), kind_hint)
    out = []
    for s in found:
        row = _public(s)
        if s["root"] is not None and not s["problem"]:
            try:
                t = import_tree.scan(s["root"].resolve())
                row["scan"] = {"files": sorted([[f["path"], f["size"], f["category"]] for f in t["files"]]), "categories": t["categories"],
                               "links": sorted(t["links"]), "odd": sorted(t["odd"]), "secrets": t["secrets"], "left_out": t["left_out"]}
            except VortexError as e:
                row["scan"] = _err(e)
        out.append(row)
    return out


def op_textconfig(hex_bytes, key, value):
    """options.txt bytes -> bytes after core.textconfig set_option through a real file (surrogateescape round trip)."""
    import tempfile
    from vortexmc.core import textconfig as t
    d = Path(tempfile.mkdtemp())
    f = d / "options.txt"
    f.write_bytes(bytes.fromhex(hex_bytes))
    t.write_text(f, t.set_option(t.read_text(f), key, value), d / "bak")
    return {"hex": f.read_bytes().hex()}


def op_crash_parse(cases):
    """[[text, exit_code|null]] -> crash.parse_text answers."""
    from vortexmc.services.crash import parse_text
    return {"ok": [parse_text(t, c) for t, c in cases]}


def op_health_cache(db, action, table="", rows=None, keys=None):
    """HealthCache.put_many / get_many on a real sqlite file (the Python side of the interop test)."""
    from vortexmc.services.health_cache import HealthCache
    c = HealthCache(Path(db))
    if action == "put":
        c.put_many(table, rows)
        return {"ok": True}
    return {"ok": c.get_many(table, keys)}


def op_agent_arg(jar, root):
    from vortexmc.services.authlib_injector import AuthlibInjector
    try:
        return {"ok": AuthlibInjector.agent_arg(Path(jar), root)}
    except VortexError as e:
        return _err(e)


def op_skin_server(uuid, name, skin, model, cape, probe):
    """Register a player on Python's OfflineSkinServer and fetch `probe` paths: [(path, status, body as text/hex)]."""
    import urllib.request
    import urllib.error
    from vortexmc.services.offline_skin_server import OfflineSkinServer
    root = OfflineSkinServer().register(uuid, name, skin, model, cape)
    port = root.rsplit(":", 1)[1]
    out = []
    for path in probe:
        try:
            with urllib.request.urlopen(root + path.replace("{port}", port), timeout=5) as r:
                out.append([r.status, r.read().decode("latin-1").replace(port, "{port}")])
        except urllib.error.HTTPError as e:
            out.append([e.code, ""])
    return {"ok": out}


def op_check_zip(path):
    """core.security.check_zip on a file: the accepted names (as the archive wrote them) or the refusal's message."""
    import zipfile
    from vortexmc.core.security import check_zip
    try:
        with zipfile.ZipFile(path) as zf:
            return {"ok": [i.filename for i in check_zip(zf)]}
    except VortexError as e:
        return _err(e)
    except zipfile.BadZipFile as e:
        return {"err": {"code": "badzip", "message": str(e)}}


def op_read_pack(path):
    """modpack_formats.read_pack: the parsed pack, or the error code and message."""
    from vortexmc.services.modpack_formats import read_pack
    try:
        return {"ok": read_pack(Path(path))}
    except VortexError as e:
        return _err(e)


def op_zip_review(path, name):
    """InstanceImport.review on a zip file, with a one-entry handle store; the error code and message when it refuses."""
    from vortexmc.services.instance_import import InstanceImport

    class Files:
        def get(self, handle):
            return {"path": path, "name": name, "instance": None}
    imp = InstanceImport(None, None, None, Files())
    try:
        r = imp.review("h")
    except VortexError as e:
        return _err(e)
    return {"ok": r}


def op_import_review(folder, versions, latest):
    """Importers.add_folder + review for every source a folder holds, with a fake Mojang that knows `versions`."""
    import tempfile
    from vortexmc.core.errors import NotFoundError
    from vortexmc.services.importers import Importers

    class P:
        root = Path(tempfile.mkdtemp())

    class M:
        def list_versions(self):
            return {"latest": latest, "versions": [{"id": v, "type": "release"} for v in versions]}

        def entry(self, v):
            if v not in versions:
                raise NotFoundError(f"Minecraft {v} is not in Mojang's version list")
            return {}
    imp = Importers(P, None, M(), None, None, places=lambda: [])
    try:
        found = imp.add_folder(Path(folder))["sources"]
    except VortexError as e:
        return _err(e)
    out = []
    for s in found:
        try:
            r = imp.review(s["id"])
            r.pop("disk")
            out.append({"source": s, "review": r})
        except VortexError as e:
            out.append({"source": s, **_err(e)})
    return out


def op_import_detect(root, files, mapped, releases):
    """import_detect.detect with the real jar reader, on a folder."""
    from vortexmc.services import import_detect
    return import_detect.detect(Path(root), files, mapped, releases)


def op_defaults():
    return cfg.DEFAULTS


def main() -> None:
    for line in sys.stdin:
        req = json.loads(line)
        fn = globals()["op_" + req.pop("op")]
        try:
            out = {"r": fn(**req)}
        except Exception as e:   # the oracle itself failing is reported, not hidden
            out = {"raised": f"{type(e).__name__}: {e}"}
        sys.stdout.write(json.dumps(out) + "\n")
        sys.stdout.flush()


if __name__ == "__main__":
    main()
