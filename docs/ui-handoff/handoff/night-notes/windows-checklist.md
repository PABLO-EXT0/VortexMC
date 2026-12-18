# Windows checklist for the new UI (vx-ui-* / vx-shell)

Source read: `/mnt/storage/VortexMC/GITCLONE/VortexMC/.claude/worktrees/night-u0` (new UI foundation). Not diffed against `happy-kilby-9b9cae`; that branch's build.yml may differ.

## 1. What the Windows job produces today
- `.github/workflows/build.yml` L211-251, job `windows`: `windows-latest`, pagefile 16-24 GB (L220-225), `choco install innosetup` (L239-240), `cargo xtask package --native` (L241-244), uploads `dist/*-setup.exe` and `dist/*-portable.zip` as artifact `VortexMC-windows` (L245-251).
- Packaging (`crates/xtask/src/package.rs`): builds `vx-shell --bin vortexmc --no-default-features --features native` (L65-79). Copies exe, plus `assets/vortexmc.png` and `assets/vortexmc.ico` from `packaging/icons/` (L99-106). Pages, JS and CSS are not shipped (the UI is compiled in). Portable zip via `tar -a` (L134-137).
- Installer: `packaging/windows/vortexmc.iss`. Per-user install (L20), `SetupIconFile` = `packaging/icons/vortexmc.ico` (L25), shortcuts use `{app}\assets\vortexmc.ico` (L58-59). Files come from `dist\VortexMC\*` (L55). No font or wallpaper files are copied (fine only if they are compiled in).
- Windows `check` job (build.yml L71-77): `windows-core` runs clippy and tests for `-p vx-shell -p vx-core -p vx-game` only. vx-ui-slint is compiled through vx-shell's default `native` feature. Tests for vx-ui-* run on Linux only (L64-68).
- Windows job runs no screenshots. `ui-shots` is Linux/xvfb only (L353-383).

## 2. Windows-specific window code that exists
- `crates/vx-shell/Cargo.toml` L44-46: `[target.'cfg(windows)'] windows = { version = "0.62", features = ["Win32_System_Com","Win32_UI_Shell_Common","Win32_UI_WindowsAndMessaging"] }`. No `Win32_Graphics_Dwm`, no `Win32_UI_Input_KeyboardAndMouse`. No winit dependency and no windows-sys.
- `crates/vx-ui-slint/Cargo.toml` L13: slint with `backend-winit-wayland`, `backend-winit-x11`, `renderer-software`, `unstable-winit-030`. Winit is reached only through Slint.
- `crates/vx-ui-slint/src/shell.rs` L64-67: drag = `window.window().with_winit_window(|n| n.drag_window())`. Cross-platform, no Windows branch.
- `crates/vx-ui-slint/ui/chrome/header.slint` L25-26: middle TouchArea is the drag target (`moved` -> `drag-window`, `double-clicked` -> maximize). Window buttons L31-35.
- `crates/vx-shell/src/app.rs` L43-50: `#[cfg(windows)]` WinTray with `vortexmc.ico`; `NullTray` elsewhere.
- `crates/vx-shell/src/tray_win.rs` (whole file, `cfg(windows)` L13/16). `taskbar.rs` has a Windows window-taskbar backend (app.rs L32-33).
- `crates/vx-shell/src/dialogs.rs` L96-99: Windows picker = `dialogs_win.rs` (IFileDialog, COM, lines 1-160).
- `crates/vx-shell/src/discord_ipc.rs` L72-106, L197: Windows named pipe.
- Frameless helpers: none. There is no WM_NCHITTEST, no DwmSetWindowAttribute, no DWM corner code, no snap handling, no resize-edge hit test, no `drag_resize_window`, no `set_decorations` call. grep for these returned nothing in vx-shell or vx-ui-slint.

