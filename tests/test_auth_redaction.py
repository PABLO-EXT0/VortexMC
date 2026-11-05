"""M20: real-shaped tokens never survive redaction, and leave no trace in what the app exposes or writes."""
import json
import logging

import pytest

from vortexmc.core.security import redact_text, register_secret, forget_secrets

# Same alphabet, length and structure as live tokens; made up here.
B64 = "AbCdEf0123456789+/" * 40
URL = "AbCdEf0123456789-_" * 40
MS_ACCESS = "EwBIBMl6BAAU" + B64[:900] + "=="
MS_REFRESH = "M.C544_BL2.0.U.-Ck" + URL[:300] + "!IkLYqVm*gZ9pQs$$"
OLD_REFRESH = "M.R3_BAY.-CVx" + URL[:200] + "*7zT!Yw$"
JWT = "eyJraWQiOiJhYzg0YSIsImFsZyI6IlJTMjU2In0.eyJ4dWlkIjoiMjUzNSIsImFnZyI6IkFkdWx0In0." + URL[:340]
JWE = "eyJlbmMiOiJBMTI4Q0JDLUhTMjU2IiwiYWxnIjoiUlNBLU9BRVAifQ." + URL[:340] + "." + URL[:22] + "." + URL[:600] + "." + URL[:43]
IDENTITY = f"XBL3.0 x=8120000000000000000;{JWE}"
DEVICE = "CAQABIQEAAABVrSpeuWamRam2jAF1XRQEoxpu" + URL[:300]
TOKENS = {"ms_access": MS_ACCESS, "ms_refresh": MS_REFRESH, "old_refresh": OLD_REFRESH, "jwt": JWT, "jwe": JWE,
          "identity": IDENTITY, "device": DEVICE}
SHAPES = ["{}", 'token {} done', '{{"access_token":"{}"}}', '{{"refresh_token": "{}"}}', "refresh_token={}&client_id=x", '"RpsTicket":"d={}"',
          "Authorization: Bearer {}", '{{"identityToken":"{}"}}', "device_code={}", "--accessToken {} --uuid x", "?code={}&state=1"]


@pytest.fixture(autouse=True)
def clean():
    forget_secrets()
    yield
    forget_secrets()


@pytest.mark.parametrize("name", TOKENS)
@pytest.mark.parametrize("shape", SHAPES)
def test_real_shaped_tokens_are_masked_without_being_registered(name, shape):
    token = TOKENS[name]
    out = redact_text(shape.format(token))
    assert token not in out
    assert token[-40:] not in out and token[:40] not in out, out[:200]


def test_a_hash_and_ordinary_text_are_left_alone():
    sha = "a" * 64
    line = f"sha256 {sha} of mods/sodium-0.6.jar Everything is fine, Ew! M.Night"
    assert redact_text(line) == line


def test_registered_values_are_masked_whatever_they_look_like():
    register_secret("plainopaquevalue")
    assert "plainopaquevalue" not in redact_text("x plainopaquevalue y")


def test_the_vault_registers_what_it_holds():
    from vortexmc.services.tokenvault import TokenVault
    TokenVault().put("a", {"refresh_token": "plainopaquerefresh", "token": "plainopaqueaccess"})
    out = redact_text("plainopaquerefresh and plainopaqueaccess")
    assert "plainopaque" not in out


def test_log_formatter_masks_tokens(tmp_path):
    from vortexmc.core.security import RedactingFormatter
    record = logging.LogRecord("x", logging.INFO, "f", 1, "body %s", (MS_REFRESH,), None)
    assert MS_REFRESH not in RedactingFormatter("%(message)s").format(record)


def test_an_unexpected_error_cannot_carry_a_token_to_the_page():
    from vortexmc.api_util import bridge

    @bridge
    def boom():
        raise RuntimeError(f"refresh_token={MS_REFRESH}")
    assert MS_REFRESH not in json.dumps(boom())


def test_forge_style_argument_lists_are_masked():
    assert MS_REFRESH not in redact_text(f"running args [--username, Bob, --accessToken, {MS_REFRESH}, --version, 1.20]")
    assert "plain-word" not in redact_text("[--accessToken, plain-word, --version, 1]")
