# Horizon Android integration

This directory stages the native Horizon Rust engine from the exact Starling
revision `87a7645d4c462cc5eb1dfb99c4103fa35fe18295`. It does not add a second
launcher UI. The prepared NativeActivity reads one private, one-shot request at
`getFilesDir()/vortex-horizon-request.json` with the schema
`{"name":"playerName","home":"/absolute/path"}`. The game home must already
exist below `getFilesDir()/game-homes/`; the request is removed before launch.

The Java host must write this request only after its existing Minecraft account
verification succeeds. The name is used only as the local game identity; the
native path deliberately does not pass credentials or enable remote server
connection. Online Microsoft session transfer is not implemented here.

## CI build

Call `prepare_starling.py --native-only` for a real ARM64 Rust-library compile
when there is no generated-table artifact yet. The resulting engine can start
only a game home for which upstream `official_install::ready` is already true.
For a fresh game home, call `prepare_starling.py --engine-tables
<approved-generated-tables.zip>`. It clones and verifies the pinned source in a temporary
directory, checks/extracts only the generated engine-table allowlist, applies
the Android entry patch, and invokes upstream `android_build.py --abi arm64-v8a
--rust-only --public`. It stages `libhorizon_android.so`, `LICENSE`,
`THIRD_PARTY_NOTICES.md`, and the source revision under this directory's
`staged/` folder. Set `HORIZON_ABI` to `x86_64` for a separate build.

The generated table zip is the one intentional external build input for a
fresh-home build. It must
come from a trusted/reproducible engine-table generation job or an approved
artifact built from the same pinned Starling source. It may contain only the
generated JSON/NBT files listed by `android_build.py::generated_engine_file`,
including `horizon-resources.json` and, for public builds,
`worldgen/blocks/structure-blocks.json`. Do not generate it by downloading or
running Minecraft/vanilla assets on the Android build worker. If no approved
table artifact exists, the build stops with an explicit missing-input error.

The upstream `official_install` still downloads game files on the device from
its hash-checked, HTTPS-restricted Mojang endpoints. This keeps game assets out
of the repository and build artifact. The ARM64 Android debug workflow uses native-only mode. Desktop files and account checks stay separate.

The native host compiled and exported its activity and input symbols in ARM64 CI. Gameplay remains unverified.

For a prepared instance, use Manage → Import Horizon resources and select the
26.3 directory inside .local/horizon-client from a trusted Android installation.
The launcher stages it privately, checks the assets directory and nonempty markers,
and refuses to replace an existing resource directory. These checks verify the
expected layout only. Fresh preparation requires the trusted generated tables
described above.
