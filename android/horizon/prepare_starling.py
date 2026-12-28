#!/usr/bin/env python3
"""Build and stage the pinned Starling Android native library in CI.

No Minecraft assets are downloaded on the build worker. Generated engine tables
are supplied as a separately approved ZIP and checked against a strict allowlist.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
from pathlib import Path, PurePosixPath
import shutil
import subprocess
import tempfile
import zipfile

PIN = "87a7645d4c462cc5eb1dfb99c4103fa35fe18295"
REPOSITORY = "https://github.com/Arrtron/starling.git"
MAX_TABLE_BYTES = 128 * 1024 * 1024
ROOT = Path(__file__).resolve().parents[2]
OUTPUT = Path(__file__).resolve().parent / "staged"
TOP_FILES = {
    "attributes.json", "block-behaviours.json", "cached-collision.nbt",
    "command-registries.json", "commands.json", "creative-inventory.json",
    "damage-catalog.json", "entity-models.json", "entity-types.json",
    "facts.json", "gameplay-facts.json", "horizon-resources.json", "items.json",
    "landing-definitions.json", "mob-data.json", "model-states.json",
    "movement-properties.nbt", "occlusion.nbt", "player-float-ids.json",
    "registries.json", "render-definitions.json",
}
BIOME_FILES = {
    "biome-parameters/nether.json", "biome-parameters/overworld.json",
    "worldgen/biome_parameters/nether.json", "worldgen/biome_parameters/overworld.json",
}
WORLDGEN_FILES = {
    "block-properties.nbt", "cached-collision.nbt", "cached-support.nbt",
    "survival-rules.json", "survival-extra-definitions.json",
    "placement-definitions.json", "structure-blocks.json",
}


def allowed_table(name: str) -> bool:
    path = PurePosixPath(name)
    if path.is_absolute() or any(part in ("", ".", "..") for part in path.parts):
        return False
    if len(path.parts) == 1:
        return path.name in TOP_FILES
    if name in BIOME_FILES or name == "worldgen/block_flags.json":
        return True
    return len(path.parts) == 3 and path.parts[:2] == ("worldgen", "blocks") and path.name in WORLDGEN_FILES


def run(args: list[str], *, cwd: Path, env: dict[str, str] | None = None) -> None:
    print("+", " ".join(args), flush=True)
    subprocess.run(args, cwd=cwd, env=env, check=True)


def extract_tables(archive_path: Path, destination: Path) -> list[str]:
    if not archive_path.is_file():
        raise FileNotFoundError(f"Approved generated engine-table archive is missing: {archive_path}")
    names: list[str] = []
    total = 0
    with zipfile.ZipFile(archive_path) as archive:
        for item in archive.infolist():
            if item.is_dir():
                continue
            name = item.filename
            if not allowed_table(name):
                raise ValueError(f"Engine-table archive contains a disallowed file: {name}")
            if name in names:
                raise ValueError(f"Engine-table archive contains a duplicate: {name}")
            if (item.external_attr >> 16) & 0o170000 == 0o120000:
                raise ValueError(f"Engine-table archive contains a symlink: {name}")
            total += item.file_size
            if total > MAX_TABLE_BYTES:
                raise ValueError("Generated engine tables exceed the 128 MiB safety limit")
            target = destination.joinpath(*PurePosixPath(name).parts)
            target.parent.mkdir(parents=True, exist_ok=True)
            with archive.open(item) as src, target.open("wb") as dst:
                shutil.copyfileobj(src, dst)
            names.append(name)
    required = {"horizon-resources.json", "worldgen/blocks/structure-blocks.json"}
    missing = required - set(names)
    if missing:
        raise ValueError("Generated tables are incomplete: " + ", ".join(sorted(missing)))
    return names


def patch_android_entry(source: Path) -> None:
    marker = "fn android_main(app: AndroidApp) {"
    path = source / "crates/horizon-client/src/android_main.rs"
    text = path.read_text(encoding="utf-8")
    if marker not in text or hashlib.sha256(text.encode()).hexdigest() != "9f849091ec192c8cad85d68ddbf8581551b8d2dc2a980128e51e48adaeaf1e81":
        raise ValueError("Unexpected Starling Android host source")
    shutil.copyfile(Path(__file__).with_name("vortex_input.rs"), path.with_name("vortex_input.rs"))
    text = text.replace("mod game_launch;", "mod game_launch;\nmod vortex_input;")
    shutil.copyfile(Path(__file__).with_name("vortex_setup.rs"), path.with_name("vortex_setup.rs"))
    text = text.replace("mod vortex_input;", "mod vortex_input;\nmod vortex_setup;")
    installer = path.with_name("official_install.rs")
    code = installer.read_text()
    # Preserve upstream pinning, URL filtering, verification and atomic activation.
    # Let a cancellation stop new transfers and subsequent stages.
    def insert_before(marker, guard):
        nonlocal code
        if code.count(marker) != 1:
            raise ValueError("Unexpected installer code: " + marker)
        code = code.replace(marker, guard + "\n" + marker)
    insert_before("static INSTALLATION:", "pub static VORTEX_CANCEL: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);")
    insert_before("                    if error.lock().unwrap().is_some()", "                    if VORTEX_CANCEL.load(Ordering::Acquire) { break; }")
    for stage_marker in ("    let versions = home.join(\".local/horizon-client\");", "            let mut entry = zip.by_index(i)?;", "            let path = stage.join(\"assets\").join(relative(name)?);", "        report(InstallStage::WorldData,", "        report(InstallStage::Controls, 0, 0);", "        report(InstallStage::Finalize,"):
        insert_before(stage_marker, '        if VORTEX_CANCEL.load(Ordering::Acquire) { return Err("Cancelled".into()); }')
    installer.write_text(code)
    game_path = path.with_name("game.rs")
    game = game_path.read_text(encoding="utf-8")
    before = "self.apply_mouse_look();"
    rendered = "let rendered = self.render()?;"
    if game.count(before) != 1 or game.count(rendered) != 1:
        raise ValueError("Unexpected Starling game loop")
    game = game.replace(before, """
                    let active = self.title.is_none() && self.player.is_some()
                        && self.screen == Screen::Playing && !self.pause && !self.pad_in_menu();
                    let (keys, (dx,dy)) = crate::vortex_input::poll(active);
                    for (token, down) in keys {
                        if active || !down { self.android_custom_token_edge(token, down); }
                    }
                    if active && (dx != 0. || dy != 0.) {
                        if !self.captured && self.focused { self.capture(true); }
                        self.mouse.on_move(0.0, 0.0, dx, dy, true, true);
                        self.last_input = Instant::now();
                    }
                    self.apply_mouse_look();""")
    game = game.replace(rendered, rendered + " if rendered { crate::vortex_input::presented(); }")
    old_touch_fn = """pub(crate) fn touch_visible() -> bool {
    horizon_client::android_runtime::active_input() == catalog::InputHost::Touch
}"""
    new_touch_fn = """pub(crate) fn touch_visible() -> bool {
    !crate::vortex_input::touch_suppressed()
        && horizon_client::android_runtime::active_input() == catalog::InputHost::Touch
}"""
    if text.count(old_touch_fn) != 1:
        raise ValueError("Unexpected touch_visible helper in Starling android_main.rs")
    text = text.replace(old_touch_fn, new_touch_fn)
    old_exit = """fn exit_app(events: &dyn event_loop::EventLoopCtl) {
    #[cfg(target_os = "android")]
    horizon_client::android_runtime::return_to_launcher();
    #[cfg(not(target_os = "android"))]
    events.exit();
    #[cfg(target_os = "android")]
    let _ = events;
}"""
    if game.count(old_exit) != 1:
        raise ValueError("Unexpected exit_app in Starling game.rs")
    game = game.replace(old_exit, "fn exit_app(events: &dyn event_loop::EventLoopCtl) {\n    events.exit();\n}")
    game_path.write_text(game, encoding="utf-8")

    options_path = path.parent / "game" / "options.rs"
    options = options_path.read_text(encoding="utf-8")
    fps_marker = """    pub(super) fn framerate_limit(&self) -> i32 {
        let context = FrameContext {"""
    if options.count(fps_marker) != 1:
        raise ValueError("Unexpected framerate_limit in Starling game/options.rs")
    options = options.replace(fps_marker, """    pub(super) fn framerate_limit(&self) -> i32 {
        #[cfg(target_os = "android")]
        {
            if self.backgrounded {
                return 10;
            }
            let cap = crate::vortex_input::cap();
            return if cap == 0 { 260 } else { cap as i32 };
        }
        let context = FrameContext {""")
    options_path.write_text(options, encoding="utf-8")

    window_path = source / "crates/horizon-client-input/src/window.rs"
    window_src = window_path.read_text(encoding="utf-8")
    present_marker = """    if cfg!(target_os = "android") {
        return [PresentMode::Fifo, PresentMode::Immediate]
            .into_iter()
            .find(|mode| supported.contains(mode));
    }"""
    if window_src.count(present_marker) != 1:
        raise ValueError("Unexpected chosen_present_mode in Starling window.rs")
    window_src = window_src.replace(present_marker, """    if cfg!(target_os = "android") {
        if !vsync {
            if let Some(m) = setting.filter(|m| supported.contains(m)) {
                return Some(m);
            }
            return [PresentMode::Immediate, PresentMode::Mailbox, PresentMode::Fifo]
                .into_iter()
                .find(|mode| supported.contains(mode));
        }
        return [PresentMode::Fifo, PresentMode::Immediate]
            .into_iter()
            .find(|mode| supported.contains(mode));
    }""")
    window_path.write_text(window_src, encoding="utf-8")
    start = text.find(marker)
    if start < 0 or text.count(marker) != 1:
        raise ValueError("Pinned Android entry file must contain exactly one android_main function")
    end = text.rfind("\n}")
    if end < start:
        raise ValueError("Could not locate the end of upstream android_main")
    if text[end + 2:].strip():
        raise ValueError("Pinned Android entry point is not the final item in its Rust source file")
    body = r'''fn android_main(app: AndroidApp) {
    use winit::platform::android::activity::input::Axis;
    use std::path::PathBuf;
    for axis in [Axis::Vscroll, Axis::Hscroll, Axis::RelativeX, Axis::RelativeY] {
        app.enable_motion_axis(axis);
    }
    init_logging();
    let Some(app_home) = app.internal_data_path() else {
        log::error!("Android supplied no private files directory");
        return;
    };
    let request_path = app_home.join("vortex-horizon-request.json");
    let Ok(request_metadata) = std::fs::symlink_metadata(&request_path) else {
        log::error!("Missing one-shot Vortex Horizon launch request");
        return;
    };
    if !request_metadata.is_file() || request_metadata.file_type().is_symlink() {
        log::error!("Rejected non-regular Vortex Horizon launch request");
        return;
    }
    let bytes = match std::fs::read(&request_path) {
        Ok(bytes) => bytes,
        Err(error) => {
            log::error!("Missing one-shot Vortex Horizon launch request: {error}");
            return;
        }
    };
    let _ = std::fs::remove_file(&request_path);
    #[derive(serde::Deserialize)]
    struct Request { name: String, home: PathBuf }
    let request: Request = match serde_json::from_slice(&bytes) {
        Ok(request) => request,
        Err(error) => {
            log::error!("Invalid Vortex Horizon launch request: {error}");
            return;
        }
    };
    if request.name.is_empty() || request.name.len() > 16
        || !request.name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
        || !request.home.is_absolute()
    {
        log::error!("Rejected invalid Vortex Horizon launch request");
        return;
    }
    let Ok(app_home) = std::fs::canonicalize(&app_home) else {
        log::error!("Android private files directory is inaccessible");
        return;
    };
    let game_root_path = app_home.join("game-homes");
    let Ok(root_metadata) = std::fs::symlink_metadata(&game_root_path) else {
        log::error!("Vortex game-homes directory is missing");
        return;
    };
    if !root_metadata.is_dir() || root_metadata.file_type().is_symlink() {
        log::error!("Rejected redirected Vortex game-homes directory");
        return;
    }
    let (Ok(game_root), Ok(game_home)) = (
        std::fs::canonicalize(&game_root_path), std::fs::canonicalize(&request.home),
    ) else {
        log::error!("Vortex Horizon game home is missing or inaccessible");
        return;
    };
    if game_root != game_root_path || !game_home.starts_with(&game_root) || !game_home.is_dir() {
        log::error!("Rejected Horizon home outside private game-homes directory");
        return;
    }
    APP.with(|slot| *slot.borrow_mut() = Some(app.clone()));
    backend::initialize(game_home.clone());
    let Some(cache) = platform::cache_dir() else {
        log::error!("Android supplied no application cache directory");
        return;
    };
    horizon_client::android_runtime::configure_cache_dir(cache.clone());
    horizon_client::official_install::configure_download_cache_dir(cache);
    horizon_client::android_runtime::install_clipboard(horizon_client::android_runtime::ClipboardHooks {
        get: platform::clipboard_get, set: platform::clipboard_set,
    });
    if !horizon_client::official_install::ready(&game_home) {
        log::error!("Prepared Horizon resources are missing");
        platform::finish();
        return;
    }
    let resources = game_home.join(".local/horizon-client").join(horizon_core::VANILLA_VERSION);
    let request = game_launch::LaunchRequest {
        resources, game_home: game_home.clone(), session_file: None, offline_name: request.name,
        server: String::new(), control_socket: None, extra_arguments: Vec::new(),
        open_gl: false, gpu_batching: false,
    };
    let result = match android_event_loop() {
        Ok(events) => match game_launch::start(request) {
            Ok(mut game) => events.run_app(&mut game).map_err(Into::into),
            Err(error) => Err(error),
        },
        Err(error) => Err(error.into()),
    };
    if let Err(error) = result {
        log::error!("Horizon game failed: {error}");
        let _ = std::fs::write(game_home.join("horizon-android-error.txt"), error.to_string());
    } else {
        let _ = std::fs::write(app_home.join("horizon-exited"), b"ok");
    }
    platform::finish();
    APP.with(|slot| *slot.borrow_mut() = None);
    std::process::exit(0);
}'''
    patched = text[:start] + body + text[end + 2:]
    if patched.count(marker) != 1:
        raise ValueError("Expected exactly one patched Android entry point")
    path.write_text(patched, encoding="utf-8")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--native-only", action="store_true", help="Compile the Android Rust library without generated tables; it can only start a game home that is already officially prepared")
    parser.add_argument("--engine-tables", type=Path, help="Approved generated-table ZIP; required unless --native-only is selected")
    parser.add_argument("--abi", choices=("arm64-v8a", "x86_64"), default=os.environ.get("HORIZON_ABI", "arm64-v8a"))
    parser.add_argument("--source", type=Path, help="Pre-fetched pinned Starling source tree")
    args = parser.parse_args()
    if args.native_only == bool(args.engine_tables):
        parser.error("provide --engine-tables OR --native-only")
    tables_zip = args.engine_tables.resolve() if args.engine_tables else None
    source_dir = args.source.resolve() if args.source else None
    output = OUTPUT.resolve()
    with tempfile.TemporaryDirectory(prefix="vortex-starling-") as temporary:
        checkout = Path(temporary) / "starling"
        if source_dir is not None:
            if not source_dir.is_dir():
                raise FileNotFoundError(f"Pre-fetched Starling source directory not found: {source_dir}")
            shutil.copytree(source_dir, checkout, symlinks=True)
            revision = PIN
        else:
            checkout.mkdir(parents=True, exist_ok=True)
            run(["git", "init"], cwd=checkout)
            run(["git", "remote", "add", "origin", REPOSITORY], cwd=checkout)
            run(["git", "fetch", "--depth=1", "origin", PIN], cwd=checkout)
            run(["git", "checkout", "--detach", "FETCH_HEAD"], cwd=checkout)
            revision = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=checkout, text=True).strip()
            if revision != PIN:
                raise RuntimeError(f"Starling checkout pin mismatch: {revision}")
        lock = json.loads((checkout / "research-lock.json").read_text(encoding="utf-8"))
        version = lock["minecraft"]["version"]
        digest = "not-supplied"
        if tables_zip is not None:
            resource_dir = checkout / ".local" / "horizon-client" / version
            table_names = extract_tables(tables_zip, resource_dir)
            digest = hashlib.sha256(tables_zip.read_bytes()).hexdigest()
            print(f"Accepted {len(table_names)} generated table files; SHA-256={digest}")
        else:
            print("Native-only build: no generated table input is copied or bundled")
        patch_android_entry(checkout)
        env = dict(os.environ)
        env["HORIZON_TELEMETRY_URL"] = ""
        env["HORIZON_ANDROID_PUBLIC"] = "1"
        run(["python3", str(checkout / "tools/android_build.py"), "--abi", args.abi,
             "--rust-only", "--public", "--profile", "release"], cwd=checkout, env=env)
        target = "aarch64-linux-android" if args.abi == "arm64-v8a" else "x86_64-linux-android"
        library = checkout / "target" / target / "release" / "libhorizon_android.so"
        if not library.is_file():
            raise FileNotFoundError(f"Expected native library was not produced: {library}")
        for notice in ("LICENSE", "THIRD_PARTY_NOTICES.md"):
            if not (checkout / notice).is_file():
                raise FileNotFoundError(f"Pinned checkout is missing required {notice}")
        output.mkdir(parents=True, exist_ok=True)
        shutil.copy2(library, output / "libhorizon_android.so")
        shutil.copy2(checkout / "LICENSE", output / "LICENSE")
        shutil.copy2(checkout / "THIRD_PARTY_NOTICES.md", output / "THIRD_PARTY_NOTICES.md")
        (output / "source-revision.txt").write_text(revision + "\n", encoding="utf-8")
        (output / "engine-tables.sha256").write_text(digest + "\n", encoding="utf-8")
        print(f"Staged Horizon Rust library and notices at {output}")


if __name__ == "__main__":
    main()
