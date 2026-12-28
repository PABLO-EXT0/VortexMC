package space.vortexmc.android;

import android.app.Activity;
import android.content.Intent;
import android.content.pm.PackageInfo;
import android.content.pm.PackageManager;
import android.net.Uri;
import android.os.Build;
import android.widget.Toast;

import org.json.JSONObject;

import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.InputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.security.MessageDigest;
import java.util.Base64;
import java.util.Locale;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.function.Consumer;
import java.util.zip.ZipFile;

import org.bouncycastle.crypto.params.Ed25519PublicKeyParameters;
import org.bouncycastle.crypto.signers.Ed25519Signer;

/** Signed, stable-channel Android update feed. Debug builds never contact the feed. */
public final class AndroidUpdates {
    static final String FEED = "https://github.com/PABLO-EXT0/VortexMC-releases/releases/download/android-stable/update-android.json";
    static final String PUBLIC_KEY = "iTd8FgCbEXimze0Az/HGM6ZB/H3vlogAz6/GUTAfuvo=";
    private static final String PACKAGE = "space.vortexmc.android";
    private static final String REPO = "PABLO-EXT0/VortexMC-releases";
    private static final ExecutorService WORKER = Executors.newSingleThreadExecutor();

    private AndroidUpdates() {}

    /** Reports human-readable update status for the Panels tray and triggers release installer when available. */
    public static void checkStatus(Activity activity, Consumer<String> onStatus) {
        if (activity == null) return;
        if (BuildConfig.DEBUG || !BuildConfig.APPLICATION_ID.equals(PACKAGE)) {
            if (onStatus != null) onStatus.accept("Debug build (" + BuildConfig.VERSION_NAME + ") — manual APK install");
            return;
        }
        if (onStatus != null) onStatus.accept("Checking stable channel…");
        WORKER.execute(() -> {
            try {
                byte[] manifest = read(new URL(FEED));
                byte[] detached = read(new URL(FEED + ".sig"));
                if (!verify(manifest, detached)) {
                    if (onStatus != null) onStatus.accept("Update manifest signature invalid");
                    return;
                }
                Release release = Release.parse(new String(manifest, StandardCharsets.UTF_8));
                if (!release.validFor(activity)) {
                    if (onStatus != null) onStatus.accept("No matching update for this ABI");
                    return;
                }
                if (release.versionCode <= appVersion(activity)) {
                    if (onStatus != null) onStatus.accept("Up to date · v" + BuildConfig.VERSION_NAME);
                    return;
                }
                if (onStatus != null) onStatus.accept("Update available · v" + release.versionName);
                check(activity);
            } catch (Exception e) {
                if (onStatus != null) onStatus.accept("Update check failed (" + e.getClass().getSimpleName() + ")");
            }
        });
    }

    /** Checks the stable feed asynchronously, downloads and verifies an update, then opens installer UI. */
    public static void check(Activity activity) {
        if (activity == null || BuildConfig.DEBUG || !BuildConfig.APPLICATION_ID.equals(PACKAGE)) return;
        WORKER.execute(() -> {
            try {
                byte[] manifest = read(new URL(FEED));
                byte[] detached = read(new URL(FEED + ".sig"));
                if (!verify(manifest, detached)) throw new SecurityException("Update manifest signature invalid");
                Release release = Release.parse(new String(manifest, StandardCharsets.UTF_8));
                if (!release.validFor(activity)) throw new SecurityException("Update manifest does not match this install");
                if (release.versionCode <= appVersion(activity)) return;
                File apk = new File(activity.getCacheDir(), "updates/" + release.assetName);
                VerifiedDownload.fetch(new URL(release.url), apk, release.size, release.sha256);
                verifyInstalledCertificate(activity, release.certSha256);
                verifyApk(activity, apk, release);
                activity.runOnUiThread(() -> {
                    try {
                        new android.app.AlertDialog.Builder(activity)
                                .setTitle("VortexMC update available")
                                .setMessage("Version " + release.versionName + " has been downloaded and verified. Install it now?")
                                .setNegativeButton("Later", null)
                                .setPositiveButton("Install", (dialog, which) -> {
                                    try {
                                        Uri uri = androidx.core.content.FileProvider.getUriForFile(activity,
                                                activity.getPackageName() + ".updates", apk);
                                        Intent install = new Intent(Intent.ACTION_VIEW).setDataAndType(uri,
                                                "application/vnd.android.package-archive").addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
                                        activity.startActivity(install);
                                    } catch (Exception e) {
                                        Toast.makeText(activity, "Verified update is ready, but installer handoff is unavailable.", Toast.LENGTH_LONG).show();
                                    }
                                }).show();
                    } catch (Exception e) {
                        Toast.makeText(activity, "Verified update is ready, but installer handoff is unavailable.", Toast.LENGTH_LONG).show();
                    }
                });
            } catch (Exception e) {
                android.util.Log.w("AndroidUpdates", "Stable update check failed: " + e.getClass().getSimpleName());
            }
        });
    }

    static boolean verify(byte[] message, byte[] detached) throws Exception {
        try {
            byte[] key = Base64.getDecoder().decode(PUBLIC_KEY);
            if (key.length != Ed25519PublicKeyParameters.KEY_SIZE) return false;
            byte[] sig = Base64.getMimeDecoder().decode(detached);
            Ed25519Signer verifier = new Ed25519Signer();
            verifier.init(false, new Ed25519PublicKeyParameters(key, 0));
            verifier.update(message, 0, message.length);
            return verifier.verifySignature(sig);
        } catch (IllegalArgumentException e) { return false; }
    }

