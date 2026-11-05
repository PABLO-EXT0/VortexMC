"""Motion system behavior in headless Chromium (mock backend). Skipped when Playwright or Chromium is missing."""
import pytest

from vortexmc.core.paths import ui_dir

UI = ui_dir()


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
    from vortexmc.core.uiserver import UIServer
    server = UIServer(UI)
    url = server.start()
    yield url
    server.stop()


@pytest.fixture
def app(browser, base):
    page = browser.new_page(bypass_csp=True, viewport={"width": 1100, "height": 900})
    problems = []
    page.on("console", lambda m: problems.append(m.text) if m.type == "error" else None)
    page.on("pageerror", lambda e: problems.append(str(e)))
    page.goto(f"{base}/?mock=1#/instances")
    page.wait_for_selector(".page")
    page.wait_for_timeout(500)
    yield page, problems
    page.close()


RECORD = """() => {
  window.__rec = [];
  const v = document.getElementById('view');
  new MutationObserver((ms) => { for (const m of ms) for (const n of m.addedNodes) __rec.push(n.className); }).observe(v, { childList: true });
}"""
MAKE = "window.pywebview.api.create_instance({ name: 'A', mc_version: '1.21', memory_mb: 2048, loader: '', loader_version: '' })"


def go(page, hash_, wait=700):
    page.evaluate("__rec.length = 0")
    page.evaluate(f"location.hash = '{hash_}'")
    page.wait_for_timeout(wait)
    return page.evaluate("__rec")


def test_pages_enter_with_direction_and_fast_loads_show_no_skeleton(app):
    page, problems = app
    page.evaluate(MAKE)
    page.evaluate("location.hash = '#/'")
    page.wait_for_timeout(500)
    page.evaluate("location.hash = '#/instances'")
    page.wait_for_timeout(500)
    page.evaluate(RECORD)
    page.click(".instance-link")
    page.wait_for_timeout(700)
    assert page.evaluate("__rec") == ["page page-enter is-forward"], "a child page slides in"
    page.evaluate("__rec.length = 0")
    page.evaluate("history.back()")
    page.wait_for_timeout(700)
    assert page.evaluate("__rec") == ["page page-enter is-back"], "going back slides the other way"
    assert go(page, "#/discover") == ["page page-enter"], "siblings rise in, and a fast load never shows a skeleton"
    assert page.evaluate("document.querySelectorAll('#view > *').length") == 1
    assert page.evaluate("!document.querySelector('.page-leave')")
    assert problems == []


def test_slow_pages_show_a_skeleton_then_the_page(app):
    page, problems = app
    page.evaluate(RECORD)
    page.evaluate("{ const f = window.pywebview.api.list_instances; window.pywebview.api.list_instances = async (...a) => { await new Promise((r) => setTimeout(r, 700)); return f(...a); }; }")
    assert go(page, "#/", 100) == []
    page.evaluate("location.hash = '#/instances'")
    page.wait_for_timeout(1600)
    seen = page.evaluate("__rec")
    assert seen[-2:] == ["page page-sk", "page page-enter"] or seen[-3:-1] == ["page page-sk", "page page-enter"], seen
    assert page.evaluate("document.querySelectorAll('#view > *').length") == 1
    assert problems == []


def test_a_newer_navigation_cancels_the_one_in_flight(app):
    page, problems = app
    page.evaluate(RECORD)
    page.evaluate("{ const f = window.pywebview.api.list_instances; window.pywebview.api.list_instances = async (...a) => { await new Promise((r) => setTimeout(r, 500)); return f(...a); }; }")
    page.evaluate("location.hash = '#/'")
    page.wait_for_timeout(150)
    page.evaluate("location.hash = '#/accounts'")
    page.wait_for_timeout(1500)
    assert page.evaluate("document.querySelectorAll('#view > *').length") == 1
    assert page.evaluate("document.getElementById('page-title').textContent") == "Accounts"
    assert page.evaluate("document.getElementById('view').getAttribute('aria-busy')") is None
    assert page.evaluate("!document.querySelector('#view .page-leave')")
    assert problems == []


