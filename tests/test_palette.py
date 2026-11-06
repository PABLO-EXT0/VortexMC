"""Command palette: matching (node) and behavior, settings sections and update states (headless Chromium, mock backend)."""
import json
import shutil
import subprocess

import pytest

from vortexmc.core.paths import ui_dir
from vortexmc.core.uiserver import UIServer

UI = ui_dir()
MATCH = (UI / "js" / "components" / "palette_match.js").as_uri()
HAS_NODE = shutil.which("node") is not None


def node(script: str):
    res = subprocess.run(["node", "--input-type=module", "-e", script], capture_output=True, text=True, timeout=60)
    assert res.returncode == 0, res.stderr
    return json.loads(res.stdout.strip().splitlines()[-1])


@pytest.mark.skipif(not HAS_NODE, reason="node not installed")
def test_matching_prefers_prefix_word_start_and_sequence():
    out = node(f"""import {{ score, rank }} from '{MATCH}';
const items = ['Settings','Instances','Open the data folder','Check for updates','Play Fish Base','Discover'].map((label) => ({{ label, group: 'x' }}));
console.log(JSON.stringify({{
  empty: rank(items, '').length,
  prefix: rank(items, 'set')[0].label,
  word: rank(items, 'data')[0].label,
  seq: rank(items, 'cfu')[0].label,
  none: rank(items, 'zzzz').length,
  accent: score('cafe', 'Café') > 0,
  case: score('SETTINGS', 'settings') === 1000,
  order: rank(items, 'in').map((x) => x.label),
  blank: score('', 'anything'),
}}));""")
    assert out["empty"] == 6 and out["prefix"] == "Settings" and out["word"] == "Open the data folder"
    assert out["seq"] == "Check for updates" and out["none"] == 0 and out["accent"] and out["case"]
    assert out["order"][0] == "Instances" and out["blank"] == 1


@pytest.mark.skipif(not HAS_NODE, reason="node not installed")
def test_matching_is_stable_and_limits_results():
    out = node(f"""import {{ rank }} from '{MATCH}';
const items = Array.from({{ length: 80 }}, (_, i) => ({{ label: 'Item ' + i, group: 'g' }}));
console.log(JSON.stringify({{ n: rank(items, 'item').length, first: rank(items, 'item')[0].label, last: rank(items, 'item', 3).map((x) => x.label) }}));""")
    assert out["n"] == 50 and out["first"] == "Item 0" and out["last"] == ["Item 0", "Item 1", "Item 2"]


playwright = pytest.importorskip("playwright.sync_api")


@pytest.fixture(scope="module")
def browser():
    with playwright.sync_playwright() as p:
        try:
            b = p.chromium.launch()
        except Exception as e:
            pytest.skip(f"chromium unavailable: {e}")
        yield b
        b.close()


@pytest.fixture(scope="module")
def base():
    server = UIServer(UI)
    url = server.start()
    yield url
    server.stop()


def page(browser, base, query="", width=1100):
    pg = browser.new_page(bypass_csp=True, viewport={"width": width, "height": 800})
    pg.problems = []
    pg.on("console", lambda m: pg.problems.append(m.text) if m.type == "error" else None)
    pg.on("pageerror", lambda e: pg.problems.append(str(e)))
    pg.goto(f"{base}/?mock=1&{query}")
    pg.wait_for_selector(".page", timeout=5000)
    pg.wait_for_timeout(200)
    return pg


def test_palette_opens_filters_navigates_and_closes(browser, base):
    pg = page(browser, base)
    pg.keyboard.press("Control+k")
    pg.wait_for_selector("dialog.palette[open] .palette-item")
    assert pg.evaluate("document.activeElement.getAttribute('role')") == "combobox"
    pg.keyboard.type("disc")
    first = pg.locator(".palette-item").first
    assert "Discover" in first.inner_text()
    assert pg.get_attribute(".palette-input", "aria-activedescendant") == "pal-0"
    pg.keyboard.press("ArrowDown")
    assert pg.get_attribute(".palette-item[aria-selected=true]", "id") != "pal-0" or pg.locator(".palette-item").count() == 1
    pg.keyboard.press("Control+a"); pg.keyboard.type("zzzzqq")
    assert pg.locator(".palette-empty").count() == 1 and pg.locator(".palette-item").count() == 0
    pg.keyboard.press("Enter")                              # nothing selected: nothing happens
    assert pg.locator("dialog.palette[open]").count() == 1
    pg.keyboard.press("Escape")
    pg.wait_for_selector("dialog.palette", state="detached")
    pg.keyboard.press("Control+k")
    pg.wait_for_selector("dialog.palette[open]")
    pg.keyboard.press("Control+k")                          # pressing it again keeps one palette
    assert pg.locator("dialog.palette").count() == 1
    pg.keyboard.type("accounts"); pg.keyboard.press("Enter")
    pg.wait_for_function("location.hash === '#/accounts'")
    assert pg.problems == []


