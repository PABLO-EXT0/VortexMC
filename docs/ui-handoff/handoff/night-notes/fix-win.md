# Fix list: win (night-win worktree, HEAD eb031cfd)

Scope: frame_win.rs, frame_linux.rs, frame.rs, build.rs, Cargo.toml, packaging/windows/vortexmc.manifest, ui/frame/*.slint. Read-only audit. Nothing edited.
Mockup pixels sampled from /mnt/storage/VortexMC/VortexMC-UI-Final/{Windows,Linux}/08-Home-Close-hover.png (1920x1080).

## A. Compile errors (fix first)

1. crates/vx-ui-slint/ui/frame/caption-linux.slint L11, L31, L51: `y: (parent.height - height) / 2;` on TouchArea children of `HorizontalLayout`. Slint 1.19 rejects this: "The property 'y' cannot be set for elements placed in this layout" (see i-slint-compiler tests/syntax/layout/position_in_box_layout.slint). Fix: delete the three `y:` lines and add `cross-axis-self-alignment: center;` to each of the three TouchArea elements.

2. crates/vx-shell/src/frame_win.rs L119 and crates/vx-shell/src/frame_linux.rs L45: `window.hide();` discards `Result<(), PlatformError>` (must_use). Warning becomes an error under CI `clippy -- -D warnings` (build.yml L120). Fix: `let _ = window.hide();`.

3. Cargo.lock (worktree root): has no `embed-resource` entry (grep for `name = "embed-resource"` is empty) although crates/vx-shell/Cargo.toml L61 declares `embed-resource = "3.0.12"` under `[target.'cfg(windows)'.build-dependencies]`. CI runs `--locked` (build.yml L120, L126), so the job fails at lock check. Fix: regenerate the lock so it adds embed-resource 3.0.12 and its transitive deps (registry copy exists at ~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/embed-resource-3.0.12). This needs a cargo run that the rules forbid here; the manager must do it or CI must do it without --locked for this commit.

4. (verify only, low risk) packaging/windows/vortexmc.manifest is embedded as RT_MANIFEST via `1 24 "..."` in build.rs L18. embed-resource 3.0.12 `compile(path, NONE)` signature matches the call at build.rs L23 and `manifest_optional()` returns `Result<(), CompilationResult>` (src/lib.rs L341). Check that CompilationResult derives Debug, since `.unwrap()` needs it. The grep was not run; if it does not derive Debug, use `.manifest_optional().ok();` or `let _ =`.

## B. Behaviour and correctness

5. frame_win.rs L37-47, L102-112 (no sync path): maximised state set by the OS (Win+Up, Aero Snap to top, double-click on the native frame) never reaches `apply_frame_style`. WS_THICKFRAME and the DWM corner preference stay in the restored state, so a maximised window keeps rounded corners and the resize border, which the brief forbids. Fix: add `pub fn sync_state(window: &Window)` to frame_win.rs (`apply_frame_style(hwnd, native.is_maximized())`) and to frame.rs and frame_linux.rs (no-op), and call it from the shell on every winit Resized event (via `WinitWindowAccessor` `on_winit_window_event` or from the Slint `maximized` change). Integration step 2 in NIGHT-REPORT-1 must include this call.

6. frame_win.rs L34 and L36: `apply_frame_style` sets THICKFRAME only on restore. In setup(), `native.is_maximized()` is read before the window is shown on Wayland/first show, so the value can be stale. Low risk. Fix: call sync_state again after show (covered by item 5).

7. frame.rs L1-100 and both platform files: `frame` is not declared in crates/vx-shell/src/lib.rs, so none of the `#[cfg(test)]` tests (frame.rs L36-63, frame_win.rs L122-137, frame_linux.rs L48-63) compile or run. This is a documented integration blocker (lib.rs is owned by another run). Record it in NIGHT-REPORT.md; do not add `pub mod frame;` here.

## C. Caption buttons vs mockup (Windows)

8. caption-windows.slint L61: close hover fill is `#E81123`. The mockup pixel at (1900,20) is `#C42B1C`, and NIGHT-REPORT-1 already chose `#C42B1C`. Fix: `quit.has-hover ? #C42B1C : transparent`.

9. caption-windows.slint L22 (inside `min`): the minimise glyph reads `quit.has-hover ? #FFFFFF : #F4F5F7`. Hovering close turns the minimise glyph white. Fix: `stroke: #F4F5F7;`.

10. caption-windows.slint L10, L32, L54: widths are 48px, 48px, 68px. Mockup: close red block spans x 1853..1919 (67 px); glyph centres at x 1751, 1819, 1886 give a 67-68 px pitch. Fix: width 67px for min, max and close (or 68px if the header width rounds that way).

11. caption-windows.slint glyph boxes L20, L42, L64 are 16px; mockup glyph strokes measure about 13-14 px wide. Fix: use a 14px glyph box and keep stroke 2px. Low priority.

12. Snap Layouts (brief item 4): no judgment is written in NIGHT-REPORT-1.md. Answer for the report: a Slint TouchArea cannot answer WM_NCHITTEST, so the Win11 flyout needs HTMAXBUTTON from a window subclass (comctl32 SetWindowSubclass, enabled by the v6 manifest; needs the windows-sys Win32_UI_Shell and Win32_Foundation features, which are not in Cargo.toml L48). Either implement it in a later pass or record it as not done. Aero Snap by drag works through drag_window (frame_win.rs L90-94).

## D. Caption buttons vs mockup (Linux)

13. caption-linux.slint L8, L16, L36, L56: header height 86 OK; circles are 40px (L11, L31, L51 widths and heights). Mockup circles are about 38px (red close spans x 1856..1892, y 24..61). Fix: 38px diameter, `border-radius: 19px`, glyph box unchanged.

14. caption-linux.slint L7: `spacing: 8px` gives a 48px pitch. Mockup centres are 57.5px apart (1759, 1816.5, 1874). Fix: `spacing: 19.5px;` and add `padding-right: 27px;` (close circle ends at x 1892, so 1920-1893 = 27px).

15. caption-linux.slint L56: close hover `#E81123`. Mockup red is `#D34446` (sampled at 1874,38). Fix: `quit.has-hover ? #D34446 : #222833`.

16. caption-linux.slint L16, L36, L56: resting circle `#222833`. Mockup resting circle sampled as `#323534` at (1760,30). Fix: resting `#323534`; hover for min and max: keep `#38404C` (verify against mockup with a second sample at a non-edge pixel).

## E. Other checks

17. Keyboard focus: FocusScope is inside each TouchArea with focus-on-click false (all three files). Slint 1.19 builtins confirm `has-focus` and `focus-on-click` exist. Tab order reaching these scopes is not verified. Runtime check needed.

18. Tooltip: `Tooltip` is a built-in element (builtin_elements.rs, lower_tooltips.rs). It is valid as a direct child of TouchArea. It is not valid inside a layout, Path or TabWidget (tooltip_in_layout.slint, tooltip_in_tabwidget_and_path.slint). The current placement is valid.

19. Size caps: frame files are 16, 70, 76 and 100-137 lines (fine). vx-shell src/*.rs totals 3959 lines (under 4000). Including tests the crate is 7806 lines. Outside this scope, crates/vx-shell/tests/home_api.rs is 842 lines, over the 800 cap. Not in win-2 scope; reported for the manager only.

20. Unused `#[cfg]` gaps: frame.rs L3-13 and L32-34 are unconditional, so non-Unix, non-Windows builds get dead-code warnings. No current target hits this.

## F. Ranking

Most serious: (1) item 1 compile error in caption-linux.slint; (3) Cargo.lock missing embed-resource, which fails CI --locked; (5) maximised state not synced for OS-driven maximise, which breaks the brief's no-rounding rule.

Counts: compile 4 (1, 2, 3, 4-verify), missing 3 (5, 7, 12), layout 7 (10, 11, 13, 14, 16 plus colours 8, 15), size 1 (19, out of scope), other 5.

CONFIDENCE: high for items 1, 2, 3, 8, 9, 10, 13-16 (read directly from source and mockup pixels). Medium for item 5 (behaviour depends on winit event flow). Not verified by compiler: items 1 and 2 are from the Slint 1.19 compiler test expectations and the Rust must_use rule, not from a build.
