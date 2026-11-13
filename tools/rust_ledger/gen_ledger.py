"""Generate the Rust-rewrite Feature Ledger from the Python tree.

    python tools/rust_ledger/gen_ledger.py            # write docs/rust-rewrite/ledger/*.json
    python tools/rust_ledger/gen_ledger.py --check    # verify the counts the plan promises, write nothing

Re-running keeps the status/rust_path/test/notes a human or a later phase already set on a row (matched by id), so the
ledger can be regenerated as the Python tree changes without losing progress. A row whose source disappeared is kept
with status "disputed" so nobody loses it silently.
"""
from __future__ import annotations

import argparse
import ast
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
PKG = ROOT / "vortexmc"
OUT = ROOT / "docs" / "rust-rewrite" / "ledger"
KEEP = ("status", "rust_path", "test", "notes")

# PLAN.md section 5: which phase owns which bridge file.
API_PHASE = {
    "api.py": "2", "api_accounts.py": "4a", "api_appearance.py": "10", "api_app.py": "10", "api_content.py": "6",
    "api_feel.py": "3", "api_game.py": "4b", "api_health.py": "7", "api_home.py": "10", "api_home_media.py": "10",
    "api_horizon.py": "9", "api_horizon_mods.py": "9", "api_horizon_native.py": "9", "api_import.py": "8",
    "api_loaders.py": "5", "api_media.py": "5", "api_modpacks.py": "6", "api_mods.py": "6", "api_packs.py": "6",
    "api_perf.py": "7", "api_security.py": "7", "api_skins.py": "4a", "api_worlds.py": "5",
    "api_world_transfer.py": "5",
}
# Methods whose owning phase differs from their file's.
API_METHOD_PHASE = {
    "get_config": "1", "set_config": "1", "get_paths": "1", "list_tasks": "1", "cancel_task": "1",
    "start_demo_task": "1", "get_log_tail": "1", "report_ui_error": "1",
    "window_action": "2", "window_resize": "2", "quit_app": "2", "restart_app": "2", "get_cursor_support": "4a",
    "get_cursor_position": "4a", "check_update": "10", "list_java": "4b", "install_java": "4b", "remove_java": "4b",
}
EVENT_PHASE = {"task": "1", "accounts": "4a", "login": "4a", "console": "4b", "game": "4b", "presence": "4b",
               "downloads": "3", "update": "10", "update_result": "10", "trash": "5", "world_trash": "5",
               "notifications": "10", "health": "7", "log": "1"}
# service module -> phase, for file formats, external endpoints and tests.
SERVICE_PHASE = [
    (r"^(net|download_hosts|downloader|download_queue|download_center|verify|apicache|prefetch|icon_cache|webapi)$", "3"),
    (r"^(accounts|account_sessions|sessions|sessions_offline|msa|ely_sessions|ely_skins|elyby|tokenvault|authlib_injector|"
     r"offline_skin_server|skins|saved_skins|local_skins|skin_catalog|cursor_pos)$", "4a"),
    (r"^(mojang|mojang_rules|game|launch|gameproc|java|java_detect|quickplay|logparse|presence|discord_ipc)$", "4b"),
    (r"^(window_ctl|window_state|tray_win|taskbar.*|relaunch|startup_log)$", "2"),
    (r"^horizon", "9"), (r"^(import|importers|launchers)", "8"),
    (r"^(health|perf|repair|crash|safe_mode|fast_mode|jvm|ram|diagnostics|config_backup|security_center)", "7"),
    (r"^(content|modrinth|curseforge|mods?_|mod_|modpack|packs|presets|shader|export|applier|plan)", "6"),
    (r"^(instances?|loaders?|fabric|quilt|forge|neoforge|icons?|backups|worlds?|world_|trash|servers|ping|screenshots)", "5"),
    (r"^(home|onboarding|notifications|release_notes|updater|minisign|hero|storage|appearance|app_services)", "10"),
]
TEST_PHASE = [
    (r"browser|ui_|layout|theme|design|i18n|icons_render|js_store|palette|motion|glass|alive|whatsnew|task_pill|"
     r"critlayout|prismlayout|xmcllayout|leatherlayout|backdrop|old_settings_render|menu_in_dialog", "11"),
    (r"packaging", "12"),
    (r"paths_config|secrets|hardening|auth_redaction|events_tasks|longpath|data_folder|trust_features|settings_rethink|"
     r"appearance|soft_model", "1"),
    (r"shell|window|webview|system_browser|taskbar|open_folder", "2"),
    (r"download|prefetch|icon_cache|background_cache|feel_api", "3"),
    (r"accounts_instances|microsoft|elyby(?!_launch)|offline_skin|skin|local_skins|owner_gate", "4a"),
    (r"mojang|launch|java|logparse|console_feed|discord", "4b"),
    (r"horizon", "9"), (r"import", "8"),
    (r"health|perf|repair|crash|security", "7"),
    (r"content|mods|modpacks|packs|mod_icons", "6"),
    (r"loaders|instance|worlds?|world_|trash|servers|removal|storage", "5"),
    (r"home|onboarding|notifications|release_notes|updater|hero|api|app_api|imports|alive", "10"),
]