def test_palette_lists_instances_and_actions_and_runs_them(browser, base):
    pg = page(browser, base)
    pg.evaluate("""window.pywebview.api.create_instance({ type: 'vanilla', mc_version: '1.12.2', name: 'Fish Base' })""")
    pg.keyboard.press("Control+k")
    pg.wait_for_selector(".palette-item")
    pg.keyboard.type("fish")
    pg.wait_for_function("document.querySelectorAll('.palette-item').length >= 2")
    labels = pg.locator(".palette-label").all_inner_texts()
    assert "Play Fish Base" in labels and "Open Fish Base" in labels
    pg.locator(".palette-item", has_text="Open Fish Base").click()
    pg.wait_for_function("location.hash.startsWith('#/instance?id=')")
    pg.wait_for_selector("dialog.palette", state="detached")
    pg.keyboard.press("Control+k")
    pg.wait_for_selector(".palette-item")
    pg.keyboard.type("light theme"); pg.keyboard.press("Enter")
    pg.wait_for_function("document.documentElement.dataset.theme === 'light'")
    assert pg.problems == []


def test_shortcut_help_and_settings_shortcut(browser, base):
    pg = page(browser, base)
    pg.keyboard.press("?")
    pg.wait_for_selector("dialog[open][aria-label='Keyboard shortcuts']")
    pg.keyboard.press("Escape")
    pg.wait_for_selector("dialog", state="detached")
    pg.keyboard.press("Control+,")
    pg.wait_for_function("location.hash === '#/settings'")
    pg.wait_for_selector(".set-nav")
    pg.click(".set-nav-item[data-section=launcher]")
    pg.wait_for_selector("[data-key='discord_rpc']")
    pg.focus("[data-key='discord_rpc']")                    # typing in a field never opens the help
    pg.keyboard.press("?")
    assert pg.locator("dialog[open]").count() == 0
    assert pg.problems == []


def test_palette_button_in_the_top_bar(browser, base):
    pg = page(browser, base, width=900)
    pg.click("#palette-button button")
    pg.wait_for_selector("dialog.palette[open]")
    box = pg.locator("dialog.palette").bounding_box()
    assert box["x"] >= 0 and box["x"] + box["width"] <= 900


def test_reduced_motion_closes_the_palette_instantly(browser, base):
    pg = page(browser, base)
    pg.emulate_media(reduced_motion="reduce")
    pg.keyboard.press("Control+k"); pg.wait_for_selector("dialog.palette[open]")
    pg.keyboard.press("Escape")
    pg.wait_for_selector("dialog.palette", state="detached", timeout=500)


@pytest.mark.parametrize("state,text", [("available", "VortexMC 0.2.0 is available"), ("current", "You are up to date"),
                                        ("error", "Could not check for updates"), ("unconfigured", "Updates are not set up")])
def test_update_states_are_all_designed(browser, base, state, text):
    pg = page(browser, base, f"update={state}")
    pg.goto(f"{base}/?mock=1&update={state}#/settings?section=updates")
    pg.wait_for_selector("#updates")
    pg.wait_for_function(f"document.querySelector('#updates').innerText.includes({json.dumps(text)})")
    body = pg.inner_text("#updates")
    assert "null" not in body and "undefined" not in body
    assert (pg.locator("#updates button", has_text="Check now").count() == 1) == (state != "unconfigured")
    assert pg.problems == []


def test_installing_asks_first_then_shows_the_outcome(browser, base):
    pg = page(browser, base)
    pg.goto(f"{base}/?mock=1#/settings?section=updates")
    pg.wait_for_selector("#updates .banner button")
    pg.click("#updates .banner button")
    pg.wait_for_selector("dialog[open]")
    assert "signed by the maintainer" in pg.inner_text("dialog[open]")
    pg.click("dialog[open] .btn:has-text('Cancel')")
    pg.wait_for_selector("dialog", state="detached")
    assert pg.locator("#updates", has_text="Installing the update").count() == 0       # cancelling did nothing
    pg.click("#updates .banner button")
    pg.click("dialog[open] .btn-primary")
    pg.wait_for_function("document.querySelector('#updates').innerText.includes('Installing the update')", timeout=6000)
    assert pg.problems == []


def test_launcher_switches_follow_what_this_system_can_do(browser, base):
    pg = page(browser, base, "discord=unconfigured")
    pg.goto(f"{base}/?mock=1&discord=unconfigured#/settings?section=launcher")
    pg.wait_for_selector("[data-key='discord_rpc']")
    assert pg.is_disabled("[data-key='discord_rpc']") and pg.is_disabled("[data-key='tray']") and pg.is_disabled("[data-key='close_to_tray']")
    assert "VORTEX_DISCORD_CLIENT_ID" in pg.inner_text("body")
    pg = page(browser, base, "tray=1")
    pg.goto(f"{base}/?mock=1&tray=1#/settings?section=launcher")
    pg.wait_for_selector("[data-key='tray']")
    assert pg.is_disabled("[data-key='close_to_tray']") and not pg.is_disabled("[data-key='tray']")
    pg.locator("[data-key='tray'] + .toggle-track").click()
    pg.wait_for_function("!document.querySelector(\"[data-key='close_to_tray']\").disabled")
    pg.locator("[data-key='discord_rpc'] + .toggle-track").click()
    pg.wait_for_function("document.querySelector('.integration-state').innerText.includes('Ready')")
    assert pg.problems == []


@pytest.mark.parametrize("width", (900, 1100, 1400))
def test_no_horizontal_overflow_on_settings(browser, base, width):
    pg = page(browser, base, width=width)
    pg.goto(f"{base}/?mock=1&tray=1#/settings?section=updates")
    pg.wait_for_selector("#updates .banner")
    assert pg.evaluate("document.documentElement.scrollWidth <= document.documentElement.clientWidth")
    assert pg.evaluate("document.querySelector('.view').scrollWidth <= document.querySelector('.view').clientWidth")
