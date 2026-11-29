"""Record golden bridge responses from the Python Api, for the Rust handlers to diff against.

    python tools/rust_ledger/record_golden.py [--only name,name]

Boots Api on a fresh temporary data dir (no keychain, no network: every non-loopback connect is refused), then calls
each ledger api method with:
  * "validation" cases: every required argument given as null, then as a wrong type (a number where text is expected
    and the reverse). These must give the same {ok:false,error:{code,message}} in Rust.
  * "happy" cases: the method's curated inputs from CASES below, or no arguments when it needs none and is not in
    SIDE_EFFECTS (methods that open windows, folders, pickers, or quit).
Writes tests/golden_bridge/<method>.json: [{case, args, response}]. Volatile values (the temp path, timestamps, random
ids, the Python version) are replaced by placeholders so a recording is stable across runs; a Rust comparison applies
the same `normalize` (documented in tests/golden_bridge/README.md).
"""
from __future__ import annotations

import argparse
import json
import os
import re
import socket
import sys
import tempfile
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT))
OUT = ROOT / "tests" / "golden_bridge"
LEDGER = ROOT / "docs" / "rust-rewrite" / "ledger" / "api.json"

SIDE_EFFECTS = {
    "quit_app", "restart_app", "choose_data_folder", "reset_data_folder",
    "install_update", "open_microsoft_login", "start_microsoft_login", "pick_import_folder", "pick_modpack_file",
    "pick_instance_zip", "horizon_install", "horizon_prepare", "horizon_server_start", "clear_stored_tokens",
    "horizon_native_add_file", "horizon_native_add_folder", "restart_onboarding", "empty_trash", "empty_world_trash",
    "clear_caches", "clear_audit_log", "start_demo_task", "report_startup",
}
SIDE_EFFECT_PREFIXES = ("open_", "save_", "export_", "install_", "launch_")

# Curated happy-path inputs (args lists). Extend per phase; each list is one case.
CASES: dict[str, list[list]] = {
    "set_config": [[{"ui": {"theme": "light"}}], [{"ui": {"radius": 99}}], [{"nope": 1}], [{"ui": {"tabs_hidden": ["settings"]}}],
                   [{"downloads": {"max_parallel": 4, "resume": "auto"}}], [{"ui": {"accent": "#ABCDEF"}}]],
    "get_log_tail": [[5], [0], [1001], ["x"]],
    "cancel_task": [["nope"]],
    "report_ui_error": [["boom", "stack"]],
    "add_offline_account": [["Steve"], ["a"], ["bad name!"], ["x" * 17]],
    "set_active_account": [["missing"]],
    "remove_account": [["missing"]],
    "get_release_notes": [["1.1.0"], ["0.0.0"]],
    "export_theme": [["Mine"]],
    "import_theme": [["{}"], ["not json"]],
    "list_versions": [[False]],
    "get_console": [["missing", 0]],
    "set_onboarding_step": [["look"], ["nope"]],
    "finish_onboarding": [[True]],
    "save_session": [[{"route": "/instances", "scroll": 10}], [{"route": "javascript:x"}]],
    "prefetch": [["page", "home"], ["bogus", "x"]],
    "cancel_prefetch": [["page", "home"]],
    "list_audit_log": [[10]],
    "skin_catalog": [["bogus", 0, "", "", ""]],
    "list_saved_skins": [[]],
    # option checks of the install_* import handlers: they refuse before a handle is looked up or anything is written
    "install_source_import": [["x", "notadict"], ["x", {"name": 5}], ["x", {"categories": 5}], ["x", {"categories": ["a"] * 17}], ["x", {"name": "n" * 65}],
                              ["x", {"categories": [], "loader": 3}]],
    "install_instance_import": [["x", "notadict"], ["x", {"name": 5}], ["x", {"mc_version": "v" * 65}]],
    "install_modpack": [["x", "notadict"], ["x", {"name": 5}], ["x", {"optional": "no"}], ["x", {"optional": [1]}], ["x", {"optional": ["a"] * 501}]],
}

_HEX_ID = re.compile(r"\b[0-9a-f]{10}\b")


def normalize(value, home: str):
    if isinstance(value, dict):
        return {k: ("<time>" if k in ("started", "finished", "created", "updated", "time", "at", "ts", "mtime")
                    and isinstance(value[k], (int, float)) and not isinstance(value[k], bool)
                    else normalize(v, home)) for k, v in value.items()}
    if isinstance(value, list):
        return [normalize(v, home) for v in value]
    if isinstance(value, str):
        value = value.replace(home, "<HOME>").replace(home.replace("/", "\\"), "<HOME>")
        value = value.replace(str(Path(home).parent / "user"), "<USER_HOME>")
        return value
    return value


