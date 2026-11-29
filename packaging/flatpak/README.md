# VortexMC as a Flatpak (self-hosted)

App ID `space.vortexmc.VortexMC`, runtime `org.freedesktop.Platform//26.08`, x86_64.

**Do not submit any of this to Flathub.** Flathub's rules do not accept AI-written manifests or AI-opened
submissions, and these files were written with an AI tool. The package is meant to be hosted by the VortexMC project
itself. VortexMC's licence is proprietary (`LICENSE`); the MetaInfo says `LicenseRef-proprietary` (the MetaInfo text
itself is CC0-1.0, as AppStream requires a free licence for metadata).

## Build

Once (no sudo; `flathub-vx` is only a name, use your own Flathub remote if you have a working one):

```bash
flatpak remote-add --user --if-not-exists flathub-vx https://dl.flathub.org/repo/flathub.flatpakrepo
```

```bash
flatpak install --user flathub-vx org.freedesktop.Platform//26.08 org.freedesktop.Sdk//26.08 org.freedesktop.Sdk.Extension.rust-stable//26.08 org.flatpak.Builder//stable
```

Each build:

```bash
packaging/flatpak/build.sh
```

It stages the working tree's files (`git ls-files`, so uncommitted edits are included, ignored files are not) and every
crate (`cargo vendor`) into `dist/flatpak/stage`, compiles them inside the SDK with no network (release profile, fat
LTO, `-j 2`; `JOBS=1` in front of the command uses less memory; `LOWMEM=1` drops link-time optimisation for a quick test
build that should not be published), and writes:

- `dist/flatpak/repo` – an OSTree repository, branch `stable` (every build adds a commit)
- `dist/flatpak/VortexMC-<version>-x86_64.flatpak` – a single-file bundle

The locally built host binary is not used: it links against the host's newer glibc, which the runtime does not have.
Fat LTO needs a lot of memory (give it about 15 GB plus swap). A `systemd-run` cap around `build.sh` does not limit
the compiler: Flatpak puts it in a scope of its own. To cap it, once `rustc` is running:
`systemctl --user set-property --runtime 'app-flatpak-space.vortexmc.VortexMC-<pid>.scope' MemoryHigh=12G MemoryMax=15G`
(the name is in `/proc/<rustc pid>/cgroup`).

`VORTEX_CF_PROXY_URL` (the optional other CurseForge proxy) is not passed in; the built-in address is used.

## Install and run

```bash
flatpak install --user dist/flatpak/VortexMC-1.2.0-x86_64.flatpak
```

```bash
flatpak run space.vortexmc.VortexMC
```

The bundle names Flathub as the source of the runtime, so Flatpak can fetch it on a machine that does not have it.

Remove it (add `--delete-data` to delete its data folder too):

```bash
flatpak uninstall --user space.vortexmc.VortexMC
```

## Sandbox permissions

| Permission | Why | What it costs |
|---|---|---|
| `--share=network` | downloads (Minecraft, Java, loaders, mods), sign-in, game servers, the one-copy check on loopback | full network |
| `--socket=wayland` | the launcher's window | – |
| `--socket=x11` | the game: Minecraft runs through X11/XWayland. `fallback-x11` would give a Wayland session no X display at all | X11 clients can watch each other's input |
| `--share=ipc` | shared memory for X11 drawing | – |
| `--device=dri` | OpenGL and Vulkan | – |
| `--socket=pulseaudio` | game sound and launcher cues | also allows recording |
| `--talk-name=org.freedesktop.secrets` | sign-in tokens go to the desktop keyring | the whole unlocked keyring is reachable, not only VortexMC's items |
| `--talk-name=org.a11y.Bus` | screen readers: the UI asks this name whether accessibility is on | may also switch accessibility on; the accessibility bus itself is Flatpak's filtered one |
| `--filesystem=xdg-run/discord-ipc-0` | Discord Rich Presence (off unless turned on) | talks to Discord |
| `--filesystem=xdg-run/app/com.discordapp.Discord:create` | the same, for the Discord Flatpak | talks to Discord |

Not granted on purpose: any home or drive access, `--device=all`, `--allow=devel`, `--talk-name=org.freedesktop.Flatpak`.
Files and folders the player picks arrive through the file chooser portal.

Players who need more can add it themselves:

