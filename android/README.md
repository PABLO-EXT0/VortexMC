# VortexMC Android – developer preview

The 0.3.7 developer build uses Android NativeActivity, Rust and Slint. Home and Instances share a local folder library. Android grants access through its system folder picker. The app uses network access for Microsoft authentication, runtime and game setup, and content discovery. No broad storage permission is requested. Play selects the engine from metadata. Java and Horizon gameplay still require device verification. No game files or user data are included.

## Developer access

The launcher icon opens `LauncherEntry`. Signed-out access requires both a debug build and explicit opt-in. For developer builds use `VORTEX_ALLOW_SIGNED_OUT_TESTING=true` in the ignored file `android/developer.properties`. GitHub Actions cannot read that file and uses a repository variable with the same name. An absent setting defaults to false. To end testing, set both values to false and rebuild. Existing installed APKs retain their build settings.

For temporary Microsoft login testing, set `Minecraft_Sign-In=true` in the ignored `android/developer.properties` file and `VORTEX_MINECRAFT_SIGN_IN=true` in GitHub Actions variables. The developer build offers a Microsoft device-code sign-in prompt at startup. Set both to `false` and rebuild to disable that sign-in UI. It is false by default and unavailable in release builds. Only verified Minecraft ownership unlocks gameplay; no credentials are saved.

The signed-out testing switch only opens the launcher. It never supplies a game account or skips ownership checks. Leave release variants disabled until the Microsoft sign-in flow is implemented and verified.

### Offline access during development

`M_OWNER` starts false in the debug source set. A verified Java entitlement and valid profile unlock cached single-player launches across restarts. A private Android preference stores M_OWNER alongside the public player UUID and name. Restoring this record never restores an online login or a token. Signing out, starting another sign-in, or clearing app data locks offline play again. The runtime preference defaults to false and becomes true only after successful ownership verification; a build-time setting cannot grant ownership. Open the launcher from its icon to choose Sign out, which explicitly resets the preference to false. Release code always denies this development path.

When Android reports no validated connection, the launcher checks the installed Java runtime, Fabric files if selected, pinned version metadata, client, libraries and assets locally. Missing or damaged files require reconnecting. The temporary debug sign-in UI permits this path only after legitimate entitlement and profile verification.

## GitHub Actions developer builds

Use JDK 17, Gradle 8.9, Android SDK platform 35, build tools 34 and 36, NDK r30, Python 3, Rust and the appropriate Android Rust target. The build reads ANDROID_HOME (default ~/Android/Sdk) and ANDROID_NDK_HOME (default /opt/android-ndk). GitHub Actions runs the matching command from the android directory for each architecture.

    ./build-debug.sh
    ./build-debug.sh x86_64

The first command produces build/VortexMC-0.3.8-dev-arm64-v8a.apk for Android 12+ ARM64 phones. The second produces a separate emulator APK. Each build validates the debug signature and native library. Release variants are disabled. The Android debug workflow verifies both architectures on GitHub Actions. It has read-only repository access and uploads developer APKs and clean-emulator screenshots. A fresh runner can use a different debug signing certificate. Keep the previous APK and back up private saves before changing installations. Never uninstall to resolve a certificate mismatch without a verified backup.

## Check the preview

1. Install the matching developer APK. Open VortexMC in landscape. A fresh library starts empty.
2. On Home tap **Choose folder**. Create a dedicated subfolder in Documents, select it and grant access. Android remembers this location. Switching folders leaves the old files in place.
3. Use **New instance** to create a Fabric, Vanilla or Horizon profile. Close the app completely, reopen it and verify the same profile on Home and Instances.
4. In Instances select a profile and duplicate it. Check the two folders have distinct IDs and independent game data. Copies need enough free space for the whole instance. Try Manage → Import saved world on a disposable copy. Verify a wrong deletion confirmation leaves the copy intact, then delete only the copy and reopen the original.
5. Use **Import folder** and select one unpacked VortexMC, Prism Launcher or MultiMC instance directory. Include instance.json for VortexMC or instance.cfg and mmc-pack.json for Prism or MultiMC. The importer copies the source into the selected library. Archives and launcher-wide batch transfers are deferred.
6. On ARM64, tap Play for Vanilla or Fabric 1.21.4 to prepare Java 21. The initial download requires Internet access. Signed-out Play runs a diagnostic only. With verified ownership, check that the game window presents the title screen, opens a single-player world and saves changes after a full restart. Record device, Android version and the result in Manage → Sessions and crash log. Avoid including tokens, log-in codes or personal paths in reports.

7. On Player, check Catalog → Browse Laby.net, local 64 × 64 PNG import, favorites and front/back previews after restart. Local selections stay private. Verify signed-out rejection of account edits. With an online account, check owned capes and the Classic/Slim upload confirmation. Cancel unless you intend to change the live Minecraft profile.

