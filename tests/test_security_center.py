"""M17: redaction, hostile archives, the Security page's data, diagnostics, audit log, confirmation gates, CSP."""
import io
import json
import re
import zipfile
from pathlib import Path

import pytest

from vortexmc.api import Api
from vortexmc.core.errors import ValidationError
from vortexmc.core.security import (CSP, check_zip, external_host, forget_secrets, redact_counted, redact_text,
                                    register_secret, safe_join)
from vortexmc.services.download_hosts import url_allowed


# --- redaction ---
@pytest.mark.parametrize("raw,secret", [
    ("access_token=abcdef1234567890abcdef", "abcdef1234567890abcdef"),
    ("Authorization: Bearer abc.def.ghi-123456789", "abc.def.ghi-123456789"),
    ("--accessToken eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjM0NTY3ODkwIn0.dBjftJeZ4CVPmB92K27uhbUJU1p1r_wW1gFWFOEjXk", "eyJhbGciOiJIUzI1NiJ9"),
    ("mail me at someone@example.com", "someone@example.com"),
    ("https://example.com/x?api_key=SECRETVALUE123456", "SECRETVALUE123456"),
    ("client_secret: hunter2hunter2", "hunter2hunter2"),
])
def test_secrets_are_masked(raw, secret):
    out, n = redact_counted(raw)
    assert secret not in out and n >= 1


def test_registered_secret_and_extra_names_are_masked_anywhere():
    register_secret("my-very-private-value-42")
    try:
        assert "my-very-private-value-42" not in redact_text("odd place: my-very-private-value-42!")
    finally:
        forget_secrets()
    assert "Notch" not in redact_text("Setting user: Notch joined", extra=["Notch"])


def test_user_name_in_paths_is_masked():
    out = redact_text(r"C:\Users\pablo\AppData\Roaming\x and /home/pablo/.local")
    assert "pablo" not in out


def test_hashes_and_plain_text_survive():
    sha1 = "a" * 40
    out = redact_text(f"hash {sha1} for mod lumen-1.4.0.jar")
    assert sha1 in out and "lumen-1.4.0.jar" in out


# --- external addresses and the allowlist ---
@pytest.mark.parametrize("bad", ["http://example.com/x", "https://user:pw@example.com/", "https://localhost/x", "https://[::1]/", "javascript:alert(1)", "https://exa mple.com", "https://127.0.0.1/x", "file:///etc/passwd", "https://xn--e1afmkfd.com/", ""])
def test_external_host_refuses(bad):
    with pytest.raises(ValidationError):
        external_host(bad)


def test_external_host_accepts_plain_https():
    assert external_host("https://example.com/a?b=1") == "example.com"


def test_download_allowlist_rejects_lookalikes():
    assert url_allowed("https://cdn.modrinth.com/data/x.jar")
    for bad in ("http://cdn.modrinth.com/x", "https://cdn.modrinth.com.evil.io/x", "https://evil.io/cdn.modrinth.com", "https://example.invalid/x"):
        assert not url_allowed(bad)


def test_csp_has_no_inline_or_remote_script_and_no_framing():
    assert "unsafe-inline" not in CSP
    script = next(d for d in CSP.split(";") if d.strip().startswith("script-src")).split()
    assert script == ["script-src", "'self'", "'unsafe-eval'"]      # pywebview's bridge needs eval: see core/security.py
    assert "script-src 'self'" in CSP and "frame-ancestors 'none'" in CSP and "object-src 'none'" in CSP


def test_ui_server_sends_the_security_headers():
    import urllib.request
    from pathlib import Path
    from vortexmc.core.uiserver import UIServer
    srv = UIServer(Path(__file__).resolve().parent.parent / "vortexmc" / "ui")
    base = srv.start()
    try:
        with urllib.request.urlopen(f"{base.rstrip('/')}/index.html", timeout=5) as r:
            assert r.headers["Content-Security-Policy"] == CSP
            assert r.headers["Referrer-Policy"] == "no-referrer" and r.headers["X-Frame-Options"] == "DENY"
    finally:
        srv.stop()


# --- hostile archives ---
def make_zip(entries):
    buf = io.BytesIO()
    with zipfile.ZipFile(buf, "w", zipfile.ZIP_DEFLATED) as z:
        for name, body in entries:
            if isinstance(name, zipfile.ZipInfo):
                z.writestr(name, body)
            else:
                z.writestr(name, body)
    buf.seek(0)
    return zipfile.ZipFile(buf)


@pytest.mark.parametrize("name", ["../evil.txt", "a/../../evil.txt", "/abs/evil.txt", "C:/evil.txt", "a\\..\\..\\evil.txt"])
def test_zip_slip_names_are_refused(name):
    with pytest.raises(ValidationError):
        check_zip(make_zip([(name, b"x")]))


def test_symlink_member_is_refused():
    info = zipfile.ZipInfo("link")
    info.create_system = 3
    info.external_attr = (0o120777) << 16
    with pytest.raises(ValidationError):
        check_zip(make_zip([(info, b"/etc/passwd")]))


def test_too_many_files_and_oversize_are_refused():
    z = make_zip([(f"f{i}.txt", b"x") for i in range(12)])
    with pytest.raises(ValidationError):
        check_zip(z, max_files=10)
    z = make_zip([("big.bin", b"\0" * 5000)])
    with pytest.raises(ValidationError):
        check_zip(z, max_total=1000)
    with pytest.raises(ValidationError):
        check_zip(z, max_member=1000)


