# Windows frameless window work

## Completed

- Added `crates/vx-shell/src/frame.rs` as the shared API and the `frame_win.rs` and `frame_linux.rs` platform implementations. Both use Slint 1.19's `winit_030` accessor and winit 0.30.13 resize directions.
- Windows setup disables decorations, restores the native thick-frame and system window styles for DWM shadow and Aero Snap, and requests rounded DWM corners. Linux setup disables decorations. Both platforms provide native drag, resize, maximize, minimize, and hide operations.
- Added the 6 px resize edge/corner controls and separate Windows and Linux caption button components under `crates/vx-ui-slint/ui/frame/`.
- Added a direct Slint dependency at the pinned 1.19 series (required because Rust cannot import transitive dependencies) and the Windows `windows-sys` DWM and window-management features. Existing `build.rs` and shell/chrome sources were not changed.

## Integration steps for the shell

1. In `crates/vx-shell/src/lib.rs`, declare `pub mod frame;` (only after the current shell rewrite is ready to integrate this work).
2. After constructing the Slint `AppWindow`, call `vx_shell::frame::setup(&app_window.window())` on the UI/event-loop thread. Do this after the native window exists (normally after `show()` on Wayland), and call it again after fullscreen is exited if decorations were reset by the backend.
3. Connect the title-bar drag target to `frame::start_drag(&app_window.window())`. Keep that target clear of the caption buttons. Forward title-bar double-click to `frame::toggle_maximize(...)`.
4. Put `ResizeEdges` over the window's outer bounds and set `maximized` from the shell's current window state. In its `resize(edge)` callback, map `"north"`, `"south"`, `"east"`, `"west"`, `"north-east"`, `"north-west"`, `"south-east"`, and `"south-west"` to `frame::Edge::{North,South,East,West,NorthEast,NorthWest,SouthEast,SouthWest}`, then call `frame::start_resize(&app_window.window(), edge)`. Update `maximized` when the window state changes.
5. On Windows, place `CaptionWindows` at the far right of the 86 px header; wire its `minimize`, `maximize`, and `close` callbacks to `frame::minimize`, `frame::toggle_maximize`, and the shell's normal quit/close flow. Bind its `maximized` property. On Linux, use `CaptionLinux` and the same callbacks. Avoid a second caption control set in the old chrome.
6. Route the shell's existing minimize, maximize, and close actions through the matching frame API functions. `close` hides the Slint window; if the application has a quit-confirmation or shutdown flow, run that flow in the caption's close callback before invoking `frame::close`.

## Executable icon handoff

`crates/vx-shell/build.rs` already exists, so it was left intact. To embed the repository icon in the Windows executable, add `embed-resource` as a Windows build dependency and add this Windows-only portion to its existing `main()` (retain the current signature-generation code):

```rust
#[cfg(windows)]
fn embed_windows_icon() {
    let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let icon = manifest.join("../../packaging/icons/vortexmc.ico");
    let rc = std::env::temp_dir().join("vortexmc-icon.rc");
    std::fs::write(&rc, format!("IDI_ICON1 ICON \"{}\"", icon.display())).unwrap();
    embed_resource::compile(rc, embed_resource::NONE)
        .manifest_optional()
        .unwrap();
}
```

Call `embed_windows_icon()` from `main()` under `#[cfg(windows)]`. The `.rc` references the existing `packaging/icons/vortexmc.ico`. Confirm the chosen `embed-resource` release's API and build dependency version when applying this snippet; no version was added because the crate is not currently present in `Cargo.lock` and this worktree did not run Cargo resolution.

## Judgment calls

- Used an 8 px corner hit target overlapping the 6 px edges so diagonal resizing remains easy to acquire.
- Used the requested `#C42B1C` close hover colour (the scout checklist noted an older mockup estimate of `#E81123`; the task's explicit colour takes precedence).
- Kept OS close confirmation and application shutdown in the shell callback; the shared `close` helper only hides the Slint window.
- Requested `DWMWCP_ROUND`; Windows chooses the supported corner appearance and ignores the attribute on versions without that DWM option. The maximized frame remains controlled by Windows.
- Retained the WS_THICKFRAME, minimize, maximize, and system-menu styles after removing the caption, to retain Windows resizing, DWM shadow and system snap integration.

## Unfinished and risks

- The shell rewrite must declare the module and wire the API and new components as described above; existing `vx-shell` and chrome files were deliberately not edited in this task.
- Executable icon embedding awaits the `embed-resource` dependency and build-script integration described above.
- No Rust or Slint compilation was run, per the task constraints. The CARGO build/check/test/clippy commands are intentionally omitted; Windows runtime behavior, including the native snap flyout and DWM shadow with the preserved styles, still needs CI/runtime verification.
- `frame_linux.rs` is selected for all Unix targets, while `frame.rs` currently exposes the API only on Unix and Windows. Other target families need an additional implementation or cfg policy if they become supported.
