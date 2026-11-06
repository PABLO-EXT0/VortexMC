"""Deep archive paths on Windows: the extended-length form is built correctly, and a deep tree still unpacks elsewhere."""
import io
import tarfile

from vortexmc.core import longpath
from vortexmc.core.security import safe_extract


def test_extended_forms():
    assert longpath.extended("C:\\Users\\a\\x") == "\\\\?\\C:\\Users\\a\\x"
    assert longpath.extended("\\\\?\\C:\\x") == "\\\\?\\C:\\x"
    assert longpath.extended("\\\\srv\\share\\x") == "\\\\?\\UNC\\srv\\share\\x"


def test_unchanged_off_windows(tmp_path, monkeypatch):
    monkeypatch.setattr(longpath.sys, "platform", "linux")
    assert longpath.long_path(tmp_path) == tmp_path


def test_a_300_character_member_unpacks(tmp_path):
    deep = "/".join(["rust-std-1.99.1-x86_64-pc-windows-gnu", "rust-std-x86_64-pc-windows-gnu", "lib/rustlib/x86_64-pc-windows-gnu/lib",
                     "librustc_std_workspace_std-c5059d0334a8e7c4.rmeta"])
    archive = tmp_path / "a.tar.gz"
    with tarfile.open(archive, "w:gz") as t:
        info = tarfile.TarInfo(deep)
        info.size = 3
        t.addfile(info, io.BytesIO(b"abc"))
    out = tmp_path / ("d" * 120) / ("e" * 100)
    out.mkdir(parents=True)
    safe_extract(archive, out)
    assert (out / deep).read_bytes() == b"abc" and len(str(out / deep)) > 300
