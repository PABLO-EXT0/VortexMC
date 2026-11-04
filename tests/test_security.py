"""core/security.py: paths, hosts, archives."""
import io
import zipfile

import pytest

from vortexmc.core.errors import ValidationError
from vortexmc.core.security import check_zip, extract_member, hash_file, host_in, is_executable_name, read_member, safe_relative


@pytest.mark.parametrize("bad", ["../x", "a/../../x", "/etc/passwd", "C:/x", "C:\\x", "a//b", "a/./b", "", "con.txt", "a/aux", "a/b.", "a/b ", "a/b?.jar", "x\x00y", "a/" + "n" * 300])
def test_safe_relative_refuses(bad):
    with pytest.raises(ValidationError):
        safe_relative(bad)


def test_safe_relative_normalizes_backslashes():
    assert safe_relative("mods\\a.jar") == "mods/a.jar"


def test_host_in_needs_https_and_listed_host():
    assert host_in("https://cdn.modrinth.com/x", ["cdn.modrinth.com"])
    assert not host_in("http://cdn.modrinth.com/x", ["cdn.modrinth.com"])
    assert not host_in("https://cdn.modrinth.com.evil.io/x", ["cdn.modrinth.com"])
    assert not host_in("https://evilcdn.modrinth.com.x/", ["cdn.modrinth.com"]) and not host_in(None, ["a"])


def test_executable_names():
    assert is_executable_name("a/Run.BAT") and not is_executable_name("mods/a.jar") and not is_executable_name("kubejs/a.js")


def _zip(entries, tmp_path, **kw):
    path = tmp_path / "z.zip"
    with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED) as zf:
        for name, data in entries:
            zf.writestr(name, data)
    return zipfile.ZipFile(path)


def test_check_zip_rejects_duplicates_symlinks_and_bombs(tmp_path):
    with pytest.raises(ValidationError):
        check_zip(_zip([("a", b"1"), ("A", b"2")], tmp_path))
    path = tmp_path / "l.zip"
    with zipfile.ZipFile(path, "w") as zf:
        info = zipfile.ZipInfo("link")
        info.external_attr = 0o120777 << 16
        zf.writestr(info, "target")
    with zipfile.ZipFile(path) as zf, pytest.raises(ValidationError):
        check_zip(zf)
    with pytest.raises(ValidationError):
        check_zip(_zip([("bomb.bin", b"\0" * (50 * 1024 * 1024))], tmp_path))
    with pytest.raises(ValidationError):
        check_zip(_zip([("a", b"1"), ("b", b"2")], tmp_path), max_files=1)


def test_extract_member_streams_hashes_and_caps(tmp_path):
    zf = _zip([("a.txt", b"hello" * 100)], tmp_path)
    info = zf.infolist()[0]
    digest = extract_member(zf, info, tmp_path / "out" / "a.txt")
    assert digest == hash_file(tmp_path / "out" / "a.txt")
    with pytest.raises(ValidationError):
        extract_member(zf, info, tmp_path / "out" / "b.txt", limit=10)
    assert not (tmp_path / "out" / "b.txt").exists()
    assert read_member(zf, "a.txt", 1000) == b"hello" * 100
    with pytest.raises(ValidationError):
        read_member(zf, "a.txt", 10)
