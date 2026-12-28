package space.vortexmc.android;

import org.junit.Test;
import org.junit.runner.RunWith;
import org.robolectric.RobolectricTestRunner;
import org.robolectric.annotation.Config;

import java.nio.charset.StandardCharsets;
import java.util.Base64;

import static org.junit.Assert.*;

@RunWith(RobolectricTestRunner.class)
@Config(sdk = 35)
public final class AndroidUpdatesTest {
    private static String repeat(char c, int n) { StringBuilder s = new StringBuilder(n); for (int i = 0; i < n; i++) s.append(c); return s.toString(); }
    private static String manifest(String pkg, String abi, String name, String url) {
        return "{" +
                "\"schema\":1," +
                "\"channel\":\"android-stable\"," +
                "\"packageName\":\"" + pkg + "\"," +
                "\"abi\":\"" + abi + "\"," +
                "\"versionName\":\"1.2.3\"," +
                "\"versionCode\":12," +
                "\"url\":\"" + url + "\"," +
                "\"assetName\":\"" + name + "\"," +
                "\"size\":12345," +
                "\"sha256\":\"" + repeat('a', 64) + "\"," +
                "\"certificateSha256\":\"" + repeat('b', 64) + "\"}";
    }

    private static String url(String abi) {
        String name = "VortexMC-android-" + abi + "-v1.2.3.apk";
        return "https://github.com/PABLO-EXT0/VortexMC-releases/releases/download/android-v1.2.3/" + name;
    }

    @Test public void acceptsMatchingStableReleaseMetadata() throws Exception {
        String asset = "VortexMC-android-arm64-v8a-v1.2.3.apk";
        AndroidUpdates.Release r = AndroidUpdates.Release.parse(manifest("space.vortexmc.android", "arm64-v8a", asset, url("arm64-v8a")));
        assertTrue(r.validFor("arm64-v8a"));
        assertFalse(r.validFor("x86_64"));
    }

    @Test public void rejectsPackageAbiAndAssetMismatches() throws Exception {
        String goodAsset = "VortexMC-android-arm64-v8a-v1.2.3.apk";
        assertFalse(AndroidUpdates.Release.parse(manifest("space.vortexmc.android.dev", "arm64-v8a", goodAsset, url("arm64-v8a"))).validFor("arm64-v8a"));
        assertFalse(AndroidUpdates.Release.parse(manifest("space.vortexmc.android", "arm64-v8a", goodAsset, url("x86_64"))).validFor("arm64-v8a"));
        assertFalse(AndroidUpdates.Release.parse(manifest("space.vortexmc.android", "x86_64", "other.apk", url("x86_64"))).validFor("x86_64"));
    }

    @Test public void rejectsMalformedVersionAndDigest() throws Exception {
        String input = manifest("space.vortexmc.android", "arm64-v8a", "VortexMC-android-arm64-v8a-v1.2.3.apk", url("arm64-v8a"))
                .replace("1.2.3", "1.2-beta").replace(repeat('a', 64), "bad");
        assertFalse(AndroidUpdates.Release.parse(input).validFor("arm64-v8a"));
    }

    @Test public void rejectsInvalidDetachedSignature() throws Exception {
        assertFalse(AndroidUpdates.verify("signed feed".getBytes(StandardCharsets.UTF_8),
                Base64.getEncoder().encode(new byte[64])));
    }

    @Test public void requiresStableSchemaAndChannel() throws Exception {
        String base = manifest("space.vortexmc.android", "arm64-v8a",
                "VortexMC-android-arm64-v8a-v1.2.3.apk", url("arm64-v8a"));
        assertFalse(AndroidUpdates.Release.parse(base.replace("\"schema\":1", "\"schema\":2")).validFor("arm64-v8a"));
        assertFalse(AndroidUpdates.Release.parse(base.replace("android-stable", "android-preview")).validFor("arm64-v8a"));
    }
}