GAL = "#/design?tab=motion"


def test_flip_moves_items_from_where_they_were_and_ends_clean(app):
    page, problems = app
    page.evaluate(f"location.hash = '{GAL}'")
    page.wait_for_selector(".gx-list")
    page.wait_for_timeout(400)
    ids = page.evaluate("""async () => {
      const { flip } = await import('./js/motion.js');
      const list = document.querySelector('.gx-list');
      const first = list.children[0];
      const seen = { before: first.getBoundingClientRect().top };
      flip(list, () => list.append(first));                       // first item goes to the end
      const a = first.getAnimations().find((x) => x.id === 'vx-flip');
      seen.animating = Boolean(a);
      seen.startOffset = first.getBoundingClientRect().top - list.lastElementChild.getBoundingClientRect().top;
      await a.finished;
      seen.after = first.getBoundingClientRect().top;
      seen.transform = getComputedStyle(first).transform;
      seen.order = [...list.children].map((c) => c.dataset.flip);
      return seen;
    }""")
    assert ids["animating"] and ids["order"][-1] == "1"
    assert ids["after"] > ids["before"] + 20 and ids["transform"] == "none"
    assert problems == []


def test_remove_fades_then_closes_the_gap_and_add_enters(app):
    page, _ = app
    page.evaluate(f"location.hash = '{GAL}'")
    page.wait_for_selector(".gx-list")
    page.wait_for_timeout(400)
    out = page.evaluate("""async () => {
      const { removeItem, flip } = await import('./js/motion.js');
      const list = document.querySelector('.gx-list');
      const gone = list.children[1];
      const p = removeItem(list, gone);
      const leaving = gone.classList.contains('is-leaving');
      await p;
      const removed = !gone.isConnected;
      const li = document.createElement('li'); li.className = 'gx-item'; li.dataset.flip = 'new'; li.textContent = 'x';
      flip(list, () => list.append(li));
      return { leaving, removed, entering: li.classList.contains('is-entering'), count: list.children.length };
    }""")
    assert out == {"leaving": True, "removed": True, "entering": True, "count": 4}


def test_number_tween_lands_exactly_is_interruptible_and_quiet_for_screen_readers(app):
    page, _ = app
    page.evaluate(f"location.hash = '{GAL}'")
    page.wait_for_selector(".gx-block")
    page.wait_for_timeout(400)
    out = page.evaluate("""async () => {
      const { numberEl, setNumber, currentNumber } = await import('./js/motion.js');
      const el = numberEl(0, { format: (v) => `${Math.round(v)}%` });
      document.querySelector('#view').append(el);
      setNumber(el, 100);
      await new Promise((r) => setTimeout(r, 120));
      const mid = currentNumber(el);
      const srMid = el.querySelector('.sr-only').textContent;
      setNumber(el, 20);                                       // interrupt: continues from the current value
      const afterInterrupt = currentNumber(el);
      await new Promise((r) => setTimeout(r, 600));
      const result = { mid, srMid, afterInterrupt, end: currentNumber(el), shown: el.querySelector('.num-vis').textContent,
        sr: el.querySelector('.sr-only').textContent, hidden: el.querySelector('.num-vis').getAttribute('aria-hidden') };
      el.remove();
      return result;
    }""")
    assert 0 < out["mid"] < 100 and out["srMid"] == "0%", "digits move, the spoken value waits for the end"
    assert abs(out["afterInterrupt"] - out["mid"]) < 1, "an interrupted tween starts from where it was"
    assert out["end"] == 20 and out["shown"] == "20%" and out["sr"] == "20%" and out["hidden"] == "true"


