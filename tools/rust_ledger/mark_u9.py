"""U9 ledger rows (the 69 Python UI tests and the golden set): each is either ported (done, with the Rust test that carries it),
n/a with the reason (a harness or a webview-only check), or left `todo` because its subject is not built (reported, not hidden).
Run from the repo root: python tools/rust_ledger/mark_u9.py."""
import json
from pathlib import Path

L = Path(__file__).resolve().parents[2] / "docs" / "native-ui" / "ledger"
V = "cargo test -p vx-ui "
DONE = {
    "test_alive.py": (V + "motion::tests", "spring, easing, alive flags (Lite, reduced motion, pointer effects), sound settings: motion.rs"),
    "test_appearance.py": (V + "presets::tests ; " + V + "appearance::tests", "appearance values, saved themes and presets, the commit queue"),
    "test_backdrop_glass.py": (V + "glass::tests ; " + V + "colorcore::tests", "backdrop and glass: contrast floors equal the JS, textures, solid fallbacks"),
    "test_console_feed.py": (V + "u5::console", "bounded buffer, merge by seq, replay after a hole"),
    "test_content_browser.py": (V + "pages::discover ; " + V + "pages::install ; " + V + "kit::tasks", "Discover filters, target, install in place, versions, the Downloads panel"),
    "test_critlayout.py": (V + "layouts::tests ; " + V + "--test golden", "selecting the layout, its rail and header geometry, the chrome against the golden"),
    "test_leatherlayout.py": (V + "layouts::tests ; " + V + "--test golden", "selecting the layout, its bar and rail, the chrome against the golden"),
    "test_prismlayout.py": (V + "layouts::tests ; " + V + "--test golden", "selecting the layout and falling back from it, its toolbar and status line"),
    "test_xmcllayout.py": (V + "layouts::tests ; " + V + "--test golden", "selecting the layout, its system bar and icon rail"),
    "test_layouts.py": (V + "layouts::tests", "registry, validate, pick, layout_of"),
    "test_layout_fallback.py": (V + "layouts::tests", "an unknown layout falls back to VortexMC, keeping every other choice"),
    "test_layout_theme_matrix.py": (V + "--test u9", "five layouts x six themes x every page x en and the pseudo-locale, compared with every golden"),
    "test_design.py": (V + "u7::design ; " + V + "tokens::tests ; " + V + "audit::tests", "tokens, contrast in every theme, the design page"),
    "test_elyby_browser.py": (V + "--test u4", "the Ely.by dialog, account rows, the skin page (fakeely)"),
    "test_login_browser.py": (V + "--test u4", "the Microsoft device-code dialog (fakemsa)"),
    "test_glass.py": (V + "colorcore::tests ; " + V + "glass::tests", "glass themes: config values, contrast of the real tokens, solid fallbacks"),
    "test_hero_logic.py": (V + "splash::tests ; " + V + "startup::tests ; " + V + "autotint::tests ; " + V + "pages::home", "splash timing, hero preferences, accent extraction, quick play rules"),
    "test_hero_browser.py": (V + "pages::home ; " + V + "--test u4", "hero layout, Lite, settings toggles, splash and launch steps; the model is the native skin viewer (U4)"),
    "test_home_browser.py": (V + "pages::home ; " + V + "pages::wizard ; " + V + "--test u4", "Home, the first-run wizard, the notification bell"),
    "test_home_browser_p5.py": (V + "pages::home ; " + V + "--test u4", "the centered hero, tracking, custom skin, launch morph, responsive Home"),
    "test_horizon_channels.py": (V + "pages::hz::channel", "channels per instance, update, auto-update, convert (the backend half is vx-shell's horizon_channels test)"),
    "test_horizon_native_build.py": (V + "pages::hz::prepare", "mismatch, build, failure, cancel, the try-anyway buttons"),
    "test_horizon_native_profiles.py": (V + "pages::hz::prepare", "profiles and trying mods made for another commit"),
    "test_horizon_native_trust.py": (V + "pages::hz::trust ; " + V + "pages::hz::prepare", "no path starts a build without a fresh yes from the dialog"),
    "test_horizon_ui_browser.py": (V + "pages::hz ; " + V + "--test u8", "Mods sections, sets, updates, registry browser, hostile text shown as text"),
    "test_i18n.py": (V + "i18n::tests", "every key exists, plurals, fallbacks, pseudo-locale; each phase's key test"),
    "test_icons_render.py": (V + "icons::tests", "every icon named by a card or tile exists in the sprite"),
    "test_import_browser.py": (V + "pages::import", "the import wizard"),
    "test_instance_icons.py": (V + "kit::instance_icon", "built-in key or one uploaded picture"),
    "test_instances_browser.py": (V + "--test u5_pages ; " + V + "u5::instances", "the Instances page and the instance page's tabs"),
    "test_js_store.py": (V + "store::tests", "the store"),
    "test_media_browser.py": (V + "u5::worlds ; " + V + "u5::backups ; " + V + "u5::servers ; " + V + "u5::screenshots", "worlds and backups, screenshot viewer, server list"),
    "test_menu_in_dialog_browser.py": (V + "kit::menu", "a menu opened inside a dialog; the native pick overlay is drawn above it"),
    "test_motion.py": (V + "motion::tests", "tokens, easings, springs, keyframes parsed from the CSS"),
    "test_motion_browser.py": (V + "motion::tests ; " + V + "--test live", "reduced motion and Lite zero every duration; live switching"),
    "test_old_settings_render.py": (V + "--test u7_pages ; " + V + "presets::tests", "old saved settings and retired keys load and paint"),
    "test_packs_browser.py": (V + "pages::packs", "tabs, order by keyboard and buttons, banners, presets"),
    "test_palette.py": (V + "kit::palette ; " + V + "kit::matching", "command palette matching and items"),
    "test_release_notes_feed.py": (V + "whatsnew::tests ; " + V + "pages::home", "the Home changelog notes"),
    "test_security_browser.py": (V + "u7::security", "the Security centre; the CSP check has no native counterpart (no page, no script engine)"),
    "test_settings_rethink.py": (V + "u7::sections ; " + V + "u7::settings ; " + V + "--test u7_pages", "grouped, searchable settings with live preview"),
    "test_shell_browser.py": (V + "--test golden ; " + V + "--test live ; " + V + "--test u9", "the app shell: chrome, layouts, themes, glass, nav clicks"),
    "test_soft_model.py": (V + "skin_viewer", "the CPU-drawn player model"),
    "test_system_browser.py": (V + "u7::sections ; " + V + "pages::accounts ; " + V + "pages::trash ; " + V + "pages::hz::gate", "Settings subpages and search, Accounts, the Horizon gate, Trash"),
    "test_task_pill.py": (V + "kit::tasks", "the Downloads pill"),
    "test_theme_browser.py": (V + "--test live ; " + V + "presets::tests ; " + V + "theme_editor", "first paint, the switcher, the editor, the guard, bindings, the crossfade"),
    "test_theme_system.py": (V + "presets::tests ; " + V + "audit::tests ; " + V + "colorcore::tests", "migration, saved themes and presets, file validation, tint and the contrast guard"),
    "test_trust_features.py": (V + "u5::repair ; " + V + "pages::import ; " + V + "pages::modpacks", "safe mode, provenance, file verification, importing an instance zip"),
    "test_ui_browser.py": (V + "--test u9", "the real UI loads on every layout and theme without errors"),
    "test_whatsnew_in_step.py": (V + "whatsnew::tests", "the changelog's newest entry is the running version"),
    "test_world_transfer.py": (V + "pages::transfer", "copy and move, verification"),
    "a11y": (V + "--test u9", "")
}
DONE["test_a11y_browser.py"] = (V + "--test u9 ; " + V + "overlay::tests", "a role and a name on every clickable element (static lint, zero findings), the Tab-wrap, toast and live-region state machines")
DONE["golden-set"] = (V + "--test golden ; " + V + "--test u9", "the chrome of every layout x theme x page against docs/native-ui/golden, region by region")
NA = {
    "conftest.py": "pytest fixtures of the webview harness (a fake HTTPS server for the browser); the native tests use pages::port::testkit's scripted Api/Tasks/Ui",
    "nativefx_api.py": "the Python test fixture around a fake toolchain; the backend half is crates/vx-shell/tests/horizon_native_*.rs (backend frozen)",
    "rustbackend.py": "starts the Rust backend with the dev HTTP bridge for browser tests; the native UI calls the backend in process",
    "test_rust_backend_smoke.py": "boots the webview UI against the Rust backend; the native window boot is covered by cargo test -p vx-ui (core, shell) and cargo xtask uiram",
    "perf_budget.py": "a manual webview timing budget; the native budgets are cargo xtask uiram (idle Home RSS) and the --test u9 soak",
    "perf_hero.py": "a manual measurement of the WebGL hero; the native skin viewer renders only while visible (U4)",
    "test_background_cache.py": "preboot.js keeps the last decoded pictures to swap in one step; the native shell decodes a picture once into small pixels (glass::render) and a returning picture is a short file read",
    "test_imports.py": "checks that every Python module imports; nothing to port",
    "test_packaging.py": "the Python release tool and updater; the release path is unchanged and tested in the backend crates",
    "test_ui_bundle.py": "the webview bundle matches its sources; there is no bundle in the native UI",
    "test_ui_wiring.py": "static checks of JS wiring; replaced by the ledger gates (every bridge call has a row with a test that exists: --test u9)",
}
TODO = {
    "test_alive_browser.py": "pointer effects (tilt, magnetic pull) are not ported (ledger motion/js/pointer); Lite, reduced motion and sound settings are covered by test_alive.py's row",
    "test_critlayout_pages.py": "the layout page bodies are not built (ledger layout/critlayout/*: Decisions.md 8)",
    "test_prismlayout_pages.py": "the layout page bodies are not built (ledger layout/prismlayout/*)",
    "test_prismlayout_windows.py": "Prism's instance window and New Instance dialog are not built (ledger layout/prismlayout/*)",
    "test_xmcllayout_pages.py": "the layout page bodies are not built (ledger layout/xmcllayout/*)",
}
rows = json.loads((L / "test.json").read_text(encoding="utf-8"))
n = {"done": 0, "n/a": 0, "todo": 0}
for r in rows:
    name = r["source"].rsplit("/", 1)[-1] if r["id"] != "test/golden-set" else "golden-set"
    if name in DONE:
        t, note = DONE[name]
        r.update(status="done", rust_path="crates/vx-ui/tests/u9.rs", test=t, notes=note)
        n["done"] += 1
    elif name in NA:
        r.update(status="n/a", notes="N/A: " + NA[name])
        n["n/a"] += 1
    elif name in TODO:
        r.update(status="todo", notes="not testable yet: " + TODO[name])
        n["todo"] += 1
    else:
        raise SystemExit(f"unmapped test row {r['id']}")
(L / "test.json").write_text(json.dumps(rows, indent=1, ensure_ascii=False) + "\n", encoding="utf-8")
print(n)