def rel(path: Path, line: int | None = None) -> str:
    r = path.relative_to(ROOT).as_posix()
    return f"{r}:{line}" if line else r


def row(kind: str, id_: str, source: str, phase: str, **extra) -> dict:
    return {"id": f"{kind}/{id_}", "kind": kind, "source": source, "phase": phase, **extra,
            "status": "todo", "rust_path": None, "test": None, "notes": ""}


def phase_for(name: str, table: list[tuple[str, str]], default: str = "13") -> str:
    for pattern, phase in table:
        if re.search(pattern, name):
            return phase
    return default


# --- api -------------------------------------------------------------------------------------------------------------
def _is_bridge(fn: ast.FunctionDef) -> bool:
    return any(isinstance(d, ast.Name) and d.id == "bridge" for d in fn.decorator_list)


def _return_keys(fn: ast.FunctionDef) -> list[str]:
    keys: list[str] = []
    for node in ast.walk(fn):
        if isinstance(node, ast.Return) and isinstance(node.value, ast.Dict):
            for k in node.value.keys:
                if isinstance(k, ast.Constant) and isinstance(k.value, str) and k.value not in keys:
                    keys.append(k.value)
    return keys


def api_rows() -> list[dict]:
    rows = []
    for path in sorted(PKG.glob("api*.py")):
        tree = ast.parse(path.read_text(encoding="utf-8"))
        for cls in (n for n in tree.body if isinstance(n, ast.ClassDef)):
            for fn in (n for n in cls.body if isinstance(n, ast.FunctionDef) and _is_bridge(n)):
                a = fn.args
                pos = [x.arg for x in a.args][1:]          # drop self
                defaults = {pos[len(pos) - len(a.defaults) + i]: ast.unparse(d) for i, d in enumerate(a.defaults)}
                doc = (ast.get_docstring(fn) or "").strip().split("\n")[0]
                rows.append(row("api", fn.name, rel(path, fn.lineno),
                                API_METHOD_PHASE.get(fn.name, API_PHASE.get(path.name, "13")),
                                signature={"class": cls.name, "args": pos, "defaults": defaults,
                                           "varargs": bool(a.vararg or a.kwarg)},
                                shape={"return_keys": _return_keys(fn), "doc": doc}))
    return rows


# --- events ----------------------------------------------------------------------------------------------------------
_EMIT = re.compile(r"""\.emit\(\s*["']([a-z_]+)["']\s*,?\s*(.*)""")
_ON = re.compile(r"""\bon\(\s*['"]([a-z_]+)['"]""")


def event_rows() -> list[dict]:
    found: dict[str, dict] = {}
    for path in sorted(PKG.rglob("*.py")):
        for i, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
            m = _EMIT.search(line)
            if not m or "def emit" in line:
                continue
            name, payload = m.group(1), m.group(2)
            keys = re.findall(r"""["']([a-z_]+)["']\s*:""", payload)
            r = found.setdefault(name, row("event", name, rel(path, i), EVENT_PHASE.get(name, "13"),
                                           shape={"payload_keys": [], "emitters": [], "ui_listeners": []}))
            r["shape"]["emitters"].append(rel(path, i))
            for k in keys:
                if k not in r["shape"]["payload_keys"]:
                    r["shape"]["payload_keys"].append(k)
    for path in sorted((PKG / "ui" / "js").rglob("*.js")):
        for i, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
            for name in _ON.findall(line):
                if name in found:
                    found[name]["shape"]["ui_listeners"].append(rel(path, i))
    # The logging handler pushes log lines straight to the UI (core/logging_setup.py).
    return sorted(found.values(), key=lambda r: r["id"])