def test_reduced_motion_makes_every_effect_instant(app):
    page, problems = app
    page.evaluate(f"location.hash = '{GAL}'")
    page.wait_for_selector(".gx-list")
    page.evaluate("document.documentElement.dataset.motion = 'reduced'")
    page.wait_for_timeout(100)
    out = page.evaluate("""async () => {
      const m = await import('./js/motion.js');
      const t = m.tokens();
      const list = document.querySelector('.gx-list');
      const first = list.children[0];
      m.flip(list, () => list.append(first));
      const el = m.numberEl(0); document.body.append(el); m.setNumber(el, 50);
      const r = { off: t.off, d3: t.d3, flipAnimations: first.getAnimations().length, number: m.currentNumber(el) };
      el.remove();
      return r;
    }""")
    assert out == {"off": True, "d3": 0, "flipAnimations": 0, "number": 50}
    page.evaluate("document.documentElement.dataset.motion = 'full'")
    page.wait_for_timeout(100)
    assert page.evaluate("import('./js/motion.js').then((m) => m.tokens().d3)") == 220
    assert problems == []


def test_os_reduced_motion_is_read_by_scripts(browser, base):
    page = browser.new_page(bypass_csp=True, viewport={"width": 1100, "height": 900}, reduced_motion="reduce")
    page.goto(f"{base}/?mock=1#/instances")
    page.wait_for_selector(".page")
    assert page.evaluate("import('./js/motion.js').then((m) => m.tokens().off)") is True
    page.close()


def test_dialog_plays_its_exit_before_closing(app):
    page, problems = app
    page.evaluate(f"location.hash = '{GAL}'")
    page.wait_for_selector(".gx-block")
    out = page.evaluate("""async () => {
      const { openDialog } = await import('./js/components/dialog.js');
      const d = openDialog({ title: 'T', body: 'b', actions: [] });
      await new Promise((r) => setTimeout(r, 300));
      d.close();
      d.close();                                               // a second request is ignored
      const closing = d.el.classList.contains('is-closing');
      const stillOpen = d.el.open;
      await new Promise((r) => setTimeout(r, 500));
      return { closing, stillOpen, gone: !d.el.isConnected };
    }""")
    assert out == {"closing": True, "stillOpen": True, "gone": True}
    assert problems == []


def test_escape_also_goes_through_the_exit(app):
    page, _ = app
    page.evaluate(f"location.hash = '{GAL}'")
    page.wait_for_selector(".gx-block")
    page.evaluate("import('./js/components/dialog.js').then(({ openDialog }) => openDialog({ title: 'T', body: 'b', actions: [] }))")
    page.wait_for_selector("dialog[open]")
    page.wait_for_timeout(300)
    page.keyboard.press("Escape")
    page.wait_for_timeout(60)
    assert page.evaluate("document.querySelector('dialog')?.classList.contains('is-closing') ?? false")
    page.wait_for_timeout(500)
    assert page.evaluate("document.querySelectorAll('dialog').length") == 0


def test_toasts_stack_leave_and_the_rest_slide(app):
    page, problems = app
    out = page.evaluate("""async () => {
      const { toast } = await import('./js/components/toast.js');
      toast.info('one'); toast.info('two'); toast.info('three');
      await new Promise((r) => setTimeout(r, 400));
      const host = document.getElementById('toasts');
      const first = host.children[0];
      first.querySelector('button').click();
      const leaving = first.classList.contains('is-leaving');
      await new Promise((r) => setTimeout(r, 700));
      return { leaving, left: host.children.length, gone: !first.isConnected };
    }""")
    assert out == {"leaving": True, "left": 2, "gone": True}
    assert problems == []


