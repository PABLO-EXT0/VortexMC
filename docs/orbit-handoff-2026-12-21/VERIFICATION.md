# VortexMC Orbit · Linux review

Private development build on `atlas/approved-redesign` at `e1dfe60537e9b83fcb4f03159931b3c4426d8f45`
Base `dad0ab5829874643f492c4f56426078ee7d0be31`

## Run the preview

On a compatible x86-64 Linux desktop with Bash and Python 3, run

```sh
chmod +x VortexMC-Orbit-Linux-x86_64.AppImage
./VortexMC-Orbit-Linux-x86_64.AppImage --appimage-extract-and-run
```

The preview wrapper seeds a temporary profile with sample data and discards changes on exit. Use it for interface review. Avoid signing in or launching a game. The unoptimized executable uses the native winit software renderer and system fonts. The build is unsigned. The final AppImage passed a six-screen native tour in extraction mode. Change version, the launch warning and its actions, and the offline update status were visible. FUSE mounting and Windows were untested.

## What was checked

- The offline locked vx-shell build passed. Rust formatting, source size caps, diff whitespace and the 217-file Slint check passed. The original swirl, 48 px custom chrome, four bundled scenes and shared blurred backdrop remain. The cache is still limited to one entry.
- All 9 Mods integration tests and 27 health tests passed. This was targeted coverage. Full CI, online services, account sign-in, real downloads, game launch and server operation were not tested. Online catalog calls were unavailable in the isolated environment.
- Headless Weston captured all 66 views at 1920×1080 on Windmill Dusk and Lakeside. I compared these with the selected atlas in contact sheets. Ten screens per wallpaper were recaptured after contrast, cape and toolbar changes. The final packaged check focused on the two corrected dialogs and adjacent screens. The image manifest identifies the source revision for each included image. Earlier captures of hidden controls and transient loading screens were omitted where superseded.
- The layouts retain functional differences from the atlas. Several settings pages use a single wide panel, saved servers and backups use rows, and resource packs and shaders use compact tiles. Fixture icons, counts, text, and empty states also differ. The compact account menu has a Use action per account. This was a visual review, not a pixel match or full interaction test.
- Eight real route hooks loaded an isolated seeded profile. The regular Fabric Mods view showed separate action, filter and grid rows with 500 local jars, including 496 synthetic jars. Data for the first request took 2.04 s and a second request took 716 ms. The small four-mod case took 309 ms then 9.6 ms. These are instrumented data-ready times before image enrichment, not click-to-paint latencies. The separate live tour took 31.9 s to save Home and 47.4 s cumulative to save Instances, including startup, screenshot work and concurrent compilation. Near-instant cold navigation remains unverified.
- The first packaged preview measured 187.3 MiB RSS after 100 s on Home in normal mode, with 219.1 MiB high water. The two full screenshot runs peaked at 220.8 and 213.3 MiB. The 500-mod capture peaked at 238.7 MiB. These exceed the approximate 172 MB reference. The full sweep and idle measurement preceded the final two overlay fixes. No added per-panel blur buffers.

## Recovery

The source archive contains the working source tree, excluding historical .agent-notes, plus an incremental Git bundle and a binary patch. In a clone containing the base commit, verify the bundle with `git bundle verify /path/to/Orbit.bundle` and fetch it to a new local branch with `git fetch /path/to/Orbit.bundle refs/heads/atlas/approved-redesign:refs/heads/orbit-review`. The patch is an alternative for the exact base. No push, merge or release was made.

## SHA-256

- Linux AppImage `ebed67254be9120cc9411b9089924296cc2b68b865dac46dd94c9f280c93f1f4`
- Source ZIP `3a08ee2768941c1e1e37180f130545372bc4b069b56b1fa0655b0805207bfdf6`
