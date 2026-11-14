import sys
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT))
sys.path.insert(0, str(ROOT / "tests"))

from vortexmc.core.context import AppContext  # noqa: E402

import os  # noqa: E402

if os.environ.get("VX_BACKEND") == "rust":
    # Browser tests serve the UI through UIServer; with VX_BACKEND=rust they get the Rust binary instead (tests/rustbackend.py).
    import rustbackend  # noqa: E402
    import vortexmc.core.uiserver as _uiserver  # noqa: E402
    _uiserver.UIServer = rustbackend.RustUIServer


@pytest.fixture(autouse=True)
def clean_env(monkeypatch):
    for var in ("VORTEXMC_HOME", "VORTEX_MS_CLIENT_ID", "VORTEX_MS_REDIRECT_URI", "VORTEX_MS_SCOPE", "VORTEX_CF_API_KEY", "VORTEX_DISCORD_CLIENT_ID"):
        monkeypatch.delenv(var, raising=False)
    monkeypatch.delenv("VORTEX_OWNER_GATE", raising=False)
    monkeypatch.setenv("VORTEX_MS_LOGIN", "0")    # most tests are about offline profiles; sign-in tests turn it on
    monkeypatch.setenv("NO_PROXY", "127.0.0.1,localhost")
    monkeypatch.setenv("VORTEXMC_TOKEN_STORE", "memory")  # tests never touch the real keychain


@pytest.fixture
def ctx(tmp_path):
    return AppContext.create(tmp_path / "home")


@pytest.fixture
def server():
    from fakeserver import FakeServer
    s = FakeServer()
    yield s
    s.stop()


@pytest.fixture(autouse=True)
def _local_fixture_server(monkeypatch):
    """Fixtures are served by a fake server on 127.0.0.1; the real launcher only ever talks HTTPS to trusted sites."""
    monkeypatch.setattr("vortexmc.services.download_hosts.ALLOW_LOOPBACK_FOR_TESTS", True)


@pytest.fixture(autouse=True)
def _browser_tests_load_the_sources(monkeypatch, request):
    """The shipped page is the bundle (index.html); browser tests also import single source modules from the page, which a
    bundle would duplicate. So they open index.dev.html (same markup, unbundled). tests/test_ui_bundle.py covers the bundle.
    VX_BUNDLE=1 runs them against the bundle instead."""
    import os
    import re
    if os.environ.get("VX_BUNDLE") or request.node.fspath.basename == "test_ui_bundle.py":
        return
    try:
        from playwright.sync_api import Page
    except ImportError:
        return
    real = Page.goto

    def goto(self, url, *a, **kw):
        return real(self, re.sub(r"^(https?://[^/]+)/(?:index\.html)?(?=[?#]|$)", r"\1/index.dev.html", url), *a, **kw)
    monkeypatch.setattr(Page, "goto", goto)
