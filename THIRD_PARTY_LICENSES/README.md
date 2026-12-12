# Third-party licenses

VortexMC's own license is in `../LICENSE`. A build also contains:

| Component | Where | License | Text |
|---|---|---|---|
| Inter (font) | `crates/vx-ui/assets/web/assets/fonts/` | SIL OFL 1.1 | `inter-OFL.txt` |
| Onest (font) | `crates/vx-ui/assets/web/assets/fonts/` | SIL OFL 1.1 | `onest-OFL.txt` |
| Bricolage Grotesque (font) | `crates/vx-ui/assets/web/assets/fonts/` | SIL OFL 1.1 | `bricolage-grotesque-OFL.txt` |
| Atkinson Hyperlegible Next (font) | `crates/vx-ui/assets/web/assets/fonts/` | SIL OFL 1.1 | `atkinson-hyperlegible-next-OFL.txt` |
| Roboto (font, XMCL layout) | `crates/vx-ui/assets/web/assets/fonts/roboto-*.woff2` | Apache 2.0 | `apache-2.0.txt` |
| Material Icons (icon font, XMCL layout) | `crates/vx-ui/assets/web/assets/fonts/material-icons.woff2` | Apache 2.0 | `apache-2.0.txt` |
| DejaVu Sans Mono (font, Crit layout nametag) | `crates/vx-ui/assets/crit/DejaVuSansMono.ttf` | Bitstream Vera / DejaVu | `dejavu-LICENSE.txt` |
| Crit Launcher artwork (page pattern; Crit layout) | `crates/vx-ui/assets/web/assets/critlayout/pattern.svg` | MIT | `crit-launcher-MIT.txt` |
| Lucide (icons) | `crates/vx-ui/assets/web/assets/icons.svg` | ISC | `lucide.txt` |
| Horizon (pins and formats) | `crates/vx-horizon/src/toolchain.rs`, `bundle.rs` | MIT | `horizon-MIT.txt` |
| authlib-injector 1.2.8 (Ely.by in-game sign-in) | `crates/vx-game/src/launch/authlib.rs`; downloaded on first use, not bundled | AGPL-3.0 | upstream: github.com/yushijinhun/authlib-injector |
| Rust crates | linked into the executable | see the file | `../THIRD_PARTY_LICENSES.md` |

The Horizon line covers the toolchain's pinned URLs and hashes and file-format rules, taken from Horizon's repository. No Horizon code is copied or bundled.

Refresh the Rust part (`../THIRD_PARTY_LICENSES.md`) before each release; the command is in `../packaging/README.md`. The Python build's license files are on branch `python-archive`.
