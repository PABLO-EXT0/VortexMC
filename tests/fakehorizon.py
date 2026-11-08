"""A stand-in for Horizon's programs, written as a script per Launch API docs, plus a signed release."""
from __future__ import annotations

import base64
import hashlib
import io
import json
import stat
import tarfile
from pathlib import Path

from vortexmc.services import ed25519 as ed

SERVER_JAR = b"server"
VERSION_JSON = json.dumps({"id": "26.3", "downloads": {"server": {"url": "/server.jar", "size": len(SERVER_JAR)}}}).encode()
PIN = hashlib.sha1(VERSION_JSON).hexdigest()
CLIENT_OPTIONS = ["--resources", "--game-dir", "--home", "--width", "--height", "--session-stdin", "--launch-api"]
PREPARE_OPTIONS = ["--prepare", "--server-jar", "--minecraft-dir", "--version-json", "--client-jar", "--libraries-dir",
                   "--assets-dir", "--java-home", "--output", "--check", "--complete", "--progress", "--launch-api"]
BODY = r'''#!/usr/bin/env python3
import json, os, sys, time
from pathlib import Path
kind = %(kind)r
reply = %(reply)r
argv = sys.argv[1:]
log = Path(__file__).parent / (kind + ".argv")
with log.open("a") as f:
    f.write(json.dumps(argv) + "\n")
(Path(__file__).parent / (kind + ".env")).write_text(json.dumps({k: v for k, v in os.environ.items() if k.startswith("HORIZON_OFFLINE")}))
if argv == ["--launch-api"]:
    print(json.dumps(reply)); sys.exit(0)
def opt(name):
    return argv[argv.index(name) + 1]
if kind == "prepare":
    out = Path(opt("--output"))
    if "--check" in argv:
        if (out / "horizon-resources.json").is_file():
            sys.exit(0)
        print("resources are missing: run --prepare"); sys.exit(1)
    print(json.dumps({"message": "Reading"})); print("not json"); print(json.dumps({"fraction": 0.5, "extra": 1}), flush=True)
    if os.environ.get("FAKE_PREPARE") == "fail":
        print(json.dumps({"error": "pin mismatch"})); sys.exit(1)
    if os.environ.get("FAKE_PREPARE") == "slow":
        time.sleep(30)
    (out / "horizon-resources.json").write_text("{}")
    print(json.dumps({"fraction": 1})); sys.exit(0)
if kind == "client":
    if "--session-stdin" in argv:
        print("session " + sys.stdin.read())
    print("[main/INFO] hello from horizon", flush=True)
    code = int((Path(opt("--game-dir")) / "exit-code").read_text() or 0) if (Path(opt("--game-dir")) / "exit-code").exists() else 0
    if code in (1, 101):
        print("Horizon: crash report saved to /x/crash.txt", file=sys.stderr)
    sys.exit(code)
'''


def program(kind: str, api: str = "0.1.0", options: list[str] | None = None) -> bytes:
    names = options or (CLIENT_OPTIONS if kind == "client" else PREPARE_OPTIONS)
    reply = {"launch_api": api, "horizon": "1.2.3", "options": [{"name": n, "value": None} for n in names]}
    if kind == "prepare":
        reply.update(minecraft="26.3", java_major=25)
    return (BODY % {"kind": kind, "reply": reply}).encode()


def archive(api: str = "0.1.0", client_options: list[str] | None = None) -> bytes:
    out = io.BytesIO()
    with tarfile.open(fileobj=out, mode="w:gz") as t:
        files = {"horizon-client": program("client", api, client_options), "horizon-prepare": program("prepare", api),
                 "research-lock.json": json.dumps({"minecraft": {"manifest_sha1": PIN}}).encode()}
        for name, body in files.items():
            info = tarfile.TarInfo(f"horizon-linux-x86_64/{name}")
            info.size, info.mode = len(body), 0o755
            t.addfile(info, io.BytesIO(body))
    return out.getvalue()


# --- a test-only signer built on the verifier's own arithmetic (RFC 8032) ---
def _point(n: int) -> bytes:
    x, y, z, _ = ed._mul(n, ed.BASE)
    inv = pow(z, -1, ed.P)
    x, y = x * inv % ed.P, y * inv % ed.P
    return (y | (x & 1) << 255).to_bytes(32, "little")


def keypair(seed: bytes) -> tuple[bytes, bytes]:
    h = hashlib.sha512(seed).digest()
    a = int.from_bytes(h[:32], "little") & ((1 << 254) - 8) | (1 << 254)
    return _point(a), h


def sign(seed: bytes, message: bytes) -> bytes:
    public, h = keypair(seed)
    a = int.from_bytes(h[:32], "little") & ((1 << 254) - 8) | (1 << 254)
    r = int.from_bytes(hashlib.sha512(h[32:] + message).digest(), "little") % ed.L
    big_r = _point(r)
    k = int.from_bytes(hashlib.sha512(big_r + public + message).digest(), "little") % ed.L
    return big_r + ((r + k * a) % ed.L).to_bytes(32, "little")


SEED = b"\x07" * 32
PUBLIC = base64.b64encode(keypair(SEED)[0]).decode()


def publish(server, body: bytes, asset: str = "horizon-linux-x86_64.tar.gz", title: str = "Nightly 2026-11-03 · abc1234",
            seed: bytes = SEED) -> str:
    """Puts a signed release on the fake server; returns its release URL."""
    sums = f"{hashlib.sha256(body).hexdigest()}  {asset}\n".encode()
    sig = base64.b64encode(sign(seed, b"horizon release nightly\n" + sums)) + b"\n"
    server.files.update({f"/d/{asset}": body, "/d/SHA256SUMS": sums, "/d/SHA256SUMS.sig": sig})
    files = [(asset, body), ("SHA256SUMS", sums), ("SHA256SUMS.sig", sig)]
    release = {"tag_name": "nightly", "name": title, "assets": [
        {"name": n, "size": len(b), "browser_download_url": f"{server.base}/d/{n}"} for n, b in files]}
    server.files["/release"] = json.dumps(release).encode()
    return f"{server.base}/release"
