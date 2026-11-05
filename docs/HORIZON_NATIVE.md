# Horizon native mods (read 2026-11-05)
Home still github.com/horizon-rust/horizon (mods: horizon-rust/horizon-mods, tool: horizon-rust/horizon-mixins). Sources: docs/{mods,native-mods,mod-browser,launcher-preparation}.md, docs/api/{mod-files,mod-index,launch}.md, launcher/src/{native_mods,rust_toolchain}.rs, crates/horizon-mods/src/index/native.rs, crates/horizon-prepare/src/main.rs, horizon-mixins README + plan.rs. Checked at Horizon 3d9ad52, mixins e8cd0aa, registry 89020e2.
## What an .hnmod is
A zip of source, no binaries: `horizon-native.json` {schema 1, id `[a-z0-9_]{1,64}`, version, game, horizon (40 hex), mixins (40 hex), hooks?} and `mixins/<id>/` with `horizon-mixin.toml` plus `.rs`/`.toml`, `data/`, a crate's `data/`, text files. Unknown manifest fields refuse the file. 512 entries, 64 MiB unpacked, stored/deflate only, no links, each path once. Rust that changes the game's own source before it is compiled: arbitrary code as the player.
## The commit rule
Each mod pins one Horizon commit. A mod with `hooks` does not pin: it builds on any Horizon with those hook points or newer, `horizon` is only what it was tested on, and its manifest is rewritten (repinned) to the build's commit because horizon-mixins refuses a pin that differs from `.horizon-revision`. Upstream offers "build anyway" on the newest commit; VortexMC refuses and offers to turn mods off (milestone rule, safest default). Mods naming different `mixins` commits use the newest by commit date.
Live registry 2026-11-05: 82 native mods, 41 with `hooks`, 41 pinning 20+ different commits, so two pinning mods rarely agree. Pick `hooks` mods first when testing.
## Build steps
1. Base: horizon-prepare `--prepare --output --complete --progress json --java-home`, plus the version JSON, client jar, libraries, assets and 26.3 server jar (M3, resumable: unchanged exporters are skipped).
2. Rust: pinned official archives, unpacked into our data folder.
3. Source: `codeload.github.com/<repo>/tar.gz/<commit>`, once per commit (about 64 MB). `.horizon-revision` written; links dropped.
4. horizon-mixins: built once at the mods' commit (`cargo install --locked`, upstream uses `--git --rev`; we fetch the archive so the commit check is one path).
5. `cargo fetch --locked` (crates.io), then `horizon-mixins apply --workspace SRC --mods DIR --out STAGE`; only changed files copied to `stage/` so Cargo keeps its work.
6. `cargo build --locked --offline --profile fast [--features horizon-client/mods] -p horizon-client --bin horizon-client`, `CARGO_TARGET_DIR`, started from the disk root with `--manifest-path` (Cargo reads `.cargo/config.toml` upward from where it starts, whatever `CARGO_HOME` says). No `[profile.fast]` = release.
7. Install: new version beside the base, `native-mods.json` last.
## Toolchain and linkers
Rust 1.99.1 (2026-10-15 dist), rustc + cargo + rust-std, SHA-256 pinned per host, needs no rustup. horizon-mixins needs 1.95+.
- Linux x86-64: system `cc`, C headers, `pkg-config`, ALSA and libudev dev files. Debian: `sudo apt install build-essential pkg-config libasound2-dev libudev-dev`.
- macOS Apple Silicon: Command Line Tools (`xcode-select --install`). Intel Macs: no toolchain, unsupported upstream.
- Windows x64: `windows-gnu` host with `rust-mingw` + pinned WinLibs MinGW-w64 (875 MB). **No MSVC**: the milestone expected MSVC build tools, the docs and code say otherwise, so we follow them. Windows ARM64: unsupported.
Sizes: Rust 453-592 MB (1.7 GB on Windows), crates 289-657 MB, `target/` 1.5-2 GB. First build 3.5-12 min measured upstream, "20 to 30" promised to players; a mod change 1-3 min.
## Install layout
Game folder: `horizon-native-mods/<id>.hnmod`, `horizon-mods/<id>.hmod` or folder, `horizon-mods.txt` (`mod.<id>:true`), `shaderpacks/<file>.hshader`, `resourcepacks/`. Registry: index `https://horizon-rust.github.io/horizon-mods/index.json` (schema 1, at most every 10 min), files only from `github.com/horizon-rust/horizon-mods/releases/download/...` or `github.com/<owner>/<repo>/releases/download/...`; size, SHA-256, minisign when the project has a `key`, then the file's own manifest vs the entry; `revoked` turns installed copies off.
Version: `native-<commit7>-<key>` with `native-mods.json` {base, horizon, horizon_mixins, rust, profile, target, mods[id, version, sha256]}. Upstream's version folder includes resources; ours are separate (`horizon/builds` vs `horizon/prepared`), so we copy the programs and pass the base's `--resources`, read-only.
## Our data folder
`horizon/native/{rust,cargo,source/<commit>,tools/<commit12>,stage,target,versions/native-*,inputs,incoming,home,tmp,build.log,commits.json}`; `horizon/registry/`. Per instance: `.vortex/horizon-native.json`, `.vortex/horizon-sources.json`.
## Documented as unproven or limited
Launch API is `experimental`, native mods `experimental`, registry `preview`. Upstream ran real proofs on Linux x86-64 and macOS; Windows is measured for build time only. SteamOS: no native builds (no headers, read-only system). Native mods are not sandboxed; a `.hmod` with native code is planned, not current. Dedicated-server native builds are a separate path, not built here.
## Unknowns and the default picked
- Trait mods (`[api]`), `[dependencies]`, `[[post_build]]`: need upstream's Rust code generators. 0 of 82 live mods use them. Refused by name.
- Whether a modded game built on a commit other than the base's always reads the base's resources: upstream copies them the same way, so assumed yes; `--check` runs against the base.
- `.hpack`: upstream makes a separate profile; we install into the current instance (kept in M19a: one instance, one list of mods). Shader packs: upstream runs the game's own check, we check only zip safety and the manifest.
- Commit date lookups and hook-only base commits need api.github.com; results kept in commits.json.
- GitHub's archive has no published hash: we check the commit id `git archive` writes in its header and the top folder. Same trust as HTTPS to GitHub, weaker than a git object check.
## Verified for real here (Linux x86-64, 2026-11-05)
Pinned Rust 1.99.1 downloaded and hash-checked through `ToolchainManager`; horizon-mixins e8cd0aa built; crates fetched; `horizon-mixins apply` of the real Zoom .hnmod on Horizon 3d9ad52 (repinned); `cargo build` offline with the scrubbed env, 420 crates, 13 min on 2 cores, 100 MB `horizon-client` that answers `--launch-api`. All 82 registry files read, all 34 signatures verified, tampered copies refused. codeload.github.com is blocked here, so `git archive` stood in for the archive (same generator, commit id check passed).
## Build channels
VortexMC's rule, not Horizon's: an instance is Nightly (official builds, no mods) or Native (own build, pinned). See services/horizon_channels.py. Update checks read the `nightly` GitHub release through the existing signed path, cached 15 minutes; a build counts as newer unless its id's date is older.
## Mods (read 2026-11-05 at Horizon 624c4f6, registry 0da4e7d; live index 94 projects)
Sources: docs/{mods,mod-browser,native-mods,launcher-commands}.md, docs/api/mod-index.md (moved: the milestone's `api/mod-index.md` in the registry repo does not exist, it is in the horizon repo), launcher/src/browser.
- Kinds in the index: `mod`, `native-mod`, `modpack`, `shader`, plus `resourcepack`, `shaderpack`, `datapack` (not offered here: M7a). Unknown kinds are kept and not offered. Live: 85 native, 3 mod, 5 shader, 1 resourcepack, 0 modpacks.
- Fields we use: name, summary, description (Markdown), authors, owners, license, source, icon, categories, tags, screenshots, key, downloads, versions[version, published, changelog, api, hooks, side, capabilities, game, requires, file{name,url,size,sha256,signature}], revoked[id, sha256?, reason]. Versions are newest first.
- `.hmod`: `horizon-mod.toml` id, name, version, description, authors, api (0.2), side, capabilities (`registries` for content), namespaces. Unknown keys are refused upstream.
- Dependencies: **manifests have none.** A content mod declares nothing; cross-mod behaviour is namespaces and load order. The only declared mod list is a modpack's `requires`/`[[mods]]`. So "dependency resolution" = a pack's members, by exact sha256 from the index. Native `[dependencies]`/trait mods stay refused (M3a).
- Permissions: `capabilities` plus the fixed wording the game itself uses. `compass_bar` is listed with API 0.1 and code capabilities; upstream now refuses a `.hmod` with `mod.wasm`, so it is shown with the reason and not installable.
- Update rules taken from upstream: only what is the index's own file, never by id alone; no downgrades; an update signed with another key is refused (we keep the key in the source note and compare); native mods never auto-update.
- `.hpack` format is documented, so export exists. Only mods the index holds at exactly these bytes can be listed; the rest are left out and named.
- Configs: native mods use `<game>/config/` (`config/<id>.json`, chosen by the mod). Edited there: text suffixes only, 256 KB, 3 levels, game stopped, 5 backups per file. `.horizon-mod-data/` is the game's own and is not offered. Content mods have no config.
- Unknowns, default picked: no safe-mode switch exists upstream, so we blank `mod.*` lines (shaders stay: their selection lives in the game's settings). Which content API lines this build accepts is not published: `0.2` is "fits", others warn. Whether a base has a hook API level needs network: `hooks` mods show as fitting and the build decides. Folder-form content mods (`horizon-mods/<id>/`) are not listed in the tab, as in M3a. Dedicated-server mods: separate path upstream, not built. Registry screenshots on another host than horizon-rust.github.io are dropped (CSP and privacy): live index has none.
## Screenshots
Source: crates/horizon-client/src/game/chat.rs `take_screenshot`, debug_keys.rs, launch_api.rs, docs/graphics.md, launcher-commands.md.
- Key: `key.screenshot`, F2 by default, rebindable (the empty state says F2, "by default" unknown per instance). Folder: `<player dir>/screenshots/`; player dir = game dir unless `--player-dir`, which VortexMC does not pass, so `<instance>/minecraft/screenshots/`. The M11 note that Horizon keeps them "elsewhere" was wrong.
- Name: vanilla's `yyyy-MM-dd_HH.mm.ss.png` (`_N` on a clash). Format PNG. With HDR on, also `<name>-hdr.png`, 16-bit; we hide it beside its picture and delete both together. `screenshots/debug/` holds texture dumps: ignored.
- Not atomic as far as the code shows: a PNG without its end marker is left out for 5 s.
- Thumbnails: no image library in the runtime, and none wanted near hostile files, so the webview draws a 480 px JPEG and the backend checks and stores it in `cache/thumbs/`. Full picture until then.
