# Building and releasing VortexMC

Everything here is a script you run; nothing signs, uploads or publishes by itself.

## One-time setup

1. **Update signing key** (Ed25519). The launcher only installs updates signed by this key.
   `cargo run -p vx-home --bin vx-make-update -- keygen --out ~/secrets/vortexmc-update.key`
   Back the file up and never commit it. Put the printed public key in `crates/vx-core/src/release_info.rs` as `UPDATE_PUBLIC_KEY`
   and your GitHub repository as `UPDATE_REPO` (`owner/name`).
   Until both are set the Updates card says "not set up".
   If the private key is lost or leaked, ship a new launcher with a new public key by hand: old builds cannot learn it.
2. **Discord** (optional): at <https://discord.com/developers/applications> create an application, copy its *Application ID*
   into `VORTEX_DISCORD_CLIENT_ID` (`.env` or `config.local.json` key `discord_client_id`). Under *Rich Presence > Art Assets*
   upload `packaging/icons/vortexmc.png` with the key `vortexmc`. The ID is public, but yours to register.
3. **Identity**: `UPDATE_REPO` also names the project in the User-Agent the sites see, so set it before any public build.
4. Tools: Rust (see `rust-version` in `Cargo.toml`), nothing else (the Home card's notes are made from `CHANGELOG.md` by `cargo xtask whatsnew`, which `cargo xtask package` runs).
   Linux: `libxkbcommon-dev libfontconfig1-dev libwayland-dev libx11-dev libxcb1-dev` (see `.github/workflows/build.yml`), and
   `appimagetool` on PATH for the AppImage. Windows: Inno Setup 6 for the installer. No Node, no WebKitGTK, no WebView2.

## Each release

Automatic, from `.github/workflows/build.yml`:

1. In **one commit** on `main`: bump `version` under `[workspace.package]` in `Cargo.toml` (plain `1.2.3`; `1.2.3-rc1` counts as older than `1.2.3`) and add a
   `## [1.2.3] - <date>` section with notes to `CHANGELOG.md`.
2. Push. The `check` job (fmt, clippy, tests, ledger gate; Linux and Windows) must pass first. The workflow then sees a
   version newer than the latest release, builds Windows and Linux, signs `update.json` with
   `UPDATE_SIGNING_KEY`, publishes everything to `VortexMC-releases` as one release (drafted, then published, so the
   feed never points at a release without `update.json`), then tags this repository `v1.2.3`.
3. It refuses, before building, a version that is not newer than the latest release or has no CHANGELOG section. A push
   without a version bump builds nothing; "Run workflow" builds without releasing (test builds).

Repository setup, once: the secret `RELEASES_TOKEN` (write access to `VortexMC-releases`);
an environment named `release` (Settings > Environments) with the secret `UPDATE_SIGNING_KEY` = the contents of
`~/secrets/vortexmc-update.key`. Add yourself as a required reviewer there to approve each release with one click.
Do not push `v*` tags by hand: the workflow makes them.

By hand (no CI), from the repository root:

```bash
cargo xtask package                       # dist/VortexMC/, the portable archive, and the installer or AppImage if the tools exist (`--native` is accepted and ignored)
cargo xtask package --app-only            # just dist/VortexMC/
cargo run -p vx-home --bin vx-release-notes > notes.md
cargo run -p vx-home --bin vx-make-update -- manifest --key ~/secrets/vortexmc-update.key --version 1.2.3 --dist dist --notes notes.md
```

then upload the files from `dist/` to a release tagged `v<version>`.

A self-hosted Flatpak (never for Flathub) is built separately: [flatpak/README.md](flatpak/README.md).

## What a build contains

`dist/VortexMC/` is `VortexMC` (`VortexMC.exe`), `assets/` (the two icons), `LICENSE` and `THIRD_PARTY_LICENSES/`. The window
is Slint (software renderer); its pages, fonts and styles are compiled into the executable. The release profile (`Cargo.toml`)
uses fat LTO, one codegen unit and stripped symbols.
CurseForge is reached through the proxy address built into the executable (`proxy/README.md`); nothing needs to be set.
`VORTEX_CF_PROXY_URL` (CI's repository variable `CURSEFORGE_PROXY_URL`) optionally bakes in another address; unset or empty
keeps the built-in one. The launcher holds no CurseForge key.

- **Windows**: `VortexMC-<v>-setup.exe` (Inno Setup, per-user, `packaging/windows/vortexmc.iss`) and `-windows-x64-portable.zip`.
  No WebView2. The installer keeps the AppId and the per-user folder of the Python-era releases, so it upgrades them in place
  (its `[InstallDelete]` section removes the old PyInstaller files). The executable is a GUI program (no console window).
- **Linux**: `VortexMC-<v>-x86_64.AppImage` and `-linux-x64-portable.tar.gz`. The window talks to Wayland or X11 and
  the system fonts directly, so the AppImage needs no GTK or WebKit. `packaging/linux/vortexmc.desktop` is the menu entry.
- **Icons**: `packaging/icons/vortexmc.ico` and `.png` are committed and used by the installer, the tray, the window and the
  AppImage; the source picture is `packaging/icons/icon_source.png` (the old Pillow script that made them is on branch `python-archive`). The `.exe`
  file itself carries no embedded icon: shortcuts get it from the installer (`IconFilename`).

## Third-party licenses

Rust dependency licenses are one generated file, `THIRD_PARTY_LICENSES.md` (the font, icon and other asset notices stay in
`THIRD_PARTY_LICENSES/`). Regenerate it before each release and commit the result:

    cargo install cargo-about --locked --features cli   # once
    cargo about generate --config about.toml --fail --manifest-path crates/vx-shell/Cargo.toml -o THIRD_PARTY_LICENSES.md about.hbs

`about.toml` lists the accepted licenses (keep it in step with `deny.toml`); `about.hbs` is the template. `--fail` makes a
dependency with an unaccepted license an error.

## Checks

CI (`.github/workflows/build.yml`, job `check`, Linux and Windows) runs `cargo fmt --check`, `cargo clippy -D warnings`,
`cargo test` (Windows: the platform crates only), `cargo xtask ledger check` and the case-map check. Run the same locally.
Nothing in CI signs or publishes except the `release` job, behind the `release` environment.

## Signing

There are two separate signatures, and they protect different things.

**Update signature (required).** The Ed25519 key from step 1 signs `update.json`. Keep the private key offline, in a password manager or on an encrypted drive, and never on a CI machine without a secret store. It is the root of trust for every installed launcher.

**Windows code signing (optional, recommended).** Without it, SmartScreen warns on first run. An OV certificate builds reputation slowly; an EV certificate or Azure Trusted Signing is trusted faster. Buy from a public CA or set up Azure Trusted Signing, keep the key in its hardware token or service, then:

```powershell
cargo xtask package --app-only
signtool sign /tr http://timestamp.digicert.com /td sha256 /fd sha256 /a dist\VortexMC\VortexMC.exe
$env:VORTEX_SIGN_COMMAND = 'signtool sign /tr http://timestamp.digicert.com /td sha256 /fd sha256 /a $f'
ISCC /DSign "/Ssigntool=$env:VORTEX_SIGN_COMMAND" /DAppVersion=1.2.3 "/DRoot=$PWD" packaging\windows\vortexmc.iss
```

Sign the exe first: `cargo xtask package --app-only`, sign `dist\VortexMC\VortexMC.exe`, then run ISCC by hand (a full `package` rebuilds the exe). `VORTEX_SIGN_COMMAND` makes Inno sign the installer and uninstaller. Always timestamp, or signatures die with the certificate. Build `update.json` after signing: its hash must match the signed installer.

**Linux.** AppImages are verified by the update signature; a detached `gpg --detach-sign` for manual downloads is a nice extra.

## Before the first public push

Scan the whole history, not just the current tree:

```bash
gitleaks detect --source . --log-opts="--all" --redact     # github.com/gitleaks/gitleaks
trufflehog git file://. --only-verified                     # github.com/trufflesecurity/trufflehog
```

If a real key appears, revoke it first, then rewrite history with `git filter-repo`. Rewriting alone does not make a leaked key safe.

## How a launcher verifies an update

`update.json` must carry a valid Ed25519 signature, a version newer than the running one (downgrades are refused), and
each file's size and sha256. The download must come from github.com or GitHub's asset hosts over HTTPS, and must match
the signed size and hash, or it is deleted. Windows runs the per-user installer (no administrator prompt); an AppImage
replaces itself atomically; any other copy keeps the verified file in `updates/` and says so.
