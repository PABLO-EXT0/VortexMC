# usage: python3 uishot_web.py UI_DIR OUT_DIR W H LAYOUT TAG route...   (the webview UI on its mock backend, in headless Chromium)
import functools, http.server, os, sys, threading
from playwright.sync_api import sync_playwright

ui, out, w, h, layout, tag, *routes = sys.argv[1:]
class Quiet(http.server.SimpleHTTPRequestHandler):
    def log_message(self, *a): pass
H = functools.partial(Quiet, directory=ui)
srv = http.server.ThreadingHTTPServer(("127.0.0.1", 0), H)
threading.Thread(target=srv.serve_forever, daemon=True).start()
with sync_playwright() as p:
    b = p.chromium.launch()
    pg = b.new_page(viewport={"width": int(w), "height": int(h)})
    theme = f"&theme={os.environ['UISHOT_THEME']}" if os.environ.get("UISHOT_THEME") else ""
    for nr in routes:
        name, r = nr.split("=", 1)
        extra = f"&firstrun=1&step={name.split('-', 1)[1]}" if name.startswith("onboarding-") else ""
        pg.goto(f"http://127.0.0.1:{srv.server_port}/index.html?mock=1&seed=many&layout={layout}&splash=0{extra}{theme}#{r}")
        pg.wait_for_timeout(2500)
        pg.screenshot(path=os.path.join(out, f"{name}-{tag}.png"))
    b.close()
