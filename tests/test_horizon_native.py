"""Native mods: reading files, signatures, the registry and build planning. Nothing here compiles or runs a mod."""
import hashlib
import json
import stat
import tarfile
import zipfile

import pytest

import nativefx as fx
from vortexmc.core.errors import ValidationError, VortexError
from vortexmc.services import horizon_build as hb
from vortexmc.services import horizon_bundle as bundle
from vortexmc.services import minisign
from vortexmc.api import Api
from vortexmc.services.horizon_buildenv import parse_progress, scrubbed_env
from vortexmc.services.horizon_bundle import BadBundle, Native
from vortexmc.services.horizon_pipeline import Builder, repin, sync
from vortexmc.services.horizon_store import ModStore, read_enabled, set_enabled
from vortexmc.services.horizon_toolchain import Toolchain, ToolchainManager, host_target, linux_command, linux_gaps


def downloader(ctx):
    return Api(ctx)._game.downloader


class Quiet:
    cancelled = False

    def update(self, *a, **k):
        pass

    def check_cancelled(self):
        pass


def write_zip(path, entries):
    with zipfile.ZipFile(path, "w") as z:
        for name, body in entries.items():
            z.writestr(name, body)
    return path


def native(mod_id, horizon, hooks=None, mixins=fx.MIX):
    return Native(mod_id, "1", "26.3", horizon, mixins, hooks)


# --- reading files ---
def test_a_good_bundle_reads(tmp_path):
    info = bundle.read_file(fx.hnmod(tmp_path / "zoom.hnmod", hooks=2))
    assert (info.kind, info.id, info.native.horizon, info.native.hooks) == ("native", "zoom", fx.A, 2)
    assert len(info.sha256) == 64


@pytest.mark.parametrize("name", ["../evil.rs", "mixins/zoom/../../evil.rs", "/etc/passwd", "mixins\\zoom\\x.rs", "C:/evil.rs", "mixins/zoom//x.rs", "mixins/zoom/./x.rs"])
def test_zip_slip_paths_are_refused(tmp_path, name):
    path = fx.hnmod(tmp_path / "bad.hnmod", extra={name: "fn evil() {}"})
    with pytest.raises(BadBundle):
        bundle.read_file(path)


def test_a_symlink_entry_is_refused(tmp_path):
    path = fx.hnmod(tmp_path / "bad.hnmod")
    with zipfile.ZipFile(path, "a") as z:
        info = zipfile.ZipInfo("mixins/zoom/link.rs")
        info.create_system = 3
        info.external_attr = (stat.S_IFLNK | 0o777) << 16
        z.writestr(info, "/etc/passwd")
    with pytest.raises(BadBundle, match="link"):
        bundle.read_file(path)


@pytest.mark.parametrize("name", ["mixins/other/x.rs", "build.sh", "mixins/zoom/run.sh", "mixins/zoom/a/b/script.py", "mod.wasm", "mixins/zoom/lib.so"])
def test_files_outside_the_rules_are_refused(tmp_path, name):
    with pytest.raises(BadBundle, match="unexpected"):
        bundle.read_file(fx.hnmod(tmp_path / "bad.hnmod", extra={name: "x"}))


def test_a_duplicate_path_is_refused_even_by_case(tmp_path):
    path = fx.hnmod(tmp_path / "bad.hnmod", extra={"mixins/zoom/A.rs": "a", "mixins/zoom/a.rs": "b"})
    with pytest.raises(BadBundle, match="twice"):
        bundle.read_file(path)


def test_size_caps(tmp_path):
    many = {f"mixins/zoom/f{i}.rs": "" for i in range(bundle.MAX_NATIVE_ENTRIES + 1)}
    with pytest.raises(BadBundle, match="too many"):
        bundle.read_file(fx.hnmod(tmp_path / "many.hnmod", extra=many))
    path = fx.hnmod(tmp_path / "bomb.hnmod")
    with zipfile.ZipFile(path, "a", zipfile.ZIP_DEFLATED) as z:
        z.writestr("mixins/zoom/data/big.bin", b"\0" * (65 * 1024 ** 2))
    with pytest.raises(BadBundle, match="too much|bomb"):
        bundle.read_file(path)


@pytest.mark.parametrize("change", [{"id": "../x"}, {"id": "Zoom"}, {"horizon": "main"}, {"horizon": "A" * 40}, {"mixins": "abc"}, {"schema": 2}, {"hooks": 0},
                                    {"hooks": True}, {"surprise": 1}, {"version": ""}])