## 3. Missing for the new UI on Windows
1. **Frameless setup**: the window is not set to `decorations(false)` anywhere in the native code I read. Confirm where the Slint window is created (vx-ui-slint `src/lib.rs`, `shell.rs` L24-40). Without it, the custom bar sits under a native title bar.
2. **Resize borders**: `app.slint` and `header.slint` have no resize handles. Nothing calls `drag_resize_window(direction)`. Options: rely on native WS_THICKFRAME (needs a test on Windows), or add edge TouchAreas that call `drag_resize_window`.
3. **Snap**: `drag_window` (SC_MOVE/HTCAPTION path) should enable Aero Snap by itself. Snap Layouts flyout needs the maximise button to answer WM_NCHITTEST with HTMAXBUTTON. That is not possible from Slint TouchArea. Decide whether it is required.
4. **Rounded corners (Win11)**: DWMWA_WINDOW_CORNER_PREFERENCE needs `Win32_Graphics_Dwm` in vx-shell's windows features, or winit's `WindowAttributesExtWindows::with_corner_preference`. Neither is present. Win10 has no such option: square corners. Also decide the maximised state (no rounding).
5. **Shadow**: a frameless window on Windows has no shadow unless set (winit `with_undecorated_shadow` or DWM). Not present.
6. **Button look**: `header.slint` L32-35 uses 40 px squares inset 6/4 px, and only Linux gets a hover fill (`root.linux ? #2A303B`). Mockup 08-Home-Close-hover.png shows full-height buttons (about 67 x 86 px at 1920 wide) and a red close hover fill (about #E81123). Mockup 01 shows the same layout with thin-line glyphs, not the text chars "−□×" that `header.slint` L35 uses. Windows needs its own button geometry and hover colours.
7. **Fonts**: `ui/app.slint` L10-11 uses `@font-face { font-family: "Inter"; src: "assets/fonts/Inter.ttf"; }`. The .ttf files exist (`crates/vx-ui-slint/assets/fonts/`). I am not sure Slint supports `@font-face` syntax at all. If not, use `slint::register_font_from_memory` with `include_bytes!` at startup. Check the build compiles on Windows.
8. **exe icon**: no `winres` or `embed-resource` build step and no `.rc` or manifest in the crates (grep found none). The exe shows the default icon. The installer and tray already use the .ico. Add a build.rs resource to fix this. Also consider a DPI-awareness manifest (winit may already set it, unverified).
9. **Tests on Windows**: the new UI's golden or software-renderer tests run only on Linux. vx-shell's `golden_diff.rs` is `#[ignore]` (L68), so it does not run in CI.

## 4. Linux-only paths, font loading and file dialogs
- `crates/vx-shell/src/dialogs.rs` L101-118: non-Windows `run()`. Flatpak branch `cfg(target_os="linux")` uses portal (L104-107). Otherwise zenity or kdialog via `command(this_platform(), kind)`. Windows uses `windows_picker` (L96-99). OK.
- `crates/vx-shell/src/lib.rs` L13-14: `pub mod portal` is `cfg(target_os="linux")` only. `crates/vx-shell/Cargo.toml` L39-42: `dbus` and `url` are Linux-only deps.
- `crates/vx-shell/src/discord_ipc.rs` L34-46 and L141: Unix sockets, `XDG_RUNTIME_DIR`, `TMPDIR` (Windows branch exists).
- `crates/vx-shell/src/lib.rs` L48-50: `icon_dir()` looks beside the exe for `vortexmc.ico`. Fine on Windows.
- Fonts and wallpaper paths: `app.slint` L10-11, L17 `@image-url("assets/wallpaper-placeholder.png")` (compiled in, OK). User wallpaper is read at runtime from config path (`shell.rs` L31-35) through `vx-ui-skin/src/wallpaper.rs` (image crate, no OS path). No Linux paths found there.
- `crates/vx-ui-slint/build.rs`: `slint_build::compile("ui/app.slint")`. Relative paths resolve from the crate.
- Linux-only CI setup (apt packages for fontconfig, xkbcommon, wayland, x11, lld) is not needed on Windows; the Windows job already has none. Do not copy the Linux `RUSTFLAGS -fuse-ld=lld` line to Windows.

## 5. Mockup notes (01-Home-Bookshelf.png, 08-Home-Close-hover.png)
- Header is about 86 px tall. Left: logo "V" and "VortexMC". Centre: tabs (Home, Discover, Instances, Skin, Accounts, Horizon). Right: icons, user chip, then min, max, close at the far right.
- Close hover: full-height red block at the far right. The min and max buttons have no fill.
- Blurred wallpaper shows under the header (header.slint L11 already does this).

## Gotchas
- `drag_window` and the TouchArea drag can conflict with double-click maximise on Windows: test both.
- Pinning winit: if the code calls winit directly (corner preference, shadow, resize edges), the winit version must match Slint's (`unstable-winit-030` means winit 0.30). Add it as a direct dep at that version.
- Slint's `with_winit_window` is only valid on the UI thread.
- Windows check does not compile the new UI with clippy `-D warnings` unless `vx-shell` is in the clippy list (it is, L74).
