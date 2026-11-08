"""Helpers for native-mod tests: .hnmod files, signed with a real minisign layout, and a fake Rust toolchain.

The "compiler" is a script. Nothing in these tests compiles anything; a real build is a manual test.
"""
from __future__ import annotations

import base64
import hashlib
import io
import json
import shutil
import stat
import tarfile
import zipfile
from pathlib import Path

import fakehorizon as fake

A, B = "a" * 40, "b" * 40
MIX = "c" * 40
KEY_ID = b"12345678"
SEED = b"\x09" * 32


def hnmod(path: Path, mod_id: str = "zoom", version: str = "1.0.0", horizon: str = A, mixins: str = MIX, hooks: int | None = None,
          extra: dict | None = None, mixin_extra: str = "", manifest: dict | None = None) -> Path:
    native = {"schema": 1, "id": mod_id, "version": version, "game": "26.3", "horizon": horizon, "mixins": mixins}
    if hooks:
        native["hooks"] = hooks
    native.update(manifest or {})
    toml = f'[mod]\nid = "{mod_id}"\nversion = "{version}"\n[compatibility]\nhorizon_revision = "{horizon}"\n{mixin_extra}'
    files = {"horizon-native.json": json.dumps(native), f"mixins/{mod_id}/horizon-mixin.toml": toml, f"mixins/{mod_id}/hook.rs": "fn hook() {}\n"}
    files.update(extra or {})
    with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED) as z:
        for name, body in files.items():
            z.writestr(name, body)
    return path


def public_key() -> str:
    return base64.b64encode(b"Ed" + KEY_ID + fake.keypair(SEED)[0]).decode()


def minisig(data: bytes, *, prehashed: bool = True, comment: str = "timestamp:1", key_id: bytes = KEY_ID, seed: bytes = SEED) -> str:
    message = hashlib.blake2b(data, digest_size=64).digest() if prehashed else data
    sig = fake.sign(seed, message)
    head = base64.b64encode((b"ED" if prehashed else b"Ed") + key_id + sig).decode()
    tail = base64.b64encode(fake.sign(seed, sig + comment.encode())).decode()
    return f"untrusted comment: signature\n{head}\ntrusted comment: {comment}\n{tail}\n"


def registry_entry(path: Path, mod_id: str, url: str, *, kind: str = "native-mod", version: str = "1.0.0", key: str | None = None,
                   signature: str | None = None, horizon: str = A, mixins: str = MIX) -> dict:
    data = path.read_bytes()
    api = f"native-1/{horizon}/{mixins}" if kind == "native-mod" else "0.2"
    file = {"name": path.name, "url": url, "size": len(data), "sha256": hashlib.sha256(data).hexdigest()}
    if signature:
        file["signature"] = signature
    project = {"id": mod_id, "kind": kind, "name": mod_id.title(), "summary": "One line.", "authors": ["Someone"], "license": "MIT",
               "source": "https://github.com/x/y", "versions": [{"version": version, "api": api, "game": "26.3", "file": file}]}
    if key:
        project["key"] = key
    return project


def script(path: Path, body: str) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text("#!/usr/bin/env python3\n" + body, encoding="utf-8")
    path.chmod(path.stat().st_mode | stat.S_IXUSR | stat.S_IXGRP | stat.S_IXOTH)