def test_manifest_rules(tmp_path, change):
    with pytest.raises(BadBundle):
        bundle.read_file(fx.hnmod(tmp_path / "bad.hnmod", manifest=change))


def test_the_two_manifests_must_agree(tmp_path):
    path = tmp_path / "bad.hnmod"
    native_json = {"schema": 1, "id": "zoom", "version": "1", "game": "26.3", "horizon": fx.A, "mixins": fx.MIX}
    toml = f'[mod]\nid = "zoom"\nversion = "1"\n[compatibility]\nhorizon_revision = "{fx.B}"\n'
    write_zip(path, {"horizon-native.json": json.dumps(native_json), "mixins/zoom/horizon-mixin.toml": toml})
    with pytest.raises(BadBundle, match="different Horizon commits"):
        bundle.read_file(path)


def test_unsupported_tables_are_named_and_not_installed(tmp_path):
    path = fx.hnmod(tmp_path / "trait.hnmod", mixin_extra='[api]\npath = "api"\n')
    assert bundle.read_file(path).native.unsupported == ("a trait mod ([api])",)
    with pytest.raises(BadBundle, match="cannot build yet"):
        ModStore(tmp_path / "game").add(path, {"source": "local"})


def test_unpack_only_writes_inside(tmp_path):
    path = fx.hnmod(tmp_path / "zoom.hnmod", extra={"mixins/zoom/data/a.txt": "hello"})
    bundle.unpack_native(path, tmp_path / "out")
    assert (tmp_path / "out/mixins/zoom/data/a.txt").read_text() == "hello"


def test_other_kinds(tmp_path):
    content = write_zip(tmp_path / "c.hmod", {"horizon-mod.toml": 'id = "blocks"\nversion = "1"\ncapabilities = ["registries"]\n', "assets/blocks/a/b.json": "{}"})
    assert bundle.read_file(content).kind == "content"
    assert bundle.read_file(write_zip(tmp_path / "s.hshader", {"horizon-shaders.toml": 'id = "glow"\nversion = "1"\n', "a.wgsl": ""})).kind == "shader"
    with pytest.raises(BadBundle, match="native code"):
        bundle.read_file(write_zip(tmp_path / "n.hmod", {"horizon-native.json": "{}", "horizon-mod.toml": ""}))
    with pytest.raises(BadBundle, match="unexpected"):
        bundle.read_file(write_zip(tmp_path / "x.hmod", {"horizon-mod.toml": 'id = "a"\nversion = "1"\n', "run.sh": ""}))
    with pytest.raises(BadBundle, match="not a readable"):
        (tmp_path / "junk.hnmod").write_bytes(b"not a zip")
        bundle.read_file(tmp_path / "junk.hnmod")


def test_pack_overrides_are_limited(tmp_path):
    head = 'format = 1\nid = "cozy"\nversion = "1"\n'
    assert bundle.read_file(write_zip(tmp_path / "ok.hpack", {"horizon-modpack.toml": head, "overrides/options.txt": ""})).kind == "pack"
    with pytest.raises(BadBundle, match="may not"):
        bundle.read_file(write_zip(tmp_path / "bad.hpack", {"horizon-modpack.toml": head, "overrides/horizon-native-mods/evil.hnmod": ""}))


def test_a_folder_becomes_a_checked_file(tmp_path):
    src = tmp_path / "src"
    src.mkdir()
    (src / "horizon-mixin.toml").write_text(f'[mod]\nid = "dev"\nversion = "1"\n[compatibility]\nhorizon_revision = "{fx.A}"\n')
    (src / "hook.rs").write_text("fn hook() {}")
    info = bundle.pack_folder(src, tmp_path / "dev.hnmod", fx.MIX)
    assert (info.id, info.native.mixins) == ("dev", fx.MIX)
    (src / "link.rs").symlink_to("/etc/passwd")
    with pytest.raises(BadBundle, match="link"):
        bundle.pack_folder(src, tmp_path / "dev2.hnmod", fx.MIX)


