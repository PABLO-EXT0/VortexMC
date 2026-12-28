# Android updates

Android shares the VortexMC desktop release repository and Ed25519 public key. Its independent stable feed lives at
`https://github.com/PABLO-EXT0/VortexMC-releases/releases/download/android-stable/update-android.json`
with the detached signature at the same URL plus `.sig`. Desktop keeps its existing latest-release feed.

The debug package `space.vortexmc.android.dev` skips this feed and has no package installation permission. Release variants remain disabled. This directory contains no keystore, private signing material, release workflow or public feed.

For a separately approved stable ARM64 release, use the permanent Android app signing keystore to sign the APK for `space.vortexmc.android`. Keep a private backup of that keystore and its password. Android checks the app certificate during every upgrade. The Ed25519 feed key does not replace it.

In the protected release environment, supply the existing base64 Ed25519 seed through `UPDATE_SIGNING_KEY`. With Android build tools and Python cryptography available, use the following command on the already signed APK. Set the version and code to the APK's own values.

    python3 android/updates/generate_manifest.py --apk "$APK" --abi arm64-v8a --version "$VERSION" --version-code "$CODE" --output "$OUT/update-android.json"

The generator verifies the APK signature, package, ABI, versions and feed key before producing the manifest and signature. It does not upload anything. For an approved rollout the APK belongs at the exact versioned URL in the manifest. Both Android release tags must keep GitHub's latest-release flag off. The stable tag contains the matching JSON and signature pair. Use a single ARM64 manifest while x86_64 remains for emulator testing.

The launcher checks that the signed version code increases and verifies the downloaded APK against the manifest and the installed certificate. The user must confirm installation through Android. To test the release flow before rollout, use a staging release repository, a matched test keypair, and two sequentially signed test builds on a dedicated device.
