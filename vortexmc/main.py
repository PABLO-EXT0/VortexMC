"""Entry point: build the context, serve the UI, open the window."""
from __future__ import annotations

import argparse
import json
import logging
import os
import sys
from pathlib import Path
from urllib.parse import urlencode

from . import APP_NAME, __version__
from .api import Api
from .core.config import DEFAULTS
from .core.context import AppContext
from .core.paths import ui_dir
from .core.uiserver import UIServer
from .services.window_state import WindowState, placement

log = logging.getLogger("vortexmc")

# Window background before the page paints (avoids a white flash). Keep in sync with theme CSS.
WINDOW_BG = {"dark": "#0e1016", "light": "#f5f6fa", "amoled": "#000000",
             "glass-dark": "#0a0d15", "glass-light": "#e8ecf6", "high-contrast": "#000000"}
MIN_SIZE = (900, 600)


def boot_query(ui: dict, splash: bool = True) -> str:
    """Appearance passed in the URL so the first paint is already themed (read by preboot.js)."""
    ui = {**DEFAULTS["ui"], **ui}
    query = {key: ui[key] for key in ("theme", "accent", "nav", "density", "radius", "font",
                                      "bg_blur", "bg_dim")}
    query["motion"] = "reduced" if ui["reduced_motion"] else "full"
    query["glass"] = ui["glass_intensity"]
    query["transparency"] = "reduced" if ui["reduced_transparency"] else "full"
    query["lite"] = "1" if ui["lite"] else "0"
    # The splash is for plain starts: not for Lite, not when the player turned it off, not for CLI/deep-link starts.
    query["splash"] = "1" if splash and ui["splash"] and not ui["lite"] else "0"
    if ui["bg_image"]:
        query["bg_image"] = ui["bg_image"]
    if ui["colors"]:
        query["colors"] = json.dumps(ui["colors"], separators=(",", ":"))
    return urlencode(query)


def window_bg(ui: dict) -> str:
    return ui["colors"].get("bg") or WINDOW_BG[ui["theme"]]


def push_event(window, name: str, data) -> None:
    """Python -> JS. Called from any thread; failures (window closing/not ready) are dropped."""
    try:
        window.evaluate_js(f"window.__vx_emit&&window.__vx_emit({json.dumps(name)},{json.dumps(data)})")
    except Exception as e:
        log.debug("Dropped event %s: %s", name, e)


def _screens(webview) -> list:
    """Connected screens; none (the OS decides) if the backend cannot say."""
    try:
        found = webview.screens
        return list(found() if callable(found) else found)
    except Exception as e:
        log.debug("No screen list: %s", e)
        return []


def parse_args(argv: list[str] | None) -> argparse.Namespace:
    p = argparse.ArgumentParser(prog="vortexmc", description=f"{APP_NAME} {__version__}")
    p.add_argument("--debug", action="store_true", help="enable the webview inspector")
    p.add_argument("--home", metavar="PATH", help="data directory (default: per-OS location)")
    p.add_argument("--no-splash", action="store_true", help="skip the start-up splash screen")
    p.add_argument("link", nargs="?", help="a vortexmc:// link (reserved for deep links: for now it only skips the splash)")
    return p.parse_args(argv)


def main(argv: list[str] | None = None) -> int:
    args = parse_args(argv)
    if args.home:
        os.environ["VORTEXMC_HOME"] = args.home
    try:
        ctx = AppContext.create(Path(args.home) if args.home else None)
    except Exception as e:
        print(f"{APP_NAME} could not start: {e}", file=sys.stderr)
        return 1
    log.info("%s %s starting", APP_NAME, __version__)

    try:
        import webview  # imported late so tests and tooling never need a GUI backend
    except ImportError:
        log.error("pywebview is not installed")
        print("pywebview is not installed. Run: pip install -r requirements.txt", file=sys.stderr)
        return 1

    try:
        api = Api(ctx)
    except Exception as e:     # the log is the only place a windowed build can say why
        log.exception("Could not start the launcher services")
        print(f"{APP_NAME} could not start: {e}", file=sys.stderr)
        return 1
    server = UIServer(ui_dir(), media_dir=ctx.paths.backgrounds_dir, shots=api._game.screenshots.served)
    base = server.start()
    api._shots_token = server.token
    cfg = ctx.config.get()
    plain_start = not (args.no_splash or args.link)
    window = webview.create_window(
        APP_NAME, f"{base}/index.html?{boot_query(cfg['ui'], plain_start)}", js_api=api,
        min_size=MIN_SIZE, background_color=window_bg(cfg["ui"]), **placement(cfg["window"], _screens(webview), MIN_SIZE))
    WindowState(ctx.config).attach(window)
    api._window = window   # for the system file dialog (picking a modpack)
    api._app.start(window)
    unsubscribe = ctx.bus.subscribe(lambda name, data: push_event(window, name, data))
    try:
        webview.start(debug=args.debug)
    except Exception as e:    # no usable GUI backend, most often on a minimal Linux desktop
        log.exception("The window could not open")
        print(f"{APP_NAME} could not open its window: {e}", file=sys.stderr)
        return 1
    finally:
        unsubscribe()
        api._app.stop()
        server.stop()
        log.info("%s exited", APP_NAME)
    return 0