# --- horizon-mods.txt ---
def test_enable_list_keeps_other_lines(tmp_path):
    (tmp_path / "horizon-mods.txt").write_text("# note\nmod.a:true\nother:1\nmod.b:false\n")
    set_enabled(tmp_path, "c", True)
    set_enabled(tmp_path, "a", False)
    text = (tmp_path / "horizon-mods.txt").read_text()
    assert read_enabled(tmp_path) == {"c"} and "# note" in text and "other:1" in text


def test_store_places_files_and_toggles(tmp_path):
    store = ModStore(tmp_path / "game")
    store.add(fx.hnmod(tmp_path / "x.hnmod"), {"source": "local"})
    assert (tmp_path / "game/horizon-native-mods/zoom.hnmod").is_file()
    assert [n.id for _, n, _ in store.enabled_native()] == ["zoom"]
    store.toggle("horizon-native-mods/zoom.hnmod", False)
    assert store.enabled_native() == []
    for bad in ("../x.hnmod", "horizon-native-mods/../../x.hnmod", "instance.json", "horizon-native-mods/a/b.hnmod"):
        with pytest.raises(VortexError):
            store.toggle(bad, True)


def test_a_broken_file_that_is_on_stops_the_build_and_is_listed(tmp_path):
    store = ModStore(tmp_path / "game")
    store.add(fx.hnmod(tmp_path / "x.hnmod"), {"source": "local"})
    (tmp_path / "game/horizon-native-mods/zoom.hnmod").write_bytes(b"garbage")
    assert store.rows()[0]["error"]
    with pytest.raises(BadBundle):
        store.enabled_native()


# --- minisign ---
@pytest.mark.parametrize("prehashed", [True, False])
def test_signature_verifies(prehashed):
    key = minisign.read_key(fx.public_key())
    assert minisign.check(b"file", fx.minisig(b"file", prehashed=prehashed), key) == "timestamp:1"


def test_bad_signatures_fail():
    key = minisign.read_key(fx.public_key())
    good = fx.minisig(b"file")
    with pytest.raises(minisign.BadSignature):
        minisign.check(b"other", good, key)
    with pytest.raises(minisign.BadSignature, match="different key"):
        minisign.check(b"file", fx.minisig(b"file", key_id=b"87654321"), key)
    with pytest.raises(minisign.BadSignature, match="trusted comment"):
        minisign.check(b"file", good.replace("timestamp:1", "timestamp:2"), key)
    with pytest.raises(minisign.BadSignature):
        minisign.check(b"file", fx.minisig(b"file", seed=b"\x01" * 32), key)
    for junk in ("", "x\ny", None, 5):
        with pytest.raises(minisign.BadSignature):
            minisign.check(b"file", junk, key)


# --- planning ---
def test_mismatch_names_mods_and_commits():
    with pytest.raises(hb.CommitMismatch) as e:
        hb.resolve_commit([native("zoom", fx.A), native("minimap", fx.B), native("hud", fx.A)], lambda: "x")
    assert "zoom" in e.value.message and "minimap" in e.value.message and fx.A[:7] in e.value.message
    assert e.value.details["groups"] == [{"commit": fx.A[:7], "mods": ["hud", "zoom"]}, {"commit": fx.B[:7], "mods": ["minimap"]}]


def test_hook_mods_do_not_pin():
    assert hb.resolve_commit([native("zoom", fx.A), native("hud", fx.B, hooks=1)], lambda: "x") == fx.A
    assert hb.resolve_commit([native("hud", fx.B, hooks=1)], lambda: "game") == "game"


def test_newest_mixins_wins():
    dates = {"1" * 40: "2026-01-01T00:00:00Z", "2" * 40: "2026-03-01T00:00:00Z"}
    mods = [native("a", fx.A, mixins="1" * 40), native("b", fx.A, mixins="2" * 40)]
    assert hb.resolve_mixins(mods, dates.get) == "2" * 40
    assert hb.resolve_mixins([], dates.get) == hb.MIXINS_DEFAULT


