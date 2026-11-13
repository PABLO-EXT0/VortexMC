"""Python side of the downloader throughput comparison (see crates/vx-net/tests/downloader.rs::throughput)."""
import hashlib
import sys
import tempfile
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT))
sys.path.insert(0, str(ROOT / "tests"))
from fakeserver import FakeServer  # noqa: E402
from vortexmc.core.aioloop import BackgroundLoop  # noqa: E402
from vortexmc.services import download_hosts  # noqa: E402
from vortexmc.services.downloader import Downloader, Item  # noqa: E402

download_hosts.ALLOW_LOOPBACK_FOR_TESTS = True
s = FakeServer()
blob = bytes(i % 253 for i in range(4 * 1024 * 1024))
sha = hashlib.sha1(blob).hexdigest()
with tempfile.TemporaryDirectory() as d:
    items = []
    for i in range(24):
        s.files[f"/b{i}.bin"] = blob
        items.append(Item(f"{s.base}/b{i}.bin", Path(d) / f"b{i}.bin", len(blob), sha))
    t0 = time.perf_counter()
    assert Downloader(BackgroundLoop(), lambda: 8).run(items) == 24
    secs = time.perf_counter() - t0
    print(f"python: 96 MiB in {secs:.2f}s = {96 / secs:.1f} MiB/s")
s.stop()