# --- config ----------------------------------------------------------------------------------------------------------
def config_rows() -> list[dict]:
    sys.path.insert(0, str(ROOT))
    from vortexmc.core import appearance_schema as ap
    from vortexmc.core import config as cfg
    from vortexmc.core import config_migrate as mig
    from vortexmc.core import config_rules as rules
    rows = []
    cfg_src = PKG / "core" / "config.py"
    text = cfg_src.read_text(encoding="utf-8").splitlines()

    def line_of(needle: str, lines=text) -> int | None:
        for i, l in enumerate(lines, 1):
            if f'"{needle}"' in l:
                return i
        return None

    def walk(defaults: dict, schema: dict, prefix: str) -> None:
        for key, rule in schema.items():
            full = prefix + key
            if isinstance(rule, dict):
                walk(defaults[key], rule, full + ".")
                continue
            rows.append(row("config", full, rel(cfg_src, line_of(key)), "1",
                            shape={"default": defaults[key], "rule": getattr(rule, "__qualname__", repr(rule)),
                                   "range": _rule_range(rule)}))
    walk(cfg.DEFAULTS, cfg.SCHEMA, "")
    ap_src = PKG / "core" / "appearance_schema.py"
    for group, rules_ in (("theme_rules", ap.THEME_RULES), ("preset_rules", ap.PRESET_RULES)):
        for key, rule in rules_.items():
            rows.append(row("config", f"{group}.{key}", rel(ap_src), "1", shape={"range": _rule_range(rule)}))
    for key in sorted(ap.RETIRED):
        rows.append(row("config", f"retired.{key}", rel(ap_src), "1", shape={"note": "dropped silently on load"}))
    for name in ("MAX_RECORDS", "MAX_BINDINGS", "NAME_MAX", "URL_MAX", "PRISM_GROUPS_MAX", "PRISM_NOTE_MAX"):
        rows.append(row("config", f"limit.{name}", rel(ap_src), "1", shape={"value": getattr(ap, name)}))
    rules_src = PKG / "core" / "config_rules.py"
    for name in ("THEMES", "FONTS", "COLOR_KEYS", "ONBOARDING_STEPS", "LOCKED_TABS", "NO_POSITION"):
        rows.append(row("config", f"rules.{name}", rel(rules_src), "1", shape={"value": getattr(rules, name)}))
    mig_src = PKG / "core" / "config_migrate.py"
    for v in sorted(mig.STEPS):
        rows.append(row("config", f"migrate.v{v}_to_v{v + 1}", rel(mig_src), "1",
                        shape={"doc": (mig.STEPS[v].__doc__ or "").strip().split("\n")[0]}))
    rows.append(row("config", "migrate.version", rel(mig_src), "1", shape={"value": mig.CONFIG_VERSION}))
    for flag in ("microsoft_login_enabled", "owner_gate_enabled"):
        rows.append(row("config", f"flag.{flag}", rel(cfg_src), "1",
                        shape={"sources": ["env", ".env", "config.local.json"]}))
    for env in ("VORTEXMC_HOME", "VORTEX_DISCORD_CLIENT_ID", "VORTEX_MS_LOGIN", "VORTEX_OWNER_GATE"):
        rows.append(row("config", f"env.{env}", "vortexmc", "1"))
    return rows


def _rule_range(rule) -> object:
    cells = getattr(rule, "__closure__", None) or ()
    vals = [c.cell_contents for c in cells if isinstance(c.cell_contents, (int, tuple)) and not callable(c.cell_contents)]
    return vals if vals else None