def _no_network() -> None:
    real = socket.socket.connect

    def connect(self, address):
        host = address[0] if isinstance(address, tuple) else str(address)
        if host not in ("127.0.0.1", "::1", "localhost") and not str(host).startswith("/"):
            raise OSError("network disabled while recording golden responses")
        return real(self, address)
    socket.socket.connect = connect   # type: ignore[method-assign]
    real_gai = socket.getaddrinfo

    def gai(host, *a, **kw):
        if host not in ("127.0.0.1", "::1", "localhost", None):
            raise socket.gaierror("network disabled while recording golden responses")
        return real_gai(host, *a, **kw)
    socket.getaddrinfo = gai   # type: ignore[assignment]


def _bad_values(arg: str):
    return [None, 12345 if not arg.endswith(("_ids", "paths", "shots", "files", "packs", "slugs", "worlds", "indices")) else "x"]


def record(only: set[str] | None, out_dir: Path = OUT) -> int:
    os.environ.update({"VORTEX_MS_LOGIN": "0", "VORTEXMC_TOKEN_STORE": "memory", "NO_PROXY": "127.0.0.1,localhost"})
    for var in ("VORTEXMC_HOME", "VORTEX_OWNER_GATE", "VORTEX_DISCORD_CLIENT_ID", "VORTEX_CF_API_KEY"):
        os.environ.pop(var, None)
    _no_network()
    from vortexmc.api import Api
    from vortexmc.core import osutil
    from vortexmc.core.context import AppContext
    osutil.open_path = lambda *_a, **_k: None   # never open a file manager while recording
    osutil.open_url = lambda *_a, **_k: None
    rows = json.loads(LEDGER.read_text(encoding="utf-8"))
    out_dir.mkdir(parents=True, exist_ok=True)
    written = 0
    with tempfile.TemporaryDirectory(prefix="vx-golden-") as tmp:
        # A fake user home, so nothing from this machine (other launchers, its user name) reaches a recording.
        fake = Path(tmp) / "user"
        fake.mkdir()
        for var in ("XDG_DATA_HOME", "XDG_CONFIG_HOME", "XDG_CACHE_HOME", "APPDATA", "LOCALAPPDATA"):
            os.environ.pop(var, None)
        os.environ["HOME"] = os.environ["USERPROFILE"] = str(fake)
        for var in ("USER", "LOGNAME", "USERNAME", "LNAME"):
            os.environ[var] = "vxtester"   # redact_text masks the login name; keep it fixed
        home = str(Path(tmp) / "home")
        ctx = AppContext.create(Path(home))
        api = Api(ctx)
        api._window = None
        for r in rows:
            name = r["id"].split("/", 1)[1].split("#")[0]
            if only and name not in only:
                continue
            fn = getattr(api, name, None)
            if fn is None:
                print(f"missing on Api: {name}", file=sys.stderr)
                continue
            args, defaults = r["signature"]["args"], r["signature"]["defaults"]
            required = [a for a in args if a not in defaults]
            cases = []
            for i, a in enumerate(required):
                for bad in _bad_values(a):
                    call = [("x" if j != i else bad) for j in range(len(required))]
                    cases.append((f"validation:{a}={json.dumps(bad)}", call))
            for i, c in enumerate(CASES.get(name, [])):
                cases.append((f"happy:{i}", c))
            if not required and name not in CASES and name not in SIDE_EFFECTS and not name.startswith(SIDE_EFFECT_PREFIXES):
                cases.append(("happy:no_args", []))
            out = []
            for label, call in cases:
                if label.startswith("validation") and (name in SIDE_EFFECTS or name.startswith(SIDE_EFFECT_PREFIXES)):
                    # validation runs before the side effect in every Python handler; still, never risk a real one
                    if any(isinstance(v, str) for v in call) and name not in ("open_content_page",):
                        continue
                started = time.perf_counter()
                try:
                    resp = fn(*call)
                except Exception as e:    # @bridge never raises; a raise here is itself a finding
                    resp = {"__raised__": f"{type(e).__name__}: {e}"}
                out.append({"case": label, "args": call, "response": normalize(json.loads(json.dumps(resp, default=str)), home),
                            "ms": round((time.perf_counter() - started) * 1000, 1)})
            if out:
                (out_dir / f"{name}.json").write_text(json.dumps(out, indent=1, ensure_ascii=False) + "\n", encoding="utf-8")
                written += 1
        ctx.tasks.shutdown(1.0)
    print(f"wrote {written} golden files to {out_dir}")
    return 0


if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    ap.add_argument("--only", default="")
    ap.add_argument("--out", type=Path, default=OUT, help="where to write (default: the stored recordings)")
    a = ap.parse_args()
    sys.exit(record({x for x in a.only.split(",") if x} or None, a.out.resolve()))
