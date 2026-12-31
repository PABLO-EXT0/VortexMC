package space.vortexmc.android;

import java.io.*;
import java.net.HttpURLConnection;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.nio.file.AtomicMoveNotSupportedException;
import java.nio.file.Files;
import java.nio.file.StandardCopyOption;
import java.security.MessageDigest;
import java.security.NoSuchAlgorithmException;
import java.util.Locale;
import org.json.*;

/** Dynamic Maven resolution and integrity checks for Fabric and Quilt loader libraries. */
final class FabricLibraries {
    static final String VERSION = "0.20.1";
    private static final int CONNECT_TIMEOUT_MS = 15_000;
    private static final int READ_TIMEOUT_MS = 30_000;
    private static final int MAX_SIDECAR_BYTES = 255;
    private static final long MAX_JAR_BYTES = 64L * 1024 * 1024;
    private static final String[] APPROVED_ORIGINS = {
        "https://maven.fabricmc.net/",
        "https://maven.quiltmc.org/repository/release/",
        "https://libraries.minecraft.net/",
        "https://repo1.maven.org/maven2/",
    };

    private static String relPath(String coord) throws IOException {
        if (coord == null || coord.isEmpty()) throw new IOException("Empty loader library coordinate");
        int at = coord.indexOf('@');
        String stripped = at >= 0 ? coord.substring(0, at) : coord;
        String[] parts = stripped.split(":");
        if (parts.length < 3) throw new IOException("Invalid loader library coordinate: " + coord);
        for (int i = 0; i < 3; i++) {
            if (parts[i].isEmpty() || parts[i].contains("..") || parts[i].indexOf('/') >= 0 || parts[i].indexOf('\\') >= 0) {
                throw new IOException("Unsafe loader library coordinate: " + coord);
            }
        }
        String group = parts[0];
        String artifact = parts[1];
        String version = parts[2];
        String classifier = parts.length > 3 && !parts[3].isEmpty() ? parts[3] : null;
        if (classifier != null && (classifier.contains("..") || classifier.indexOf('/') >= 0 || classifier.indexOf('\\') >= 0)) {
            throw new IOException("Unsafe loader library classifier: " + coord);
        }
        return group.replace('.', '/') + "/" + artifact + "/" + version + "/" + artifact + "-" + version
                + (classifier != null ? "-" + classifier : "") + ".jar";
    }

    private static String baseUrl(JSONObject libEntry) throws IOException {
        String base = libEntry.optString("url", "https://maven.fabricmc.net/").trim();
        if (base.isEmpty()) base = "https://maven.fabricmc.net/";
        if (!base.endsWith("/")) base = base + "/";
        for (String origin : APPROVED_ORIGINS) {
            if (base.startsWith(origin)) {
                URL parsed = new URL(base);
                if (!"https".equalsIgnoreCase(parsed.getProtocol())
                        || parsed.getUserInfo() != null
                        || (parsed.getPort() != -1 && parsed.getPort() != 443)
                        || base.contains("..")) {
                    throw new IOException("Untrusted loader Maven host: " + base);
                }
                return base;
            }
        }
        throw new IOException("Untrusted loader Maven host: " + base);
    }

    static void install(File root, JSONObject profile) throws Exception {
        JSONArray libs = profile.getJSONArray("libraries");
        if (libs.length() == 0) throw new IOException("Unexpected empty loader profile.");
        for (int i = 0; i < libs.length(); i++) {
            JSONObject entry = libs.getJSONObject(i);
            String coord = entry.getString("name");
            String rel = relPath(coord);
            String base = baseUrl(entry);
            String urlStr = base + rel;
            File jar = new File(root, rel);

            String sha256 = entry.optString("sha256", "").trim().toLowerCase(Locale.ROOT);
            long size = entry.optLong("size", -1L);
            if (sha256.matches("[0-9a-f]{64}") && size > 0) {
                if (base.startsWith("https://maven.fabricmc.net/")) {
                    VerifiedDownload.fetch(new URL(urlStr), jar, size, sha256);
                } else {
                    if (jar.isFile() && jar.length() == size && sha256.equals(hashFile(jar, "SHA-256"))) {
                        continue;
                    }
                    downloadJar(new URL(urlStr), jar, size, "SHA-256", sha256);
                }
                continue;
            }

            String algo = "SHA-256";
            String expected = fetchChecksum(urlStr + ".sha256", 64);
            if (expected == null) {
                algo = "SHA-1";
                expected = fetchChecksum(urlStr + ".sha1", 40);
            }
            if (jar.isFile() && jar.length() > 0) {
                if (expected == null || expected.equals(hashFile(jar, algo))) {
                    continue;
                }
            }
            downloadJar(new URL(urlStr), jar, -1L, expected != null ? algo : null, expected);
        }
    }