# --- routes / layouts / themes / fonts ---------------------------------------------------------------------------------
def route_rows() -> list[dict]:
    src = PKG / "ui" / "js" / "routes.js"
    rows = []
    for i, line in enumerate(src.read_text(encoding="utf-8").splitlines(), 1):
        m = re.search(r"path: '([^']+)'.*?id: '([^']+)'", line)
        if m:
            rows.append(row("route", m.group(2), rel(src, i), "11", shape={"path": m.group(1)}))
    pages = PKG / "ui" / "js" / "pages"
    for p in sorted(pages.rglob("*.js")):
        rows.append(row("route", "page:" + p.relative_to(pages).as_posix(), rel(p), "11"))
    return rows


def layout_theme_font_rows() -> list[dict]:
    from vortexmc.core import config as cfg
    from vortexmc.core import config_rules as rules
    rows = []
    reg = PKG / "ui" / "js" / "layouts" / "registry.js"
    text = reg.read_text(encoding="utf-8")
    for name in cfg.LAYOUTS:      # registry.js imports each layout from its own folder; config.LAYOUTS is the id list
        folder = reg.parent / name
        if name != "vortex" and not folder.is_dir():
            raise SystemExit(f"layout {name} has no folder under ui/js/layouts")
        assert name in text, f"registry.js does not mention {name}"
        rows.append(row("layout", name, rel(folder) if folder.is_dir() else rel(reg), "11"))
    for t in rules.THEMES:
        css = PKG / "ui" / "css" / "themes" / f"{t}.css"
        rows.append(row("theme", t, rel(css) if css.exists() else "vortexmc/ui/css (dark is the base)", "11"))
    for f in rules.FONTS:
        rows.append(row("font", f, rel(PKG / "core" / "config_rules.py"), "11"))
    return rows


# --- http ------------------------------------------------------------------------------------------------------------
def http_rows() -> list[dict]:
    src = PKG / "core" / "uiserver.py"
    items = [
        ("host_check", "_host_ok", "Host header must be 127.0.0.1 or localhost, else 403"),
        ("static", "translate_path", "static files from vortexmc/ui, no directory listings (404)"),
        ("media", "MEDIA_PREFIX", "/media/<16-hex>.<ext> from backgrounds dir only"),
        ("shots", "SHOTS_PREFIX", "/shots/<token>/<instance>/<file>, constant-time token compare"),
        ("icon", "ICON_PATH", "/icon?u=<url> from icon cache, 403 on Sec-Fetch-Site: cross-site"),
        ("modicon", "MODICON_PREFIX", "/modicon/<token>/<instance>/<jar>"),
        ("mime_map", "extensions_map", "exact MIME map"),
        ("headers", "def end_headers", "Cache-Control, nosniff, CSP, Referrer-Policy no-referrer, X-Frame-Options DENY"),
        ("keepalive", "protocol_version", "HTTP/1.1 keep-alive, no Nagle"),
        ("token", "token_urlsafe", "per-run random token, 16 bytes urlsafe"),
        ("bind", "127.0.0.1", "binds 127.0.0.1 port 0"),
        ("csp", "CSP", "Content-Security-Policy string from core/security.py"),
    ]
    lines = src.read_text(encoding="utf-8").splitlines()
    rows = []
    for id_, needle, note in items:
        line = next((i for i, l in enumerate(lines, 1) if needle in l), None)
        r = row("http", id_, rel(src, line), "2")
        r["shape"] = {"behaviour": note}
        rows.append(r)
    return rows


# --- file formats --------------------------------------------------------------------------------------------------
_FILE_LIT = re.compile(r"""["']([A-Za-z0-9_.\-{}/]*\.(?:json|log|sqlite|bak|txt|jsonl|lock|properties|toml|dat|hpack|mrpack|png|zip))["']""")


def file_format_rows() -> list[dict]:
    rows: dict[str, dict] = {}
    paths_src = PKG / "core" / "paths.py"
    for i, line in enumerate(paths_src.read_text(encoding="utf-8").splitlines(), 1):
        m = re.search(r"def (\w+)\(self\) -> Path", line)
        if m:
            rows[m.group(1)] = row("file_format", "paths." + m.group(1), rel(paths_src, i), "1")
    for path in sorted(list((PKG / "services").rglob("*.py")) + list((PKG / "core").glob("*.py"))):
        mod = path.stem
        phase = "1" if path.parent.name == "core" else phase_for(mod, SERVICE_PHASE)
        for i, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
            if "open(" not in line and "/" not in line and "with_name" not in line and "_FILE" not in line and "= " not in line:
                continue
            for name in _FILE_LIT.findall(line):
                if name.startswith("pack.png") or name.endswith(".png") and "/" not in name and mod not in ("skins", "local_skins", "saved_skins"):
                    continue
                key = f"{mod}:{name}"
                rows.setdefault(key, row("file_format", key, rel(path, i), phase))
    return sorted(rows.values(), key=lambda r: r["id"])


