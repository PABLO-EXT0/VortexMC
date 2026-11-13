# ADR 0001: the shell is wry + tao + axum

Status: accepted (phase 2).

## Decision

`vx-shell` uses **tao** for the window and event loop, **wry** for the webview and **axum** (on the shared tokio
runtime) for the token-guarded localhost UI server. Not Tauri 2.

## Why not Tauri 2

Tauri brings its own asset protocol, IPC (`invoke`), capability files, CSP rewriting and a build pipeline. The UI must
stay byte-for-byte and talks only to `window.pywebview.api` and `window.__vx_emit`, served over `http://127.0.0.1`
with Python's exact headers. With Tauri we would switch most of that off again. wry and tao are what Tauri is built on,
so nothing is lost: same engines (WebKitGTK on Linux, WebView2 on Windows, WKWebView on macOS), the same as pywebview
uses, so CSS and JS behaviour does not move.

## How each requirement is met

| Requirement | How |
|---|---|
| Frameless mode + `.pywebview-drag-region` | `with_decorations(!ui.title_bar)`; the init script sends `{drag:true}` on a primary-button mousedown inside `.pywebview-drag-region` (not on buttons, links or inputs, not on double-click, which the title bar uses to maximize) and the loop calls `Window::drag_window()`. The page is never draggable as a whole (pywebview `easy_drag=False`). |
| Bridge | Init script defines `window.pywebview.api.<name>` for every registered method (`registered_methods()`), each returning a Promise of the `{ok,data}` envelope, then dispatches `pywebviewready`. Calls post `{id,method,args}` over wry IPC; each runs on a tokio blocking worker (never the UI thread) through `dispatch`, which applies Python's defaults and argument-count errors and turns panics into redacted `internal` errors. Replies return with `evaluate_script`. |
| Events | `EventBus` subscriber sends `window.__vx_emit&&window.__vx_emit(name, data)` (ASCII-only JSON, so always a safe literal) through the event-loop proxy; dropped when the loop is gone, like `push_event`. |
| Tray | Python's tray is Windows-only (`tray_win.supported()`); `WindowController` keeps the same `Tray` contract. The Windows tray is not built yet (it needs a Windows host to compile and test); `NullTray` everywhere until then. Tracked in the ledger (`platform/tray_win.*`). |
| Taskbar progress | Linux: the same `gdbus` Unity LauncherEntry call as Python (argument list tested against Python's). Windows/macOS: tao's `set_progress_bar` (ITaskbarList3 / dock tile). |
| Window state restore | `boot::placement` (same rules as `window_state.placement`, tested against Python) picks size/position from `available_monitors()` in logical pixels; `WindowState` saves debounced, ignoring maximized/minimized sizes. |
| Multi-monitor | the saved position is used only when 120x48 of the title bar is on a connected screen. |
| Min size 900x600 | `with_min_inner_size`. |
| First-paint colour | `boot::window_bg` (theme table or `colors.bg`) as wry's background colour, plus `boot_query` in the URL for preboot.js (both tested against Python). |
| WebKitGTK / WebView2 | wry builds with `build_gtk(window.default_vbox())` on Linux; plain `build` elsewhere. |

## Development HTTP bridge

`VORTEXMC_DEV_HTTP_BRIDGE=1` (environment only, never a setting or flag a player sees) makes the UI server inject an
HTTP flavour of the shim into `index.html`, so a plain browser (Playwright in phase 11, or a developer's browser) can
drive the real backend. Calls need this run's token (`X-VX-Token`) and a same-origin `Origin`, so another page cannot
reach it. `VORTEXMC_DEV_HEADLESS=1` additionally skips the window and prints the URL.

## Known differences

- `app_info.python` holds the Rust compiler version (the About page labels the row "Python"; changing the label is a
  UI change, deferred to after cutover).
- `report_startup`, onboarding, notifications and the data-folder picker live in phase 10.