    private static String fetchChecksum(String urlStr, int expectedHexLength) throws IOException {
        HttpURLConnection conn = (HttpURLConnection) new URL(urlStr).openConnection();
        conn.setInstanceFollowRedirects(false);
        conn.setConnectTimeout(CONNECT_TIMEOUT_MS);
        conn.setReadTimeout(READ_TIMEOUT_MS);
        conn.setRequestProperty("User-Agent", "VortexMC-Android");
        try {
            int status = conn.getResponseCode();
            if (status == HttpURLConnection.HTTP_NOT_FOUND) return null;
            if (status != HttpURLConnection.HTTP_OK) {
                throw new IOException("Checksum fetch failed with HTTP " + status + " for " + urlStr);
            }
            try (InputStream in = new BufferedInputStream(conn.getInputStream());
                 ByteArrayOutputStream out = new ByteArrayOutputStream()) {
                byte[] buf = new byte[128];
                int n;
                while ((n = in.read(buf)) != -1) {
                    if (out.size() + n > MAX_SIDECAR_BYTES) {
                        throw new IOException("Checksum sidecar too large: " + urlStr);
                    }
                    out.write(buf, 0, n);
                }
                String text = new String(out.toByteArray(), StandardCharsets.US_ASCII).trim();
                int space = text.indexOf(' ');
                if (space > 0) text = text.substring(0, space);
                int tab = text.indexOf('\t');
                if (tab > 0) text = text.substring(0, tab);
                text = text.trim().toLowerCase(Locale.ROOT);
                if (!text.matches("[0-9a-f]{" + expectedHexLength + "}")) {
                    throw new IOException("Invalid checksum sidecar for " + urlStr);
                }
                return text;
            }
        } finally {
            conn.disconnect();
        }
    }

    private static void downloadJar(URL url, File destination, long expectedSize,
                                    String algorithm, String expectedHash) throws IOException {
        File parent = destination.getAbsoluteFile().getParentFile();
        if (parent == null || (!parent.isDirectory() && !parent.mkdirs())) {
            throw new IOException("Cannot create library directory");
        }
        File temp = File.createTempFile(".vortex-lib-", ".tmp", parent);
        boolean installed = false;
        HttpURLConnection conn = (HttpURLConnection) url.openConnection();
        conn.setInstanceFollowRedirects(false);
        conn.setConnectTimeout(CONNECT_TIMEOUT_MS);
        conn.setReadTimeout(READ_TIMEOUT_MS);
        conn.setRequestProperty("User-Agent", "VortexMC-Android");
        try {
            int status = conn.getResponseCode();
            if (status != HttpURLConnection.HTTP_OK) {
                throw new IOException("Library download failed with HTTP " + status + " for " + url);
            }
            MessageDigest digest = algorithm != null ? digestFor(algorithm) : null;
            long count = 0;
            try (InputStream in = new BufferedInputStream(conn.getInputStream());
                 BufferedOutputStream out = new BufferedOutputStream(new FileOutputStream(temp))) {
                byte[] buf = new byte[32 * 1024];
                int n;
                while ((n = in.read(buf)) != -1) {
                    count += n;
                    if (expectedSize > 0 && count > expectedSize) {
                        throw new IOException("Library exceeded expected size: " + url);
                    }
                    if (count > MAX_JAR_BYTES) {
                        throw new IOException("Library exceeded maximum allowed size: " + url);
                    }
                    if (digest != null) digest.update(buf, 0, n);
                    out.write(buf, 0, n);
                }
            }
            if (count == 0 || (expectedSize > 0 && count != expectedSize)) {
                throw new IOException("Library size mismatch: " + url);
            }
            if (digest != null && !expectedHash.equals(hex(digest.digest()))) {
                throw new IOException("Library " + algorithm + " mismatch: " + url);
            }
            try {
                Files.move(temp.toPath(), destination.toPath(),
                        StandardCopyOption.ATOMIC_MOVE, StandardCopyOption.REPLACE_EXISTING);
            } catch (AtomicMoveNotSupportedException e) {
                Files.move(temp.toPath(), destination.toPath(), StandardCopyOption.REPLACE_EXISTING);
            }
            installed = true;
        } finally {
            conn.disconnect();
            if (!installed && temp.exists()) temp.delete();
        }
    }