```bash
flatpak override --user --filesystem=/path/to/folder space.vortexmc.VortexMC
```

(a data folder on another drive). Controllers need `--device=all`.

### Importing from other launchers

Without extra access, pick the other launcher's folder (or an exported zip) in the import dialog. For the launcher to
find installs on its own, allow their folders, read-only, only the ones you use:

```bash
flatpak override --user --filesystem=xdg-data/PrismLauncher:ro --filesystem=~/.var/app/org.prismlauncher.PrismLauncher:ro space.vortexmc.VortexMC
```

The same works for `~/.minecraft`, `xdg-data/PolyMC`, `xdg-data/multimc` and
`~/.var/app/com.mojang.Minecraft`. The manifest grants none of them by default.

## How the app behaves differently in the sandbox

- **Updates**: the built-in updater is off (no check, no download). Settings > Updates says to update through Flatpak.
  A bundle installed by hand has no remote, so "update" means installing the newer bundle.
- **File pickers**: the launcher calls the XDG desktop portal itself (`crates/vx-shell/src/portal.rs`). The runtime
  does ship a GTK3 `zenity` that should hand over to the portal too, but in a headless probe it crashed loading an icon
  before it reached the portal, so the app does not depend on it.
- **Data folder**: `~/.var/app/space.vortexmc.VortexMC/data/vortexmc`. An existing `~/.local/share/vortexmc` is not
  seen and not touched. A folder the picker only lends (`/run/user/…/doc/…`) is refused as a data folder.
- **Window**: the app ID matches the desktop file.
- **Horizon native mods**: the runtime has no C compiler. They need the SDK and a developer start, and the app says so:

  ```bash
  flatpak install flathub org.freedesktop.Sdk//26.08
  ```

  ```bash
  flatpak run --devel space.vortexmc.VortexMC
  ```

  `--devel` also loosens the sandbox (it allows debugging and profiling system calls) for that run. Build scripts are
  third-party code either way.
- **Import from other launchers**: automatic detection finds only folders you allowed (above). It looks in the host's
  data folder, not the sandbox's.
- **Drag and drop** of files from outside may give paths the sandbox cannot read.
- **Wrappers** such as a host `gamemoderun` or MangoHud are not visible inside the sandbox.
- **`vortexmc://` links**: not registered (the app only reserves them).
- **Taskbar download progress** (Unity LauncherEntry) still names `vortexmc.desktop` and is not expected to show.
- **Data folder pointer, instances and Java** all stay inside the app's own folder unless an override adds more.

## Tested

On 2026-11-29, CachyOS (Hyprland, NVIDIA + Intel), Flatpak 1.18.6, with throwaway data and a headless Weston.

**The only bundle built so far** is from commit `673c1ea` (23 MB, 98 MB installed, branch `master`). The later changes
(screen reader permission, launcher detection, Horizon message, `stable` branch) have **not** been built into a
Flatpak: two full builds ran out of memory or were killed. Build once from the released commit and recheck.

Seen working in the sandbox, with that bundle:

- Starts on Wayland and on X11-only (Xwayland), draws its first-run screen, about 81 MB resident; a second start hands
  over to the running copy; no missing libraries.
- GPU device nodes, NVIDIA GL extension, PulseAudio, an X11 display; other bus names are refused.
- Screen readers, with `--talk-name=org.a11y.Bus` added at run time: a stand-in reader on a private bus read 92
  interface objects, 72 of them named.
- The launcher's own token vault stored, re-read and deleted a token in a private GNOME Keyring.
- Discord presence: handshake and "In the launcher" activity against a stand-in socket (the app was pointed at a
  throwaway runtime folder). With real Discord: not tried.
- Saving through the document portal the way the launcher does (temporary file, then rename).
- `xdg-open` hands web pages and data folders to the portal (stand-in portal).
- A Temurin 21 JRE downloaded by a script into the data folder ran.
- Under `--devel`: a C program using ALSA and udev compiled with the SDK and ran on the normal runtime.
- Repository: `publish.sh --local-test`, `remote-add` from the `.flatpakrepo`, install, `flatpak update` to a second
  published version, and a one-line install from the `.flatpakref` (unsigned, served on localhost).

Unit tests only: updater off, portal pickers (stand-in portal), refusing a document-portal data folder, finding other
launchers on the host side, the Horizon message, the window's app ID.