FAKE_CARGO = r'''
import json, os, shutil, sys, time
from pathlib import Path
args = sys.argv[1:]
log = Path(os.environ["HOME"]).parent / "tools.log"
with log.open("a") as f:
    f.write(json.dumps({"args": args, "env": dict(os.environ)}) + "\n")
def opt(name):
    return args[args.index(name) + 1]
mode = (Path(os.environ["HOME"]).parent / "fake-mode")
mode = mode.read_text() if mode.exists() else ""
if args[0] == "install":
    root = Path(opt("--root"))
    (root / "bin").mkdir(parents=True, exist_ok=True)
    tool = root / "bin" / "horizon-mixins"
    tool.write_text("""#!/usr/bin/env python3
import shutil, sys
from pathlib import Path
a = sys.argv[1:]
w, m, o = a[a.index("--workspace") + 1], a[a.index("--mods") + 1], a[a.index("--out") + 1]
shutil.copytree(w, o)
Path(o, "applied.txt").write_text(" ".join(sorted(p.name for p in Path(m).iterdir())))
""")
    tool.chmod(0o755)
elif args[0] == "build":
    print("   Compiling tokio v1.0.0", flush=True)
    sys.stdout.write("    Building [=>   ] 10/20: tokio\r"); sys.stdout.flush()
    if mode == "fail":
        print("error[E0308]: mismatched types\n  --> src/lib.rs:1:1"); sys.exit(101)
    if mode == "hang":
        import subprocess
        child = subprocess.Popen([sys.executable, "-c", "import time; time.sleep(60)"])
        Path(os.environ["HOME"]).parent.joinpath("child.pid").write_text(str(child.pid))
        Path(os.environ["HOME"]).parent.joinpath("hanging").write_text("1")
        time.sleep(60)
    if mode.startswith("fail-if-applied:"):
        applied = Path(args[args.index("--manifest-path") + 1]).parent.joinpath("applied.txt").read_text().split()
        bad = mode.split(":", 1)[1]
        if bad in applied:
            print("error[E0599]: no method\n  --> mixins/" + bad + "/hook.rs:1:1"); sys.exit(101)
    out = Path(os.environ["CARGO_TARGET_DIR"]) / opt("--profile")
    out.mkdir(parents=True, exist_ok=True)
    (out / "horizon-client").write_text("#!/bin/sh\necho modded game\n")
    (out / "horizon-client").chmod(0o755)
    print("    Finished", flush=True)
'''


def install_fake_toolchain(native) -> None:
    """Puts a fake toolchain and already-unpacked sources where the pipeline looks, and a machine that passes the checks."""
    t = native.toolchains
    t.target = "x86_64-unknown-linux-gnu"
    script(t.dir / "bin" / "cargo", FAKE_CARGO)
    (t.dir / ".installed").write_text("1.99.1")
    t.prerequisites = lambda probe=None: None
    native.admin = lambda: False

    def commit_tree(repo, commit, folder, task):
        folder.mkdir(parents=True, exist_ok=True)
        (folder / "Cargo.toml").write_text('[workspace]\n[profile.fast]\ninherits = "release"\n')
        (folder / "Cargo.lock").write_text("version = 4\n")
        (folder / "crates" / "horizon-mixins-cli").mkdir(parents=True, exist_ok=True)
        return folder
    native.builder.commit_tree = commit_tree


def base_build(horizon, build_id: str = "nightly-2026-11-03-abc1234") -> dict:
    """An installed, prepared base without going through a release."""
    folder = horizon.build_dir(build_id)
    folder.mkdir(parents=True)
    (folder / "horizon-client").write_text("#!/bin/sh\necho plain game\n")
    (folder / "horizon-client").chmod(0o755)
    (folder / "horizon-server").write_text("server")
    meta = {"id": build_id, "title": "Nightly 2026-11-03", "installed": 1.0, "horizon": "0.2", "launch_api": "0.1.0", "minecraft": "26.3", "java_major": 25,
            "client": {"options": [{"name": n} for n in fake.CLIENT_OPTIONS]}, "prepare": {}}
    (folder / "vortexmc-build.json").write_text(json.dumps(meta))
    prepared = horizon.prepared_dir(build_id)
    prepared.mkdir(parents=True)
    (prepared / "horizon-resources.json").write_text("{}")
    return meta


def commit_archive(top: str, commit: str, path: Path, files: dict | None = None) -> None:
    """The shape `git archive` gives: a pax global header naming the commit."""
    with tarfile.open(path, "w:gz", format=tarfile.PAX_FORMAT, pax_headers={"comment": commit}) as t:
        for name, body in (files or {"Cargo.toml": b"[workspace]\n"}).items():
            info = tarfile.TarInfo(f"{top}/{name}")
            info.size = len(body)
            t.addfile(info, io.BytesIO(body))


def clean(path: Path) -> None:
    shutil.rmtree(path, ignore_errors=True)
