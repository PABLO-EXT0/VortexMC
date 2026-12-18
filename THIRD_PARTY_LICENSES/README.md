# Third-party licenses

VortexMC's own license is in `../LICENSE`. A build also contains:

| Component | Where | License | Text |
|---|---|---|---|
| Horizon (pins and formats) | `crates/vx-horizon/src/toolchain.rs`, `bundle.rs` | MIT | `horizon-MIT.txt` |
| authlib-injector 1.2.8 (Ely.by in-game sign-in) | `crates/vx-game/src/launch/authlib.rs`; downloaded on first use, not bundled | AGPL-3.0 | upstream: github.com/yushijinhun/authlib-injector |
| Inter (font) | `crates/vx-ui-slint/assets/fonts/Inter.ttf` | SIL OFL 1.1 | `Inter-OFL.txt` |
| Space Grotesk (font) | `crates/vx-ui-slint/assets/fonts/SpaceGrotesk.ttf` | SIL OFL 1.1 | `SpaceGrotesk-OFL.txt` |
| Rust crates | linked into the executable | see the file | `../THIRD_PARTY_LICENSES.md` |

The Horizon line covers the toolchain's pinned URLs and hashes and file-format rules, taken from Horizon's repository. No Horizon code is copied or bundled.

Refresh the Rust part (`../THIRD_PARTY_LICENSES.md`) before each release; the command is in `../packaging/README.md`. The Python build's license files are on branch `python-archive`.
