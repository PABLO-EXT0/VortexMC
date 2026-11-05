"""The trust gate, alone and through the bridge: no path starts a build without a fresh yes from the dialog."""
import json

import pytest

import nativefx as fx
from nativefx_api import add_mod, hz, layout, make, token_for, wait  # noqa: F401
from vortexmc.services.horizon_trust import TTL, TrustGate, TrustRequired, fingerprint


# --- the gate on its own ---
def test_gate_rules():
    clock = [0.0]
    gate = TrustGate(lambda: clock[0])
    review = gate.review("i", "print")
    with pytest.raises(TrustRequired):
        gate.confirm(review, "print", "yes")     # exactly True
    with pytest.raises(TrustRequired):
        gate.confirm(review, "print", True)      # a failed confirm spends the review
    token = gate.confirm(gate.review("i", "print"), "print", True)
    with pytest.raises(TrustRequired):
        gate.consume(token, "other", "print")
    with pytest.raises(TrustRequired):
        gate.consume(token, "i", "print")        # spent by the refused try
    token = gate.confirm(gate.review("i", "print"), "print", True)
    clock[0] += TTL + 1
    with pytest.raises(TrustRequired):
        gate.consume(token, "i", "print")
    with pytest.raises(TrustRequired):
        gate.confirm(gate.review("i", "print"), "other", True)
    token = gate.confirm(gate.review("i", "print"), "print", True)
    gate.consume(token, "i", "print")
    with pytest.raises(TrustRequired):
        gate.consume(token, "i", "print")


def test_fingerprint_covers_every_shown_field():
    row = {"id": "a", "version": "1", "sha256": "s", "signature": "unsigned", "source": "local"}
    base = fingerprint([row], fx.A, fx.MIX, "1.99.1")
    assert base != fingerprint([{**row, "sha256": "t"}], fx.A, fx.MIX, "1.99.1")
    assert base != fingerprint([{**row, "signature": "minisign"}], fx.A, fx.MIX, "1.99.1")
    assert base != fingerprint([{**row, "version": "2"}], fx.A, fx.MIX, "1.99.1")
    assert base != fingerprint([row], fx.B, fx.MIX, "1.99.1") and base != fingerprint([row], fx.A, fx.A, "1.99.1") and base != fingerprint([row], fx.A, fx.MIX, "1.99.2")


# --- the gate through the bridge ---
def test_bridge_cannot_build_without_a_token(hz):
    iid = make(hz)
    add_mod(hz, iid)
    for token in ("", "guess", "x" * 64, None, 5, {"token": 1}):
        reply = hz.api.horizon_native_build(iid, token)
        assert not reply["ok"]
    assert not layout(hz).log.exists() and not layout(hz).versions.exists()


def test_a_review_id_is_not_a_token(hz):
    iid = make(hz)
    add_mod(hz, iid)
    review = hz.api.horizon_native_review(iid)["data"]
    assert hz.api.horizon_native_build(iid, review["review_id"])["error"]["code"] == "trust_required"
    assert "token" not in review


def test_confirm_needs_the_shown_fingerprint_and_a_real_yes(hz):
    iid = make(hz)
    add_mod(hz, iid)
    for accepted, shown in ((False, None), ("true", None), (1, None), (None, None), (True, "0" * 64)):
        review = hz.api.horizon_native_review(iid)["data"]
        assert not hz.api.horizon_native_confirm(review["review_id"], shown or review["fingerprint"], accepted)["ok"]


def test_a_token_is_single_use(hz):
    iid = make(hz)
    add_mod(hz, iid)
    token = token_for(hz, iid)
    assert wait(hz, hz.api.horizon_native_build(iid, token)["data"])["state"] == "done"
    assert hz.api.horizon_native_build(iid, token)["error"]["code"] == "trust_required"


def test_a_changed_mod_voids_the_token(hz):
    iid = make(hz)
    add_mod(hz, iid)
    token = token_for(hz, iid)
    add_mod(hz, iid, version="1.0.1")
    assert hz.api.horizon_native_build(iid, token)["error"]["code"] == "trust_required"


def test_a_new_mod_voids_the_token(hz):
    iid = make(hz)
    add_mod(hz, iid)
    token = token_for(hz, iid)
    add_mod(hz, iid, mod_id="hud")
    assert hz.api.horizon_native_build(iid, token)["error"]["code"] == "trust_required"


def test_a_token_is_for_one_instance(hz):
    one, two = make(hz, "A"), make(hz, "B")
    add_mod(hz, one)
    add_mod(hz, two)
    assert hz.api.horizon_native_build(two, token_for(hz, one))["error"]["code"] == "trust_required"


def test_a_forged_source_note_does_not_change_trust(hz):
    iid = make(hz)
    add_mod(hz, iid)
    folder = hz.game.instances.folder(iid)
    (folder / ".vortex/horizon-sources.json").write_text(json.dumps({"horizon-native-mods/zoom.hnmod": {"source": "registry"}}))
    data = hz.api.horizon_native_review(iid)["data"]
    assert data["mods"][0]["signature"] == "unsigned" and data["mods"][0]["source"] == "unverified" and data["warning"]


def test_review_says_the_sentence(hz):
    iid = make(hz)
    add_mod(hz, iid)
    data = hz.api.horizon_native_review(iid)["data"]
    assert data["sentence"] == "This compiles and runs code from these mods on your computer."
    assert {"id", "version", "sha256", "signature", "source"} <= set(data["mods"][0])


def test_no_bridge_method_can_set_trust(hz):
    names = [n for n in dir(hz.api) if "trust" in n.lower()]
    assert names == []


def test_never_as_admin(hz):
    iid = make(hz)
    add_mod(hz, iid)
    hz.native.admin = lambda: True
    reply = hz.api.horizon_native_build(iid, token_for(hz, iid))
    assert reply["error"]["code"] == "build_refused" and "administrator" in reply["error"]["message"]


def test_missing_prerequisites_stop_the_build_with_the_command(hz):
    iid = make(hz)
    add_mod(hz, iid)
    hz.native.toolchains.prerequisites = lambda probe=None: {"missing": ["pkg-config"], "command": "sudo apt install x", "message": "Run: sudo apt install x"}
    reply = hz.api.horizon_native_build(iid, token_for(hz, iid))
    assert reply["error"]["code"] == "build_refused" and "sudo apt" in reply["error"]["message"]
    assert not (layout(hz).root / "tools.log").exists()    # told, never run