# --- external ------------------------------------------------------------------------------------------------------
_URL = re.compile(r"""https://[A-Za-z0-9.\-]+(?:/[A-Za-z0-9._~%/{}\-]*)?""")


def external_rows() -> list[dict]:
    sys.path.insert(0, str(ROOT))
    from vortexmc.services import download_hosts as dh
    src = PKG / "services" / "download_hosts.py"
    rows = []
    for group in ("ALLOWED_HOSTS", "AUTH_HOSTS", "ELY_AUTH_HOSTS", "SIGN_IN_PAGE_HOSTS"):
        for h in getattr(dh, group):
            rows.append(row("external", f"host:{group.lower()}:{h}", rel(src), "3"))
    seen = set()
    for path in sorted((PKG / "services").rglob("*.py")):
        phase = phase_for(path.stem, SERVICE_PHASE)
        for i, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
            for url in _URL.findall(line):
                if url in seen or "example" in url:
                    continue
                seen.add(url)
                rows.append(row("external", "endpoint:" + url, rel(path, i), phase))
    rows.append(row("external", "discord_ipc", rel(PKG / "services" / "discord_ipc.py"), "4b"))
    return rows


# --- platform ------------------------------------------------------------------------------------------------------
def platform_rows() -> list[dict]:
    mods = ["services/tray_win.py", "services/taskbar.py", "services/taskbar_win.py", "services/taskbar_linux.py",
            "services/taskbar_mac.py", "services/window_ctl.py", "services/window_state.py", "services/cursor_pos.py",
            "core/relaunch.py", "core/osutil.py", "core/longpath.py", "core/proc.py"]
    rows = []
    for m in mods:
        path = PKG / m
        if not path.exists():
            continue
        tree = ast.parse(path.read_text(encoding="utf-8"))
        phase = "4a" if "cursor_pos" in m else "1" if m in ("core/osutil.py", "core/longpath.py", "core/proc.py") else "2"
        for node in ast.walk(tree):
            if isinstance(node, (ast.FunctionDef, ast.ClassDef)) and not node.name.startswith("_"):
                rows.append(row("platform", f"{path.stem}.{node.name}", rel(path, node.lineno), phase))
    return rows


# --- tests ---------------------------------------------------------------------------------------------------------
def test_rows() -> list[dict]:
    rows = []
    for path in sorted((ROOT / "tests").glob("test_*.py")):
        tree = ast.parse(path.read_text(encoding="utf-8"))
        fns = [n.name for n in ast.walk(tree) if isinstance(n, (ast.FunctionDef, ast.AsyncFunctionDef)) and n.name.startswith("test")]
        rows.append(row("test", path.stem, rel(path), phase_for(path.stem[5:], TEST_PHASE), shape={"functions": fns}))
    return rows


# --- docs ----------------------------------------------------------------------------------------------------------
def doc_rows() -> list[dict]:
    rows = []
    readme = ROOT / "README.md"
    lines = readme.read_text(encoding="utf-8").splitlines()
    in_features, section = False, ""
    for i, line in enumerate(lines, 1):
        if line.startswith("## "):
            in_features = line.strip() == "## Features"
            continue
        if in_features and line.startswith("### "):
            section = line[4:].strip()
        elif in_features and line.startswith("- "):
            slug = re.sub(r"[^a-z0-9]+", "-", line[2:].lower()).strip("-")[:60]
            rows.append(row("doc", f"readme:{slug}", rel(readme, i), "13", shape={"section": section, "text": line[2:]}))
    log = ROOT / "CHANGELOG.md"
    releases = 0
    for i, line in enumerate(log.read_text(encoding="utf-8").splitlines(), 1):
        if line.startswith("## [") and "Unreleased" not in line:
            releases += 1
            if releases > 3:
                break
            ver = line[4:].split("]")[0]
            continue
        if releases and line.startswith("- "):
            slug = re.sub(r"[^a-z0-9]+", "-", line[2:].lower()).strip("-")[:60]
            rows.append(row("doc", f"changelog:{ver}:{slug}", rel(log, i), "13", shape={"text": line[2:][:300]}))
    return rows