def test_launch_button_morphs_through_its_states(app):
    page, problems = app
    page.evaluate(f"location.hash = '{GAL}'")
    page.wait_for_selector(".btn-play")
    seen = page.evaluate("""async () => {
      const { store } = await import('./js/store.js');
      const btn = document.querySelector('.btn-play');
      const set = async (state) => { store.set((s) => ({ games: { ...s.games, 'gx-launch': { instance_id: 'gx-launch', state } } })); await new Promise((r) => setTimeout(r, 80)); };
      const snap = () => ({ phase: btn.dataset.phase, label: btn.textContent, label_aria: btn.getAttribute('aria-label'), swapped: btn.classList.contains('is-swapped'), width: Math.round(btn.getBoundingClientRect().width) });
      const out = { idle: snap() };
      await set('preparing'); out.preparing = snap();
      out.bar = getComputedStyle(btn, '::after').animationName;
      await set('running'); out.running = snap();
      await set('crashed'); out.crashed = snap(); out.nudge = btn.classList.contains('nudge');
      await new Promise((r) => setTimeout(r, 500)); out.nudgeDone = !btn.classList.contains('nudge');
      return out;
    }""")
    assert (seen["idle"]["phase"], seen["idle"]["label"]) == ("idle", "Play")
    assert (seen["preparing"]["phase"], seen["preparing"]["label"]) == ("preparing", "Preparing") and seen["preparing"]["swapped"]
    assert seen["preparing"]["label_aria"].startswith("Cancel launch")
    assert seen["bar"] == "busy", "a bar runs along the bottom while preparing"
    assert (seen["running"]["phase"], seen["running"]["label"]) == ("running", "Stop")
    assert seen["crashed"]["phase"] == "idle" and seen["nudge"] and seen["nudgeDone"]
    widths = {seen[k]["width"] for k in ("idle", "preparing", "running")}
    assert len(widths) == 1, f"the button keeps one width through the launch flow: {widths}"
    assert problems == []


def test_loading_bar_on_the_launch_button_stops_when_motion_is_reduced(app):
    page, _ = app
    page.evaluate(f"location.hash = '{GAL}'")
    page.wait_for_selector(".btn-play")
    page.evaluate("import('./js/store.js').then(({ store }) => store.set((s) => ({ games: { ...s.games, 'gx-launch': { instance_id: 'gx-launch', state: 'preparing' } } })))")
    page.evaluate("document.documentElement.dataset.motion = 'reduced'")
    page.wait_for_timeout(100)
    assert page.evaluate("getComputedStyle(document.querySelector('.btn-play'), '::after').animationName") == "none"


def test_tasks_tray_updates_rows_in_place(app):
    page, problems = app
    out = page.evaluate("""async () => {
      const { store } = await import('./js/store.js');
      const now = Date.now() / 1000;
      const task = (progress, extra = {}) => ({ id: 't1', name: 'Downloading', state: 'running', progress, message: 'files', started: now, finished: null, cancellable: true, ...extra });
      store.set({ tasks: { t1: task(0.2) } });
      await new Promise((r) => setTimeout(r, 100));
      document.querySelector('#task-pill > button').click();
      const row = document.querySelector('.task-item');
      store.set({ tasks: { t1: task(0.8) } });
      await new Promise((r) => setTimeout(r, 700));
      const same = row === document.querySelector('.task-item');
      const pct = document.querySelector('.task-item .num-vis').textContent;
      const bar = document.querySelector('.task-item .progress > i').style.getPropertyValue('--p');
      store.set({ tasks: { t1: task(1, { state: 'done', finished: now }) } });
      await new Promise((r) => setTimeout(r, 100));
      const cancelHidden = document.querySelector('.task-item button').hidden;
      return { same, pct, bar, cancelHidden };
    }""")
    assert out == {"same": True, "pct": "80%", "bar": "0.8", "cancelHidden": True}
    assert problems == []


def test_motion_gallery_tab_renders_at_every_width_in_every_theme(browser, base):
    for theme in ("dark", "light", "amoled", "glass-dark", "glass-light", "high-contrast"):
        for width in (900, 1100, 1400):
            page = browser.new_page(bypass_csp=True, viewport={"width": width, "height": 900})
            problems = []
            page.on("pageerror", lambda e: problems.append(str(e)))
            page.goto(f"{base}/?mock=1&theme={theme}#/design?tab=motion")
            page.wait_for_selector(".gx-list")
            page.wait_for_timeout(300)
            assert page.evaluate("document.getElementById('view').scrollWidth <= document.getElementById('view').clientWidth"), (theme, width)
            assert problems == []
            page.close()
