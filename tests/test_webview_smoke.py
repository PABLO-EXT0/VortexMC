"""The real app in a real WebKitGTK window. Mock-mode browser tests cannot see the pywebview bridge, so this is the one
test that fails when the page and the bridge stop talking (as the CSP once made them). Skipped without GTK or Xvfb."""
import os
import shutil
import signal
import subprocess
import sys
import time
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parent.parent
CHECK = "import gi; gi.require_version('WebKit2', '4.1'); from gi.repository import WebKit2"


def available() -> bool:
    if not (sys.platform.startswith("linux") and shutil.which("xvfb-run") and shutil.which("dbus-run-session")):
        return False
    return subprocess.run([sys.executable, "-c", CHECK], capture_output=True, check=False).returncode == 0


@pytest.mark.timeout(60)
@pytest.mark.skipif(not available(), reason="needs WebKitGTK, Xvfb and dbus")
def test_the_page_reaches_the_backend_in_a_real_webview(tmp_path):
    env = {**os.environ, "WEBKIT_DISABLE_SANDBOX_THIS_IS_DANGEROUS": "1", "WEBKIT_DISABLE_COMPOSITING_MODE": "1", "PYWEBVIEW_GUI": "gtk"}
    home = tmp_path / "home"
    out = (tmp_path / "out.txt").open("wb")
    proc = subprocess.Popen(["dbus-run-session", "--", "xvfb-run", "-a", sys.executable, "-m", "vortexmc", "--home", str(home), "--no-splash"],
                            cwd=ROOT, env=env, stdout=out, stderr=subprocess.STDOUT, start_new_session=True)
    try:
        deadline = time.time() + 40
        while time.time() < deadline and not (home / "startup.json").exists() and proc.poll() is None:
            time.sleep(0.2)
        text = (tmp_path / "out.txt").read_bytes().decode("utf-8", "replace")
        assert (home / "startup.json").exists(), text[-2000:]     # written by a bridge call from the page
        assert "EvalError" not in text
    finally:
        os.killpg(proc.pid, signal.SIGKILL)
        proc.wait()