def test_cache_key_covers_everything_and_ignores_order():
    base = hb.cache_key(fx.A, fx.MIX, "1.99.1", "performance", [("a", "1"), ("b", "2")])
    assert base == hb.cache_key(fx.A, fx.MIX, "1.99.1", "performance", [("b", "2"), ("a", "1")])
    others = [hb.cache_key(fx.B, fx.MIX, "1.99.1", "performance", [("a", "1"), ("b", "2")]),
              hb.cache_key(fx.A, fx.A, "1.99.1", "performance", [("a", "1"), ("b", "2")]),
              hb.cache_key(fx.A, fx.MIX, "1.99.2", "performance", [("a", "1"), ("b", "2")]),
              hb.cache_key(fx.A, fx.MIX, "1.99.1", "release", [("a", "1"), ("b", "2")]),
              hb.cache_key(fx.A, fx.MIX, "1.99.1", "performance", [("a", "1"), ("b", "3")]),
              hb.cache_key(fx.A, fx.MIX, "1.99.1", "performance", [("a", "1")])]
    assert base not in others and len(set(others)) == len(others)
    assert hb.VERSION.match(hb.version_name(fx.A, base))


def test_record_compares_exact_hashes(tmp_path):
    (tmp_path / hb.RECORD).write_text(json.dumps({"mods": [{"id": "a", "sha256": "1"}]}))
    (tmp_path / ".installed").write_text("")
    record = hb.read_record(tmp_path)
    assert hb.record_matches(record, [("a", "1")])
    assert not hb.record_matches(record, [("a", "2")]) and not hb.record_matches(record, []) and not hb.record_matches(None, [("a", "1")])


def test_a_mods_crate_may_not_add_packages():
    base = '[[package]]\nname = "serde"\nversion = "1"\nsource = "registry+x"\nchecksum = "a"\n'
    assert hb.locked_crates_only(base, base + '[[package]]\nname = "local"\nversion = "1"\n') == []
    assert hb.locked_crates_only(base, base + '[[package]]\nname = "evil"\nversion = "9"\nsource = "registry+x"\nchecksum = "b"\n') == ["evil 9"]


def test_hooks_version_is_read():
    assert hb.hooks_in("pub(crate) const NATIVE_HOOKS_API: u32 = 412;") == 412 and hb.hooks_in("nothing") is None


# --- tools ---
def test_cargo_output_is_parsed():
    assert parse_progress("   Compiling tokio v1.2.3") == {"crate": "tokio"}
    assert parse_progress("    Building [=====>  ] 120/384: horizon") == {"done": 120, "total": 384}
    assert parse_progress("warning: unused") is None


def test_environment_is_an_allow_list(tmp_path):
    chain = Toolchain(tmp_path / "rust")
    environ = {"PATH": "/home/me/.cargo/bin:/usr/bin", "HOME": "/home/me", "GITHUB_TOKEN": "s", "VORTEX_CF_API_KEY": "s", "AWS_SECRET_ACCESS_KEY": "s", "SSH_AUTH_SOCK": "/s",
               "DBUS_SESSION_BUS_ADDRESS": "x", "GNOME_KEYRING_CONTROL": "/k", "RUSTFLAGS": "-C evil", "RUSTC_WRAPPER": "evil", "DISPLAY": ":0",
               "HTTPS_PROXY": "http://user:pw@proxy:1", "CARGO_BUILD_JOBS": "4"}
    env = scrubbed_env(home=tmp_path / "h", tmp=tmp_path / "t", cargo_home=tmp_path / "c", chain=chain, network=True, environ=environ)
    for name in ("GITHUB_TOKEN", "VORTEX_CF_API_KEY", "AWS_SECRET_ACCESS_KEY", "SSH_AUTH_SOCK", "DBUS_SESSION_BUS_ADDRESS", "GNOME_KEYRING_CONTROL", "RUSTFLAGS", "RUSTC_WRAPPER", "DISPLAY", "HTTPS_PROXY"):
        assert name not in env
    assert "/home/me" not in env["PATH"] and env["HOME"] == str(tmp_path / "h") and env["CARGO_BUILD_JOBS"] == "4"
    offline = scrubbed_env(home=tmp_path, tmp=tmp_path, cargo_home=tmp_path, chain=chain, network=False, environ={"HTTPS_PROXY": "http://proxy:1"})
    assert "HTTPS_PROXY" not in offline and offline["CARGO_NET_OFFLINE"] == "true"
    online = scrubbed_env(home=tmp_path, tmp=tmp_path, cargo_home=tmp_path, chain=chain, network=True, environ={"HTTPS_PROXY": "http://proxy:1"})
    assert online["HTTPS_PROXY"] == "http://proxy:1"