    private static String hashFile(File file, String algorithm) throws IOException {
        MessageDigest digest = digestFor(algorithm);
        try (InputStream in = new BufferedInputStream(new FileInputStream(file))) {
            byte[] buf = new byte[32 * 1024];
            int n;
            while ((n = in.read(buf)) != -1) digest.update(buf, 0, n);
        }
        return hex(digest.digest());
    }

    private static MessageDigest digestFor(String algorithm) {
        try {
            return MessageDigest.getInstance(algorithm);
        } catch (NoSuchAlgorithmException e) {
            throw new AssertionError(algorithm + " unavailable", e);
        }
    }

    private static String hex(byte[] bytes) {
        StringBuilder out = new StringBuilder(bytes.length * 2);
        for (byte b : bytes) out.append(String.format(Locale.ROOT, "%02x", b & 0xff));
        return out.toString();
    }

    static void verifyCache(File root, JSONObject profile) throws IOException {
        JSONArray libs = profile == null ? null : profile.optJSONArray("libraries");
        if (libs == null || libs.length() == 0) {
            throw new IOException("Reconnect to install or repair loader.");
        }
        for (int i = 0; i < libs.length(); i++) {
            JSONObject entry = libs.optJSONObject(i);
            String coord = entry == null ? "" : entry.optString("name", "");
            File jar = new File(root, relPath(coord));
            if (!jar.isFile() || jar.length() <= 0) {
                throw new IOException("Reconnect to install or repair loader.");
            }
        }
    }

    static String classPath(File root) throws IOException {
        File runtimeRoot = root.getParentFile();
        if (runtimeRoot != null) {
            File[] jsons = runtimeRoot.listFiles((d, name) -> (name.startsWith("fabric-") || name.startsWith("quilt-")) && name.endsWith(".json"));
            if (jsons != null && jsons.length > 0) {
                java.util.Arrays.sort(jsons);
                try {
                    String raw = new String(Files.readAllBytes(jsons[jsons.length - 1].toPath()), StandardCharsets.UTF_8);
                    return classPath(root, new JSONObject(raw));
                } catch (JSONException ignored) { }
            }
        }
        throw new IOException("Incomplete loader cache");
    }

    static String classPath(File root, JSONObject profile) throws IOException {
        JSONArray libs = profile == null ? null : profile.optJSONArray("libraries");
        if (libs == null || libs.length() == 0) {
            throw new IOException("Incomplete loader cache");
        }
        StringBuilder paths = new StringBuilder();
        for (int i = 0; i < libs.length(); i++) {
            JSONObject entry = libs.optJSONObject(i);
            String coord = entry == null ? "" : entry.optString("name", "");
            File jar = new File(root, relPath(coord));
            if (!jar.isFile() || jar.length() <= 0) throw new IOException("Incomplete loader cache");
            paths.append(File.pathSeparator).append(jar.getAbsolutePath());
        }
        return paths.toString();
    }

    static boolean overrides(File library, JSONObject profile) {
        if (library == null || profile == null) return false;
        JSONArray libs = profile.optJSONArray("libraries");
        if (libs == null) return false;
        String normalized = library.getPath().replace('\\', '/');
        for (int i = 0; i < libs.length(); i++) {
            JSONObject entry = libs.optJSONObject(i);
            String coord = entry == null ? "" : entry.optString("name", "");
            int at = coord.indexOf('@');
            String stripped = at >= 0 ? coord.substring(0, at) : coord;
            String[] parts = stripped.split(":");
            if (parts.length < 2) continue;
            String prefix = "/" + parts[0].replace('.', '/') + "/" + parts[1] + "/";
            if (normalized.contains(prefix)) return true;
        }
        return false;
    }
}
