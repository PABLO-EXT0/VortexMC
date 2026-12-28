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

ARM64 CI runs `public_tables.py` and passes the resulting engine-data.zip to
`prepare_starling.py --engine-tables`. The source is the upstream
[Horizon Android 0.7.8 public release](https://github.com/starling-client/starling/releases/tag/v0.7.8)
at revision 68a2c4dd1b9a9e511ad3758a79ab772b6f9e5b29. Its research lock, public
packager, official installer and Android entry match the pinned source. Both
the release APK and its nested archive are SHA-256 pinned. The packaging job
audits 33 generated JSON/NBT entries against the allowlist and rechecks the
archive hash inside Vortex. No upstream executable, textures, sound files or
game jars are taken from that release. MIT and third-party notices ship with
the native library.

Verified Play on a fresh home runs the pinned official installer from a worker
thread before opening the game activity. It uses its own scratch directory and
the application cache. Stopping requests cancellation between files and before
publication. Completed resources move into the private instance only if the
target does not exist. The importer also supports existing Android resources.

For a prepared instance, use Manage → Import Horizon resources and select the
26.3 directory inside .local/horizon-client from a trusted Android installation.
The launcher stages it privately, checks the assets directory and nonempty markers,
and refuses to replace an existing resource directory. These checks verify the
expected layout only. Physical-device gameplay still requires verification.
