# VortexMC

A modern, fast, secure Minecraft launcher for Windows and Linux, vibecoded for your needs ;)

[Website](https://vortexmc.space) · [Downloads](https://github.com/PABLO-EXT0/VortexMC-releases/releases/latest) · [Discord](https://discord.gg/PFhXETJvDB)

## Install

Windows, in PowerShell:

```powershell
irm https://raw.githubusercontent.com/PABLO-EXT0/VortexMC-releases/main/install.ps1 | iex
```

Linux, in a terminal:

```bash
curl -fsSL https://raw.githubusercontent.com/PABLO-EXT0/VortexMC-releases/main/install.sh | bash
```

You do not need to install Java: VortexMC downloads the right one. macOS is not officially supported yet.

## Features

- **Instances:** vanilla, Fabric, Quilt, Forge, NeoForge and Horizon side by side
- **Discover:** mods, modpacks, shaders, resource packs and data packs from Modrinth and CurseForge in one search, installed with their dependencies
- **Health checks:** flags what will break before you launch, offers one-click fixes and names the likely culprit after a crash
- **Import and export:** bring instances from the official launcher, Prism or MultiMC; export `.mrpack` or CurseForge zips
- **Worlds and servers:** backups, screenshots and a server list with ping
- **Looks:** dark, light, AMOLED and glass themes, a custom theme editor and a 3D skin
- **Native and light:** written in Rust, with no browser engine
- **Safe:** hash-checked downloads, signed updates, tokens in the system keyring and no telemetry. Details: [docs/SECURITY.md](docs/SECURITY.md). To report a vulnerability, see [SECURITY.md](SECURITY.md).

Horizon (the Rust rewrite of Minecraft Java) support is unofficial and experimental, and VortexMC is not affiliated with the Horizon project.

## Contributing

Issues and pull requests are welcome. Reach out in Discord for more information.

## License

All rights reserved, see [LICENSE](LICENSE). Third-party notices: [THIRD_PARTY_LICENSES](THIRD_PARTY_LICENSES/README.md).

VortexMC is an independent project. It is not affiliated with, endorsed by or connected to Mojang AB, Microsoft or Minecraft. "Minecraft" is a trademark of Mojang. Game files are downloaded from Mojang's official servers; you must own Minecraft and accept the [Minecraft EULA](https://www.minecraft.net/eula) to play online.

[![Made with Slint](https://raw.githubusercontent.com/slint-ui/slint/master/logo/MadeWithSlint-logo-whitebg.png)](https://slint.dev)