    static final class Release {
        final String packageName, abi, versionName, url, sha256, certSha256, assetName;
        final String channel;
        final long versionCode, size;
        final int schema;
        Release(JSONObject json) throws Exception {
            schema = json.getInt("schema"); channel = json.getString("channel");
            packageName = json.getString("packageName"); abi = json.getString("abi");
            versionName = json.getString("versionName"); url = json.getString("url");
            sha256 = json.getString("sha256").toLowerCase(Locale.ROOT);
            certSha256 = json.getString("certificateSha256").toLowerCase(Locale.ROOT);
            versionCode = json.getLong("versionCode"); size = json.getLong("size");
            assetName = json.getString("assetName");
        }
        boolean validFor(Activity activity) throws Exception {
            String abiNow = Build.SUPPORTED_ABIS.length == 0 ? "" : Build.SUPPORTED_ABIS[0];
            return validFor(abiNow);
        }
        boolean validFor(String abiNow) {
            String expected = "https://github.com/" + REPO + "/releases/download/android-v" + versionName + "/" + assetName;
            return schema == 1 && "android-stable".equals(channel)
                    && PACKAGE.equals(packageName) && abiNow.equals(abi) && versionCode > 0
                    && versionCode <= Integer.MAX_VALUE && size > 0 && size <= 1_500_000_000L
                    && sha256.matches("[0-9a-f]{64}") && certSha256.matches("[0-9a-f]{64}")
                    && versionName.matches("[0-9]+\\.[0-9]+\\.[0-9]+")
                    && assetName.equals("VortexMC-android-" + abi + "-v" + versionName + ".apk")
                    && expected.equals(url);
        }
        static Release parse(String json) throws Exception { return new Release(new JSONObject(json)); }
    }

    private static long appVersion(Activity a) throws Exception {
        PackageInfo p = a.getPackageManager().getPackageInfo(a.getPackageName(), 0);
        return Build.VERSION.SDK_INT >= 28 ? p.getLongVersionCode() : p.versionCode;
    }
    private static void verifyApk(Activity a, File apk, Release release) throws Exception {
        PackageManager pm = a.getPackageManager();
        PackageInfo info = pm.getPackageArchiveInfo(apk.getAbsolutePath(), Build.VERSION.SDK_INT >= 28
                ? PackageManager.GET_SIGNING_CERTIFICATES : PackageManager.GET_SIGNATURES);
        if (info == null || !PACKAGE.equals(info.packageName)
                || info.versionName == null || !release.versionName.equals(info.versionName)
                || (Build.VERSION.SDK_INT >= 28 ? info.getLongVersionCode() : info.versionCode) != release.versionCode)
            throw new SecurityException("APK package or version mismatch");
        android.content.pm.Signature[] certs = Build.VERSION.SDK_INT >= 28
                ? info.signingInfo.getApkContentsSigners() : info.signatures;
        if (certs == null || certs.length == 0 || !release.certSha256.equals(hex(MessageDigest.getInstance("SHA-256").digest(certs[0].toByteArray()))))
            throw new SecurityException("APK certificate mismatch");
        try (ZipFile zip = new ZipFile(apk)) {
            String libPrefix = "lib/" + release.abi + "/";
            boolean hasNativeLibrary = zip.stream().anyMatch(entry -> !entry.isDirectory() && entry.getName().startsWith(libPrefix));
            if (!hasNativeLibrary) throw new SecurityException("APK ABI mismatch");
        }
    }
    private static void verifyInstalledCertificate(Activity a, String expectedCert) throws Exception {
        PackageInfo installed = a.getPackageManager().getPackageInfo(a.getPackageName(), Build.VERSION.SDK_INT >= 28
                ? PackageManager.GET_SIGNING_CERTIFICATES : PackageManager.GET_SIGNATURES);
        android.content.pm.Signature[] current = Build.VERSION.SDK_INT >= 28
                ? installed.signingInfo.getApkContentsSigners() : installed.signatures;
        if (current == null || current.length == 0 || !expectedCert.equals(
                hex(MessageDigest.getInstance("SHA-256").digest(current[0].toByteArray()))))
            throw new SecurityException("Update signer differs from installed app");
    }
    private static byte[] read(URL url) throws Exception {
        URL current = url;
        for (int redirects = 0; redirects <= 4; redirects++) {
            if (!"https".equals(current.getProtocol()) || current.getUserInfo() != null
                    || !(current.getHost().equals("github.com") || current.getHost().equals("release-assets.githubusercontent.com")))
                throw new SecurityException("Unexpected feed host");
            HttpURLConnection c = (HttpURLConnection) current.openConnection(); c.setConnectTimeout(10000); c.setReadTimeout(15000);
            c.setInstanceFollowRedirects(false); c.setRequestProperty("User-Agent", "VortexMC-Android");
            try {
                int status = c.getResponseCode();
                if (status == 302 || status == 301 || status == 307 || status == 308) {
                    if (redirects == 4 || c.getHeaderField("Location") == null) throw new SecurityException("Invalid feed redirect");
                    current = new URL(current, c.getHeaderField("Location"));
                    continue;
                }
                if (status != HttpURLConnection.HTTP_OK) throw new SecurityException("Feed request failed");
                try (InputStream in = c.getInputStream(); ByteArrayOutputStream out = new ByteArrayOutputStream()) {
                    byte[] b = new byte[4096]; int n; while ((n = in.read(b)) != -1) { if (out.size() + n > 65536) throw new SecurityException("Feed is too large"); out.write(b, 0, n); }
                    return out.toByteArray();
                }
            } finally { c.disconnect(); }
        }
        throw new SecurityException("Too many feed redirects");
    }
    private static String hex(byte[] bytes) { StringBuilder b = new StringBuilder(); for (byte x : bytes) b.append(String.format(Locale.ROOT, "%02x", x & 255)); return b.toString(); }
}
