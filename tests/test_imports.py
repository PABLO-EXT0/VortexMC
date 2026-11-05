"""Every module imports, api.py's imports resolve, and Microsoft code stays out of an offline start."""
import importlib
import pkgutil
import subprocess
import sys
from pathlib import Path

import vortexmc

ROOT = Path(__file__).resolve().parents[1]
MS_MODULES = ("vortexmc.services.msa", "vortexmc.services.sessions", "vortexmc.services.skins",
              "vortexmc.services.tokenvault", "keyring")


def _all_modules():
    return [m.name for m in pkgutil.walk_packages(vortexmc.__path__, "vortexmc.") if not m.name.endswith("__main__")]


def test_every_module_imports():
    names = _all_modules()
    assert "vortexmc.api" in names
    for name in names:
        importlib.import_module(name)


def test_api_imports_resolve_to_real_names():
    """`from x import y` in api*.py must find y in x (the cause of the M6 startup crash)."""
    import ast
    for path in sorted((ROOT / "vortexmc").glob("api*.py")):
        for node in ast.walk(ast.parse(path.read_text(encoding="utf-8"))):
            if isinstance(node, ast.ImportFrom) and node.level:
                base = "vortexmc" + ("." + node.module if node.module else "")
                mod = importlib.import_module(base)
                for alias in node.names:
                    assert hasattr(mod, alias.name) or _is_submodule(base, alias.name), \
                        f"{path.name}: {alias.name} is not defined in {base}"


def _is_submodule(base, name):
    try:
        importlib.import_module(f"{base}.{name}")
        return True
    except ImportError:
        return False


def test_offline_start_loads_no_microsoft_module(tmp_path):
    code = (
        "import sys, os\n"
        "from vortexmc.api import Api\n"
        "from vortexmc.core.context import AppContext\n"
        f"ctx = AppContext.create({str(tmp_path)!r})\n"
        "api = Api(ctx)\n"
        "print(api.app_info()['data']['features']['microsoft_login'])\n"
        "print(api.list_accounts()['ok'], api.add_offline_account('Steve')['ok'])\n"
        f"print([m for m in {MS_MODULES!r} if m in sys.modules])\n")
    env = {**__import__("os").environ, "VORTEX_MS_LOGIN": "0"}
    out = subprocess.run([sys.executable, "-c", code], cwd=ROOT, env=env, capture_output=True, text=True, timeout=60)
    assert out.returncode == 0, out.stderr
    assert out.stdout.split("\n")[:3] == ["False", "True True", "[]"], out.stdout + out.stderr


def test_flag_reads_env_and_config_local_json(tmp_path, monkeypatch):
    from vortexmc.core import config
    monkeypatch.delenv("VORTEX_MS_LOGIN", raising=False)
    config.set_flag_dirs([tmp_path])
    assert config.microsoft_login_enabled() is True      # on by default; the lock wall is owner_gate_enabled
    assert config.owner_gate_enabled() is False
    (tmp_path / "config.local.json").write_text('{"microsoft_login_enabled": false, "owner_gate_enabled": true}')
    assert config.microsoft_login_enabled() is False and config.owner_gate_enabled() is True
    monkeypatch.setenv("VORTEX_MS_LOGIN", "1")
    assert config.microsoft_login_enabled() is True
    monkeypatch.setenv("VORTEX_MS_LOGIN", "0")
    assert config.microsoft_login_enabled() is False
    config.set_flag_dirs([])