KINDS = {
    "api": api_rows, "event": event_rows, "config": config_rows, "route": route_rows, "http": http_rows,
    "file_format": file_format_rows, "external": external_rows, "platform": platform_rows,
    "layout_theme_font": layout_theme_font_rows, "test": test_rows, "doc": doc_rows,
}


def _dedupe(rows: list[dict]) -> list[dict]:
    seen: dict[str, int] = {}
    out = []
    for r in rows:
        n = seen.get(r["id"], 0)
        seen[r["id"]] = n + 1
        if n:
            r["id"] = f"{r['id']}#{n + 1}"
        out.append(r)
    return out


def generate() -> dict[str, list[dict]]:
    return {k: _dedupe(f()) for k, f in KINDS.items()}


def merge_previous(kind: str, rows: list[dict]) -> list[dict]:
    path = OUT / f"{kind}.json"
    if not path.exists():
        return rows
    old = {r["id"]: r for r in json.loads(path.read_text(encoding="utf-8"))}
    for r in rows:
        prev = old.pop(r["id"], None)
        if prev:
            for k in KEEP:
                r[k] = prev.get(k, r[k])
            if "phase" in prev and prev.get("phase_locked"):
                r["phase"], r["phase_locked"] = prev["phase"], True
    for prev in old.values():          # never delete a row: a vanished source is for a human to judge
        if prev.get("status") != "disputed":
            prev["status"] = "disputed"
            prev["notes"] = (prev.get("notes") or "") + " [source no longer found by the generator]"
        rows.append(prev)
    return rows


def check(data: dict[str, list[dict]]) -> list[str]:
    problems = []
    bridges = sum(len(re.findall(r"^\s*@bridge\s*$", p.read_text(encoding="utf-8"), re.M)) for p in PKG.glob("api*.py"))
    if len(data["api"]) != bridges:
        problems.append(f"api rows {len(data['api'])} != @bridge count {bridges}")
    names = [r["id"] for r in data["api"]]
    dupes = {n for n in names if names.count(n) > 1}
    if dupes:
        problems.append(f"duplicate api names: {sorted(dupes)}")
    tests = sorted(p.stem for p in (ROOT / "tests").glob("test_*.py"))
    if sorted(r["id"].split("/", 1)[1] for r in data["test"]) != tests:
        problems.append("test rows do not match tests/test_*.py one to one")
    from vortexmc.core import config as cfg

    def keys(d: dict, schema: dict, p: str = "") -> list[str]:
        out = []
        for k, v in schema.items():
            out += keys(d[k], v, p + k + ".") if isinstance(v, dict) else [p + k]
        return out
    want = sorted("config/" + k for k in keys(cfg.DEFAULTS, cfg.SCHEMA))
    have = sorted(r["id"] for r in data["config"] if r["id"].count("/") == 1 and not r["id"].split("/")[1].split(".")[0]
                  in ("theme_rules", "preset_rules", "retired", "limit", "rules", "migrate", "flag", "env"))
    if want != have:
        problems.append(f"config DEFAULTS keys and ledger differ: {sorted(set(want) ^ set(have))[:10]}")
    return problems


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--check", action="store_true")
    args = ap.parse_args()
    data = generate()
    problems = check(data)
    for p in problems:
        print("PROBLEM:", p, file=sys.stderr)
    if args.check:
        for k, rows in data.items():
            print(f"{k:18} {len(rows)}")
        return 1 if problems else 0
    OUT.mkdir(parents=True, exist_ok=True)
    for kind, rows in data.items():
        rows = merge_previous(kind, rows)
        (OUT / f"{kind}.json").write_text(json.dumps(rows, indent=1, ensure_ascii=False, default=list) + "\n", encoding="utf-8")
        print(f"{kind:18} {len(rows)}")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