def test_safe_join_stays_inside(tmp_path):
    assert safe_join(tmp_path, "mods/a.jar") == tmp_path / "mods" / "a.jar"
    for bad in ("../x", "mods/../../x", "/etc/passwd"):
        with pytest.raises(ValidationError):
            safe_join(tmp_path, bad)


# --- the Security page's data ---
def test_status_lists_every_protection_and_the_privacy_statement(ctx):
    d = Api(ctx).get_security_status()["data"]
    ids = [i["id"] for i in d["items"]]
    assert ids == ["hashes", "hosts", "paths", "csp", "redaction", "keys", "updates"]
    assert d["worst"] in ("ok", "warn") and all(i["state"] in ("ok", "warn", "bad", "off") for i in d["items"])
    assert any("telemetry" in t for t in d["privacy"])
    assert d["stats"]["microsoft_login"] is False    # sign-in stays off until M21


def test_clear_caches_keeps_instances_and_audits(ctx):
    api = Api(ctx)
    inst = api.create_instance({"name": "Keep me", "mc_version": "1.21.1"})["data"]
    ctx.paths.tmp_dir.mkdir(parents=True, exist_ok=True)
    (ctx.paths.tmp_dir / "old.tmp").write_bytes(b"x")
    r = api.clear_caches()["data"]
    assert r["freed"] >= 0 and any(i["id"] == inst["id"] for i in api.list_instances()["data"]["instances"])
    assert any(e["action"] == "clear_caches" for e in api.list_audit_log()["data"])


def test_clear_tokens_works_with_sign_in_off(ctx):
    api = Api(ctx)
    assert api.clear_stored_tokens()["data"] == {"cleared": 0}


def test_diagnostics_preview_then_save_has_no_secrets(ctx):
    import logging
    api = Api(ctx)
    logging.getLogger("vortexmc.test").warning("access_token=SUPERSECRETTOKEN1234567890 for someone@example.com")
    api.clear_caches()   # leaves an entry in the audit log, so audit.log is part of the export
    prev = api.preview_diagnostics()["data"]
    assert {f["name"] for f in prev["files"]} >= {"system.txt", "audit.log"}
    assert "SUPERSECRETTOKEN" not in json.dumps(prev)
    saved = api.save_diagnostics(prev["handle"])["data"]
    path = ctx.paths.exports_dir / saved["name"]
    with zipfile.ZipFile(path) as z:
        blob = b"".join(z.read(n) for n in z.namelist()).decode("utf-8", "replace")
        assert [i.filename for i in z.infolist()] == [f["name"] for f in prev["files"]]
    assert "SUPERSECRETTOKEN" not in blob and "someone@example.com" not in blob
    assert api.save_diagnostics("nope")["ok"] is False


def test_audit_log_lists_and_clears(ctx):
    api = Api(ctx)
    api.create_instance({"name": "A", "mc_version": "1.21.1"})
    api.update_instance(api.list_instances()["data"]["instances"][0]["id"], {"memory_mb": 2048})
    assert api.clear_audit_log()["ok"]
    log = api.list_audit_log()["data"]
    assert len(log) == 1 and log[0]["action"] == "clear_audit"


# --- confirmation gates ---
def test_risky_settings_need_confirmation_then_audit(ctx):
    api = Api(ctx)
    iid = api.create_instance({"name": "R", "mc_version": "1.21.1"})["data"]["id"]
    r = api.update_instance(iid, {"jvm_args": "-javaagent:x.jar"})
    assert r["ok"] is False and r["error"]["code"] == "confirm_required"
    assert r["error"]["details"]["risks"][0]["level"] == "red"
    assert api.update_instance(iid, {"java_path": "/opt/java/bin/java"})["error"]["code"] == "confirm_required"
    ok = api.update_instance(iid, {"jvm_args": "-javaagent:x.jar"}, True)
    assert ok["ok"] and ok["data"]["jvm_args"] == "-javaagent:x.jar"
    assert api.update_instance(iid, {"jvm_args": ""})["ok"]          # clearing never asks
    assert api.update_instance(iid, {"memory_mb": 2048})["ok"]       # ordinary settings never ask
    assert any(e["action"] == "jvm_args_change" for e in api.list_audit_log()["data"])


def test_external_urls_need_confirmation(ctx, monkeypatch):
    opened = []
    monkeypatch.setattr("vortexmc.api_content.open_url", lambda u: opened.append(u))
    api = Api(ctx)
    r = api.open_content_page("https://example.com/page")
    assert r["error"]["code"] == "confirm_required" and r["error"]["details"]["host"] == "example.com" and not opened
    assert api.open_content_page("https://modrinth.com/mod/x")["ok"] and opened == ["https://modrinth.com/mod/x"]
    assert api.open_content_page("https://example.com/page", True)["ok"] and opened[-1] == "https://example.com/page"
    assert api.open_content_page("http://example.com/page", True)["ok"] is False
    assert any(e["action"] == "open_external_url" for e in api.list_audit_log()["data"])


def test_ui_code_never_evals():
    ui = Path(__file__).resolve().parent.parent / "vortexmc" / "ui" / "js"
    for f in ui.rglob("*.js"):
        assert not re.search(r"\beval\(|new Function\(", f.read_text(encoding="utf-8")), f