def test_hosts_and_linux_gaps():
    assert host_target("linux", "x86_64") == "x86_64-unknown-linux-gnu" and host_target("win32", "AMD64") == "x86_64-pc-windows-gnu"
    assert host_target("darwin", "arm64") == "aarch64-apple-darwin" and host_target("darwin", "x86_64") is None and host_target("win32", "arm64") is None
    assert "apt" in linux_command('ID=ubuntu\nID_LIKE=debian\n') and "dnf" in linux_command("ID=fedora") and linux_command("ID=solus") == ""
    gaps = linux_gaps(lambda argv: argv[0] == "cc", "ID=ubuntu")
    assert "pkg-config" in gaps["missing"] and "sudo apt" in gaps["command"]
    assert linux_gaps(lambda argv: True, "ID=ubuntu") is None


def test_toolchain_unpacks_components_and_checks_hashes(ctx, server, tmp_path):
    body = tmp_path / "rustc.tar.gz"
    with tarfile.open(body, "w:gz") as t:
        src = tmp_path / "rustc-exe"
        src.write_text("rust")
        t.add(src, "rustc-1.99.1-x/rustc/bin/rustc")
        t.add(src, "rustc-1.99.1-x/rustc/manifest.in")
        t.add(src, "rustc-1.99.1-x/install.sh")
    raw = body.read_bytes()
    server.files["/dist/rustc-1.99.1-x86_64-unknown-linux-gnu.tar.gz"] = raw
    hosts = {"x86_64-unknown-linux-gnu": {"rustc": hashlib.sha256(raw).hexdigest()}}
    manager = ToolchainManager(tmp_path / "rust", downloader(ctx), target="x86_64-unknown-linux-gnu", dist=f"{server.base}/dist", hosts=hosts)
    chain = manager.install(Quiet())
    assert (chain.dir / "bin/rustc").read_text() == "rust" and not (chain.dir / "manifest.in").exists() and not (chain.dir / "install.sh").exists()
    assert manager.installed() == chain
    bad = ToolchainManager(tmp_path / "rust2", downloader(ctx), target="x86_64-unknown-linux-gnu", dist=f"{server.base}/dist",
                           hosts={"x86_64-unknown-linux-gnu": {"rustc": "0" * 64}})
    with pytest.raises(VortexError):
        bad.install(Quiet())
    assert bad.installed() is None


def test_commit_archive_must_be_that_commit(ctx, server, tmp_path):
    builder = Builder(tmp_path / "native", downloader(ctx), None, archive_url=f"{server.base}/{{repo}}/{{commit}}.tar.gz")
    (tmp_path / "native/tmp").mkdir(parents=True)
    fx.commit_archive(f"horizon-{fx.A}", fx.A, tmp_path / "good.tgz")
    server.files[f"/x/h/{fx.A}.tar.gz"] = (tmp_path / "good.tgz").read_bytes()
    tree = builder.commit_tree("x/h", fx.A, tmp_path / "native/source" / fx.A, Quiet())
    assert (tree / "Cargo.toml").is_file() and (tree / ".horizon-revision").read_text() == fx.A
    fx.commit_archive(f"horizon-{fx.B}", fx.B, tmp_path / "other.tgz")
    server.files[f"/x/h/{fx.B}.tar.gz"] = (tmp_path / "good.tgz").read_bytes()
    with pytest.raises(ValidationError, match="not commit"):
        builder.commit_tree("x/h", fx.B, tmp_path / "native/source" / fx.B, Quiet())
    assert not (tmp_path / "native/source" / fx.B).exists()


def test_repin_changes_only_the_pin(tmp_path):
    (tmp_path / "horizon-mixin.toml").write_text(f'[mod]\nid = "a"\n[compatibility]\nhorizon_revision = "{fx.A}"\n')
    repin(tmp_path, fx.B)
    assert f'horizon_revision = "{fx.B}"' in (tmp_path / "horizon-mixin.toml").read_text()


def test_sync_keeps_unchanged_file_times(tmp_path):
    a, b = tmp_path / "a", tmp_path / "b"
    (a / "x").mkdir(parents=True)
    (a / "x/one.rs").write_text("1")
    (a / "two.rs").write_text("2")
    sync(a, b)
    import os
    os.utime(b / "x/one.rs", (1, 1))
    (a / "two.rs").write_text("3")
    (b / "stale.rs").write_text("old")
    sync(a, b)
    assert (b / "x/one.rs").stat().st_mtime == 1 and (b / "two.rs").read_text() == "3" and not (b / "stale.rs").exists()
