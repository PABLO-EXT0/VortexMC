"""Run the Rust backend (`vortexmc --home <tmp>`, headless, with the development HTTP bridge) for browser tests.

    VX_BACKEND=rust python -m pytest tests/test_home_browser.py     (conftest.py swaps UIServer for RustUIServer)

RustUIServer has the interface the tests use from vortexmc.core.uiserver.UIServer: start() returns the base URL, stop()
ends it. It serves the same vortexmc/ui tree, so ?mock=1 pages behave as before, and pages without ?mock talk to the Rust
backend through window.pywebview.api (an HTTP shim, tokened and same-origin: see uiserver.rs DevBridge).
The binary is VX_RUST_BIN, else target/debug/vortexmc, else target/release/vortexmc.
"""
from __future__ import annotations

import os
import subprocess
import tempfile
import threading
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


def binary() -> Path:
    env = os.environ.get("VX_RUST_BIN")
    for p in ([Path(env)] if env else []) + [ROOT / "target" / "debug" / "vortexmc", ROOT / "target" / "release" / "vortexmc"]:
        if p.is_file():
            return p
    raise FileNotFoundError("build it first: cargo build -p vx-shell --bin vortexmc")


class RustUIServer:
    """Extra arguments of UIServer (media_dir, sources...) belong to the Python server and are ignored here."""

    def __init__(self, *_args, home: Path | None = None, **_kwargs):
        self._home = home
        self._tmp = None
        self._proc = None
        self.base = ""

    def start(self) -> str:
        if self._home is None:
            self._tmp = tempfile.TemporaryDirectory(prefix="vx-rust-home-")
            self._home = Path(self._tmp.name) / "home"
        env = {**os.environ, "VORTEXMC_DEV_HTTP_BRIDGE": "1", "VORTEXMC_DEV_HEADLESS": "1", "VORTEX_MS_LOGIN": "0",
               "VORTEXMC_TOKEN_STORE": "memory", "VORTEX_UPDATE_REPO": "", "VORTEX_UPDATE_KEY": "", "NO_PROXY": "127.0.0.1,localhost"}
        env.pop("VORTEXMC_HOME", None)
        self._proc = subprocess.Popen([str(binary()), "--home", str(self._home), "--no-splash"], stdout=subprocess.PIPE,
                                      stderr=subprocess.DEVNULL, env=env, text=True)
        line: list[str] = []
        reader = threading.Thread(target=lambda: line.append(self._proc.stdout.readline()), daemon=True)
        reader.start()
        reader.join(30)
        if not line or not line[0].strip():
            self.stop()
            raise RuntimeError("the Rust backend did not print its address")
        self.base = line[0].strip().removesuffix("/index.html")
        return self.base

    def stop(self) -> None:
        if self._proc and self._proc.poll() is None:
            self._proc.terminate()
            try:
                self._proc.wait(10)
            except subprocess.TimeoutExpired:
                self._proc.kill()
        if self._tmp:
            self._tmp.cleanup()
            self._tmp = None


def install() -> None:
    """Make `from vortexmc.core.uiserver import UIServer` give the Rust backend (conftest.py does this for pytest)."""
    import vortexmc.core.uiserver as uiserver
    uiserver.UIServer = RustUIServer


if __name__ == "__main__":
    # python tests/rustbackend.py tools/xmcllayout_qa.py [args]: run a QA tool against the Rust backend
    import runpy
    import sys
    sys.path.insert(0, str(ROOT))
    install()
    script = sys.argv[1]
    sys.argv = sys.argv[1:]
    runpy.run_path(script, run_name="__main__")
