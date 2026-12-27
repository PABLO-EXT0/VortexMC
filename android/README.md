# VortexMC Android – developer preview

The 0.3.1 developer build uses Android NativeActivity, Rust and Slint. Home and Instances share a local folder library. Android grants access through its system folder picker. The app requests Internet access for user-initiated runtime preparation. No broad storage permission is requested. Play selects the engine from metadata. Gameplay, accounts and content discovery remain pending. No game files or user data are included.

## Build locally on Linux

Use JDK 17, Gradle 8.9, Android SDK platform 35, build tools 34 and 36, NDK r30, Python 3, Rust and the appropriate Android Rust target. The build reads ANDROID_HOME (default ~/Android/Sdk) and ANDROID_NDK_HOME (default /opt/android-ndk). Run these commands from the android directory.

    ./build-debug.sh
    ./build-debug.sh x86_64

The first command produces build/VortexMC-0.3.1-dev-arm64-v8a.apk for Android 12+ ARM64 phones. The second produces a separate emulator APK. Each build validates the debug signature and native library. Release variants are disabled. The Android debug workflow verifies both architectures on GitHub Actions. It has read-only repository access and does not upload APKs, signing keys or test data.

## Check the preview

1. Install the matching developer APK. Open VortexMC in landscape. A fresh library starts empty.
2. On Home tap **Choose folder**. Create a dedicated subfolder in Documents, select it and grant access. Android remembers this location. Switching folders leaves the old files in place.
3. Use **New instance** to create a Fabric, Vanilla or Horizon profile. Close the app completely, reopen it and verify the same profile on Home and Instances.
4. In Instances select a profile and duplicate it. Check the two folders have distinct IDs and independent game data. Copies need enough free space for the whole instance.
5. Use **Import folder** and select one unpacked VortexMC, Prism Launcher or MultiMC instance directory. Include instance.json for VortexMC or instance.cfg and mmc-pack.json for Prism or MultiMC. The importer copies the source into the selected library. Archives and launcher-wide batch transfers are deferred.
6. On ARM64, tap Play for Vanilla or Fabric 1.21.4 to prepare Java 21. The initial download requires Internet access. The launcher checks Java in a private process and, for a Fabric profile, loads the entry class without invoking Minecraft. Horizon and other versions remain unavailable. Report the Android version and device alongside any issue.

7. On Player, check the signed-out state and Catalog message. Import a local 64 × 64 classic PNG, toggle the front and back views, then reopen the app. The image stays in private storage and never updates a Microsoft profile.

Run the provider and routing checks locally from this directory.

    ANDROID_HOME=$HOME/Android/Sdk gradle :app:testDebugUnitTest
    rustc --edition 2021 --test native/src/routing.rs -o build/route-tests
    build/route-tests

## Java preparation milestone

The 0.3.1 preview keeps verified engine files in private app storage, separate from the chosen game folder. Removing the app removes this runtime cache. Play contacts GitHub for the [AngelAuraMC Android Java 21 archive](https://github.com/AngelAuraMC/angelauramc-openjdk-build/releases/tag/download_jre21). Fabric profiles additionally use [Fabric Meta](https://meta.fabricmc.net/) and [Fabric Maven](https://maven.fabricmc.net/). No account, folder URI, instance name, or local files are sent. The build pins the ARM64 and emulator x86_64 runtimes, Fabric Loader 0.20.1 and eight artifacts including the loader and intermediary. Imported profiles with another loader version remain unchanged.

This is a development candidate. Its release file identifies Java 21.0.1. Reassess the runtime version before running third-party code or shipping. The diagnostic starts a JVM in a separate Android process, reads back a result from VortexCheck and then retires that process. It does not install Minecraft, authenticate an account, or render gameplay. The optional online test downloads the actual runtime and Fabric artifacts into a temporary directory, verifies setup, then repeats using the cache.

    VORTEX_TEST_LIVE_JAVA=1 ANDROID_HOME=$HOME/Android/Sdk gradle :app:testDebugUnitTest --rerun-tasks

### Credits

Runtime selection follows [Amethyst Android](https://github.com/AngelAuraMC/Amethyst-Android/blob/v3_openjdk/LICENSE) (LGPL v3) and the separate launcher approach documented by [Fold Craft Launcher](https://github.com/FCL-Team/FoldCraftLauncher) (GPL v3). Neither launcher's code is bundled. The OpenJDK archive contains GPL v2 and the Classpath Exception for designated files. Extraction preserves its legal directory. The APK uses Apache Commons Compress and dependencies under Apache License 2.0 and XZ for Java 1.10 under 0BSD. Preserve upstream notices and review all dependencies before distribution.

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
