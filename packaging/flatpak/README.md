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
LTO, `-j 2`; `JOBS=1` in front of the command uses less memory), and writes:

- `dist/flatpak/repo` – an OSTree repository (every build adds a commit)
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

Built and tried on 2026-11-29 on CachyOS (Hyprland, NVIDIA + Intel), Flatpak 1.18.6. Bundle 23 MB, installed 98 MB.
Runs used a throwaway data folder, Discord presence off, tokens in memory, and a headless Weston compositor.

**Works (seen in the sandbox)**

- The bundle installs; the launcher starts on Wayland and draws its first-run screen; about 81 MB resident.
- A second start hands over to the running copy; `flatpak kill` leaves nothing running.
- No missing libraries. GPU device nodes and the NVIDIA GL extension are present; the PulseAudio server answers;
  an X11 display is there for the game.
- The Secret Service answers a ping; the file chooser portal answers (version 4); other bus names are refused.
- `xdg-open` hands a web page and a data-folder directory to the portal (a stand-in portal on a private bus).
- Network to Adoptium; a Temurin 21 JRE downloaded into the data folder, hash checked, and `java -version` ran
  (by a script in the sandbox, not through the launcher's own downloader).
- No updater check was made (no updater state file). The separate "What's new" release notes are still fetched.

**Covered by unit tests only**: the updater being off and its settings card; the portal pickers (against a stand-in
portal on a private bus); refusing a document-portal data folder; the Horizon message; the window's app ID.

**Does not work**: building Horizon native mods; screen readers; the other points under "behaves differently".

**Not tested**: a real file dialog and the files it returns (including saving through the document portal); sign-in
and storing tokens in the keyring; launching Minecraft (rendering, sound, input, Java through the launcher); running
a downloaded Horizon build; Discord presence with Discord open (it must be running before the launcher for the native
socket to appear); X11-only desktops; KDE/GNOME; controllers; importing from another launcher.

## Publishing (nothing here has been done)

Two ways. Both need a build per release; neither is automated.

### A. The bundle on the releases page

Attach `VortexMC-<version>-x86_64.flatpak` to the GitHub release in `VortexMC-releases`. Players download it and run
`flatpak install --user <file>`. GitHub allows release assets under 2 GiB each, far above this bundle. No automatic
updates. The launcher's signed `update.json` ignores the file, and does not need to list it.

Add a checksum next to it (`sha256sum`), or sign it as below.

### B. Your own repository on vortexmc.space (automatic updates)

1. Create a GPG key used only for this (`gpg --quick-gen-key "VortexMC Flatpak" ed25519 sign never`), keep the private
   key offline with a backup, never commit it. Losing it means every player has to remove and re-add the remote.
2. Build, then sign the commit and the summary, and make deltas:

   ```bash
   flatpak build-sign dist/flatpak/repo --gpg-sign=KEYID
   ```

   ```bash
   flatpak build-update-repo dist/flatpak/repo --gpg-sign=KEYID --generate-static-deltas --prune --prune-depth=2 --title=VortexMC
   ```

3. Serve the `repo` folder as static files over HTTPS, e.g. `https://vortexmc.space/flatpak/repo/`.
4. Next to it, publish `vortexmc.flatpakrepo`:

   ```ini
   [Flatpak Repo]
   Title=VortexMC
   Url=https://vortexmc.space/flatpak/repo/
   Homepage=https://vortexmc.space
   GPGKey=<output of: gpg --export KEYID | base64 -w0>
   ```

5. Players:

   ```bash
   flatpak remote-add --user --if-not-exists vortexmc https://vortexmc.space/flatpak/vortexmc.flatpakrepo
   ```

   ```bash
   flatpak install --user vortexmc space.vortexmc.VortexMC
   ```

Keep `dist/flatpak/repo` between releases (back it up): the history is what makes small updates possible.
To give hand-installed bundles updates too, pass `--repo-url=https://vortexmc.space/flatpak/repo/` and
`--gpg-keys=public.gpg` to `flatpak build-bundle`.

**Size limits.** vortexmc.space is GitHub Pages (the `VortexMC-releases` repository): git refuses files over 100 MB,
a published site may be at most 1 GB, and bandwidth has a soft limit of 100 GB a month. OSTree objects are small, but
every release adds to the git history for good, so Pages runs out. Prefer object storage or a plain web server for the
repository (a subdomain such as `flatpak.vortexmc.space`), and keep only the `.flatpakrepo` file on the site. Check the
provider's current limits before choosing.
