# Third-party licenses

VortexMC's own license is in `../LICENSE`. A build also contains:

| Component | Where | License | Text |
|---|---|---|---|
| Inter (font) | `vortexmc/ui/assets/fonts/` | SIL OFL 1.1 | `inter-OFL.txt` |
| Onest (font) | `vortexmc/ui/assets/fonts/` | SIL OFL 1.1 | `onest-OFL.txt` |
| Bricolage Grotesque (font) | `vortexmc/ui/assets/fonts/` | SIL OFL 1.1 | `bricolage-grotesque-OFL.txt` |
| Atkinson Hyperlegible Next (font) | `vortexmc/ui/assets/fonts/` | SIL OFL 1.1 | `atkinson-hyperlegible-next-OFL.txt` |
| Roboto (font, XMCL layout) | `vortexmc/ui/assets/fonts/roboto-*.woff2` | Apache 2.0 | `apache-2.0.txt` |
| Material Icons (icon font, XMCL layout) | `vortexmc/ui/assets/fonts/material-icons.woff2` | Apache 2.0 | `apache-2.0.txt` |
| DejaVu Sans Mono (font, Crit layout nametag) | `crates/vx-ui/assets/crit/DejaVuSansMono.ttf` | Bitstream Vera / DejaVu | `dejavu-LICENSE.txt` |
| Crit Launcher artwork (page pattern; Crit layout) | `vortexmc/ui/assets/critlayout/pattern.svg` | MIT | `crit-launcher-MIT.txt` |
| Lucide (icons) | `vortexmc/ui/assets/icons.svg` | ISC | `lucide.txt` |
| Horizon (pins and formats) | `vortexmc/services/horizon_toolchain.py`, `horizon_bundle.py` | MIT | `horizon-MIT.txt` |
| authlib-injector 1.2.8 (Ely.by in-game sign-in) | `vortexmc/services/authlib_injector.py`; downloaded on first use, not bundled | AGPL-3.0 | upstream: github.com/yushijinhun/authlib-injector |
| Rust crates | linked into the executable | see the index | `rust/INDEX.md` |
| Python packages | the Python build only | see the index | `python/INDEX.md` |

`proxy_tools` is MIT by its package metadata and ships no license file. Linux builds that bundle PyGObject add it under the LGPL 2.1; the AppImage must then keep it replaceable, which a plain folder of libraries does. macOS adds the pyobjc packages (MIT).

The Horizon line covers the toolchain's pinned URLs and hashes and file-format rules, taken from Horizon's repository. No Horizon code is copied or bundled.

Refresh the Rust part with `cargo xtask licenses` (and the Python part with `python tools/collect_licenses.py`) before each release.