8. In Discover choose a compatible Fabric profile. Queue two compatible Modrinth projects. Check the displayed target and confirmation for each, progress in Downloads, pause and restart, duplicate refusal, and enabling or disabling the mod. Pending confirmations are session-only. Modpacks currently support compatible Fabric .mrpack files with approved sources. CurseForge search runs in Discover using the desktop proxy. Open on CurseForge takes you to the project page for downloads. Import trusted Fabric JARs through Manage.
9. On ARM64, create a Horizon instance. With a verified account, press Play to prepare Horizon 26.3. You can alternatively import an existing trusted Android resource folder in Manage. See [Horizon setup](horizon/README.md) for limitations. Check native startup and the two touch layouts, then copy a disposable world into another instance. Inspect the original before and after. Copying does not convert versions or guarantee mod compatibility.
10. In each game, check separate FPS and RAM toggles, thermal limits, resume and exit. Compare the two touch layouts and inspect both screen orientations in landscape for camera overlap. Do not treat a CI graphics probe as gameplay verification.

GitHub Actions checks routing and storage before building the native libraries.

    ANDROID_HOME=$HOME/Android/Sdk gradle :app:testDebugUnitTest -x :app:verifyNativeLibrary
    rustc --edition 2021 --test native/src/routing.rs -o build/route-tests
    build/route-tests

## Java preparation milestone

The developer build keeps verified engine files in private app storage, separate from the chosen game folder. Removing the app removes this runtime cache. Play contacts GitHub for the [AngelAuraMC Android Java 21 archive](https://github.com/AngelAuraMC/angelauramc-openjdk-build/releases/tag/download_jre21). Fabric profiles additionally use [Fabric Meta](https://meta.fabricmc.net/) and [Fabric Maven](https://maven.fabricmc.net/). No account, folder URI, instance name, or local files are sent. The build pins the ARM64 and emulator x86_64 runtimes, Fabric Loader 0.20.1 and eight artifacts including the loader and intermediary. Imported profiles with another loader version remain unchanged.

This is a development candidate. Its release file identifies Java 21.0.1. Reassess the runtime version before running third-party code or shipping. The diagnostic starts a JVM in a separate Android process, reads back a result from VortexCheck and then retires that process. It does not install Minecraft, authenticate an account, or render gameplay. The optional online test downloads the actual runtime and Fabric artifacts into a temporary directory, verifies setup, then repeats using the cache.

    VORTEX_TEST_LIVE_JAVA=1 ANDROID_HOME=$HOME/Android/Sdk gradle :app:testDebugUnitTest --rerun-tasks

### Java client integration

This preview includes a temporary debug-only Microsoft device-code sign-in screen when explicitly enabled. The Play button runs the Java diagnostic when signed out. A successful diagnostic only proves that the runtime and selected loader start. A verified account and a real device are still needed to validate the game window, audio, input, world loading and performance.

The account verifier checks Minecraft Services entitlements and player profile. The client installer uses version 1.21.4 metadata and checks official downloads before use. The launcher hands a verified session to the private game process over a single-use Binder connection. No game files are part of the build.

The first launch stages the selected instance into private storage. Later launches reuse that working copy. Changes made directly in the selected folder after staging do not sync automatically. On return the launcher attempts to copy saves into a new folder under `minecraft/vortex-checkpoints`. Check that a recent checkpoint exists before clearing app data or uninstalling. Uninstalling deletes the private working copy.

### Credits

Runtime selection follows [Amethyst Android](https://github.com/AngelAuraMC/Amethyst-Android/blob/v3_openjdk/LICENSE) (LGPL v3) and the separate launcher approach documented by [Fold Craft Launcher](https://github.com/FCL-Team/FoldCraftLauncher) (GPL v3). The debug build uses the Android LWJGL 3.3.3 bindings, MobileGlues and OpenAL from [Amethyst revision b0c24f8](https://github.com/AngelAuraMC/Amethyst-Android/tree/b0c24f8b7646aeda6dba23bdbb1c71d778ef904f). The build checks Git blob IDs and sizes in `jvm/components.tsv` and includes available notices under `assets/licenses`. The original VortexMC EGL host implements the interface expected by those bindings. Fold Craft Launcher served as a reference only. Review the corresponding source and all redistribution obligations before providing an APK. The OpenJDK archive contains GPL v2 and the Classpath Exception for designated files. Extraction preserves its legal directory. The APK uses Apache Commons Compress and dependencies under Apache License 2.0 and XZ for Java 1.10 under 0BSD. Preserve upstream notices and review all dependencies before distribution.

## Source boundaries

The nested Cargo workspace does not change the root desktop build. The build script copies the Slint sources and fonts to Cargo's output directory, then applies library_ui.py and adapt.py to that copy. The native entry point reuses vx-world and the vx-ui-world rendering modules. The default Windmill Dusk wallpaper supplies both sky inputs for the preview. The launcher license and third-party notices remain at the repository root.

## Approved sequence

1. Foundation and local developer APK.
2. Instances, user-selected storage, duplication, imports and automatic engine selection.
3. Java runtime, Fabric and performance.
4. Native Horizon, Android-compatible mods and verified world transfers with backups.
5. Two fixed touch layouts, independent FPS and memory indicators, performance presets.
6. Content discovery, local management, downloads, logs, skins and statistics.
7. Polish and real-device testing.
8. Review every page and supply a developer-mode build for device testing.
9. Only after explicit approval, enforce Microsoft authentication and ownership, verify the release build and publish through the approved channels.

Keep desktop production untouched. No cloud account, AI features, telemetry, bundled game assets or public releases. Multiplayer and advanced input support are deferred.