**Not tested**: a signed repository (no key exists); a real file dialog; sign-in; launching Minecraft; a real Horizon
mod build or downloaded Horizon build; KDE, GNOME and their software centres; controllers.

When testing portals on a private D-Bus, give it its own `XDG_RUNTIME_DIR`: with the real one, the private document
portal takes over `/run/user/<uid>/doc` and Flatpak apps stop starting until the real portal is back.

## Publishing (nothing has been done)

The plan: a Flatpak repository of its own at `https://flatpak.vortexmc.space`, and a page on the website. Three steps
need the owner's yes, in this order.

### 1. Signing key (created once)

One RSA 4096 GPG key, used only to sign this repository, in its own keyring next to the update key, with a passphrase:

```bash
install -d -m 700 ~/secrets/vortexmc-flatpak-gnupg
```

```bash
GNUPGHOME=~/secrets/vortexmc-flatpak-gnupg gpg --quick-gen-key "VortexMC Flatpak signing" rsa4096 sign never
```

- **Private key**: only in that folder. Never in a repository, CI or the published folder.
- **Public key**: embedded in `vortexmc.flatpakrepo` and the `.flatpakref` by `publish.sh`.
- **Backup**: export it and keep the file and passphrase in a password manager or on an encrypted drive, together with
  the revocation certificate GnuPG wrote in `openpgp-revocs.d/`:

  ```bash
  GNUPGHOME=~/secrets/vortexmc-flatpak-gnupg gpg --armor --export-secret-keys "VortexMC Flatpak signing" > ~/secrets/vortexmc-flatpak-key.asc
  ```

- **If it is lost**, every player has to remove the repository and add it again with a new key.

### 2. The repository (a new public GitHub repository and a DNS record)

Build from the released commit (with `packaging/flatpak` merged in), then:

```bash
GNUPGHOME=~/secrets/vortexmc-flatpak-gnupg GPG_KEY="VortexMC Flatpak signing" packaging/flatpak/publish.sh
```

That writes `dist/flatpak/publish/`: `repo/`, `vortexmc.flatpakrepo`, `space.vortexmc.VortexMC.flatpakref`, `CNAME`,
`.nojekyll`. Keep the folder between releases (and back it up): it holds the history that makes updates small.

To host it: create the public repository `PABLO-EXT0/VortexMC-flatpak`, add a DNS record `flatpak` CNAME
`pablo-ext0.github.io`, turn on Pages for its `main` branch with "Enforce HTTPS". Each release replaces the branch with
a single commit, so git history never grows:

```bash
cd "$(mktemp -d)" && cp -a /path/to/VortexMC/dist/flatpak/publish/. . && git init -q -b main && git add -A && git commit -qm "VortexMC <version>" && git push -f git@github.com:PABLO-EXT0/VortexMC-flatpak.git main
```

This makes the launcher's binary public, as the release downloads already are. The address is stored on every player's
computer, so it is a subdomain that can be pointed at another host later.

### 3. The website page

The local branch `flatpak` in `VortexMC-releases` has the page, the link on the home page's Linux card, the Flatpak
questions in the FAQ, their styles and the sitemap entry. `site/flatpak.html` here is the same page and needs that
branch's `style.css`. Merge and push the branch only after step 2, so the commands work: a push to `main` there is live.
It contains the local branch `release-1.2.0`, so merging it also publishes the 1.2.0 text.

### Size against the limits

GitHub's documented limits (read 2026-11-29): a Pages site 1 GB, bandwidth 100 GB a month (soft), 10 builds an hour
(soft), git warns above 50 MiB per file and refuses above 100 MiB. Pages is not for commercial software services.

Measured: one release is 40 MB, the largest file 37 MB (the launcher itself). `publish.sh` keeps three releases, so
expect roughly 150 to 200 MB (estimate), and it fails if a limit is passed (`check_size.sh`). A new install downloads
about 40 MB, so 100 GB is roughly 2,500 installs or full updates a month. Past that, move the same folder to another
static host or object storage and repoint the subdomain.

### Without a repository

The single-file bundle can be attached to the GitHub release (assets: under 2 GiB each). No updates. `build-bundle`
accepts `--repo-url` and `--gpg-keys` once the repository exists, so that hand-installed copies update too.

Check the scripts' refusals and the size check with `packaging/flatpak/test_publish.sh`.
