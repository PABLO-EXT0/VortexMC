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
