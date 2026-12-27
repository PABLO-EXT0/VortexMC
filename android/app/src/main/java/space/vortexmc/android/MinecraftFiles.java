package space.vortexmc.android;

import org.json.JSONArray;
import org.json.JSONObject;
import java.io.*;
import java.net.*;
import java.nio.file.AtomicMoveNotSupportedException;
import java.nio.file.Files;
import java.nio.file.StandardCopyOption;
import java.security.MessageDigest;
import java.util.*;

/** Resolves Mojang's official 1.21.4 files into a local Java instance directory. */
public final class MinecraftFiles {
    public static final String VERSION = "1.21.4";
    /** SHA-1 embedded in Mojang's official version_manifest_v2 entry for 1.21.4. */
    public static final String VERSION_JSON_SHA1 = "a3bcba436caa849622fd7e1e5b89489ed6c9ac63";
    private static final String VERSION_JSON_URL = "https://piston-meta.mojang.com/v1/packages/" + VERSION_JSON_SHA1 + "/1.21.4.json";
    private static final String[] HOSTS = {"piston-data.mojang.com", "piston-meta.mojang.com", "resources.download.minecraft.net", "libraries.minecraft.net", "launcher.mojang.com", "launchermeta.mojang.com"};
    private static final long MAX_METADATA = 16L << 20, MAX_INDEX = 32L << 20, MAX_OBJECT = 512L << 20;
    private MinecraftFiles() {}

    /** Downloads official 1.21.4 metadata and files. Entitlement is checked by the caller. */
    public static Installation install(File root) throws Exception {
        if (root == null) throw new IllegalArgumentException("Instance root is required");
        File base = root.getCanonicalFile(); ensureDirectory(base);
        byte[] bytes = fetchMetadata(new URL(VERSION_JSON_URL), VERSION_JSON_SHA1, MAX_METADATA);
        File metadata = new File(base, VERSION_JSON_SHA1 + ".json");
        if (!metadata.isFile() || !VERSION_JSON_SHA1.equals(hash(metadata))) {
            File tmp = File.createTempFile("metadata-", ".tmp", base);
            try {
                Files.write(tmp.toPath(), bytes);
                Files.move(tmp.toPath(), metadata.toPath(), StandardCopyOption.ATOMIC_MOVE, StandardCopyOption.REPLACE_EXISTING);
            } finally { Files.deleteIfExists(tmp.toPath()); }
        }
        JSONObject version = new JSONObject(new String(bytes, "UTF-8"));
        if (!VERSION.equals(version.optString("id"))) throw new IOException("Unexpected Minecraft metadata version");
        return resolve(base, version);
    }

    /** Downloads and verifies client, assets, and the Android-applicable library classpath. */
    public static Installation resolve(File root, JSONObject version) throws Exception {
        return resolve(root, version, false);
    }

    static Installation cached(File root, MinecraftSession session) throws Exception {
        if (!MinecraftSession.canPlayOffline(session)) throw new SecurityException("Verify Minecraft ownership first.");
        File metadata = new File(root, VERSION_JSON_SHA1 + ".json");
        if (!metadata.isFile() || metadata.length() > MAX_METADATA || !VERSION_JSON_SHA1.equals(hash(metadata)))
            throw new IOException("Connect once to install Minecraft 1.21.4.");
        return resolve(root, new JSONObject(new String(Files.readAllBytes(metadata.toPath()), "UTF-8")), true);
    }

    private static Installation resolve(File root, JSONObject version, boolean offline) throws Exception {
        if (root == null || version == null) throw new IllegalArgumentException("Root and version metadata are required");
        if (!VERSION.equals(version.optString("id"))) throw new IOException("Only Minecraft 1.21.4 is supported");
        File base = root.getCanonicalFile(); ensureDirectory(base);
        JSONObject downloads = version.getJSONObject("downloads"), ci = downloads.getJSONObject("client");
        File client = new File(base, "versions/1.21.4/1.21.4.jar");
        fetchArtifact(offline, ci.getString("url"), client, ci.getLong("size"), ci.getString("sha1"), 512L << 20);

        JSONObject ai = version.getJSONObject("assetIndex"); String indexId = ai.getString("id");
        if (!indexId.matches("[A-Za-z0-9._-]{1,128}")) throw new IOException("Invalid asset index id");
        File indexFile = new File(base, "assets/indexes/" + indexId + ".json");
        fetchArtifact(offline, ai.getString("url"), indexFile, ai.getLong("size"), ai.getString("sha1"), MAX_INDEX);
        JSONObject objects = new JSONObject(new String(Files.readAllBytes(indexFile.toPath()), "UTF-8")).getJSONObject("objects");
        long total = 0;
        for (Iterator<String> it = objects.keys(); it.hasNext();) {
            JSONObject object = objects.getJSONObject(it.next()); String sha = object.getString("hash").toLowerCase(Locale.ROOT); long size = object.getLong("size");
            if (!sha.matches("[0-9a-f]{40}") || size < 0 || size > MAX_OBJECT) throw new IOException("Invalid asset object metadata");
            total = Math.addExact(total, size); if (total > (8L << 30)) throw new IOException("Asset index exceeds supported size");
            String prefix = sha.substring(0, 2);
            fetchArtifact(offline, "https://resources.download.minecraft.net/" + prefix + "/" + sha,
                    new File(base, "assets/objects/" + prefix + "/" + sha), size, sha, MAX_OBJECT);
        }

        List<File> libraries = new ArrayList<>(); JSONArray entries = version.optJSONArray("libraries");
        if (entries != null) for (int i = 0; i < entries.length(); i++) {
            JSONObject library = entries.getJSONObject(i);
            if (!applies(library.optJSONArray("rules")) || isLwjgl(library.optString("name", ""))) continue;
            JSONObject all = library.optJSONObject("downloads"); JSONObject artifact = all == null ? null : all.optJSONObject("artifact");
            if (artifact == null) continue; // Omit native classifiers; the app supplies Android natives.
            File dest = safeChild(new File(base, "libraries"), artifact.getString("path"));
            fetchArtifact(offline, artifact.getString("url"), dest, artifact.getLong("size"), artifact.getString("sha1"), 256L << 20);
            libraries.add(dest);
        }
        return new Installation(client, new File(base, "assets"), Collections.unmodifiableList(libraries), indexId);
    }

    public static final class Installation {
        public final File client, assets;
        public final List<File> libraries;
        public final String assetIndex;
        Installation(File client, File assets, List<File> libraries, String assetIndex) {
            this.client = client; this.assets = assets; this.libraries = libraries; this.assetIndex = assetIndex;
        }
    }

    private static boolean applies(JSONArray rules) throws Exception {
        if (rules == null || rules.length() == 0) return true;
        boolean allowed = false;
        for (int i = 0; i < rules.length(); i++) {
            JSONObject rule = rules.getJSONObject(i), os = rule.optJSONObject("os");
            // A rule naming a desktop OS is not applicable to Android, even though Android
            // uses a Linux kernel. The Android engine provides its own platform libraries.
            boolean match = os == null || !os.has("name");
            JSONObject features = rule.optJSONObject("features"); if (features != null && features.length() != 0) match = false;
            if (match) allowed = "allow".equals(rule.optString("action"));
        }
        return allowed;
    }
    private static boolean isLwjgl(String coordinate) {
        String n = coordinate.toLowerCase(Locale.ROOT);
        return n.startsWith("org.lwjgl:") || n.startsWith("org.lwjgl.") || n.contains(":lwjgl-");
    }
    private static File safeChild(File parent, String relative) throws IOException {
        if (relative == null || relative.isEmpty() || relative.startsWith("/") || relative.contains("\\")) throw new IOException("Invalid artifact path");
        File p = parent.getCanonicalFile(), child = new File(p, relative).getCanonicalFile();
        if (!child.toPath().startsWith(p.toPath())) throw new IOException("Artifact path escapes instance"); return child;
    }
    private static void ensureDirectory(File dir) throws IOException {
        if ((!dir.isDirectory() && !dir.mkdirs()) || !dir.isDirectory()) throw new IOException("Cannot create Minecraft instance directory");
    }
    private static void fetchArtifact(boolean offline, String address, File dest, long size, String sha1, long maximum) throws Exception {
        if (size < 0 || size > maximum) throw new IOException("Artifact exceeds supported size");
        URL url = checkedUrl(address); String expected = normalizeSha1(sha1);
        if (dest.isFile() && dest.length() == size && expected.equals(hash(dest))) return;
        if (offline) throw new IOException("Missing or damaged game file. Reconnect to repair the instance.");
        File parent = dest.getCanonicalFile().getParentFile(); ensureDirectory(parent);
        File temporary = File.createTempFile(".vortex-mc-", ".part", parent); boolean installed = false;
        try {
            String actual = download(url, temporary, size); if (!expected.equals(actual)) throw new IOException("Official Minecraft artifact SHA-1 mismatch");
            try { Files.move(temporary.toPath(), dest.toPath(), StandardCopyOption.ATOMIC_MOVE, StandardCopyOption.REPLACE_EXISTING); }
            catch (AtomicMoveNotSupportedException e) { throw new IOException("Atomic artifact install unavailable", e); }
            installed = true;
        } finally { if (!installed) Files.deleteIfExists(temporary.toPath()); }
    }
    private static byte[] fetchMetadata(URL url, String sha, long maximum) throws Exception {
        checkedUrl(url.toString()); HttpURLConnection c = (HttpURLConnection) url.openConnection(); configure(c);
        try {
            if (c.getResponseCode() != 200) throw new IOException("Minecraft metadata request failed");
            ByteArrayOutputStream out = new ByteArrayOutputStream();
            try (InputStream in = new BufferedInputStream(c.getInputStream())) {
                byte[] b = new byte[32768]; int n; while ((n = in.read(b)) != -1) { if ((long) out.size() + n > maximum) throw new IOException("Minecraft metadata too large"); out.write(b, 0, n); }
            }
            byte[] result = out.toByteArray(); if (!normalizeSha1(sha).equals(hash(result))) throw new IOException("Official version manifest SHA-1 mismatch"); return result;
        } finally { c.disconnect(); }
    }
    private static String download(URL url, File temp, long size) throws Exception {
        HttpURLConnection c = (HttpURLConnection) url.openConnection(); configure(c);
        try {
            if (c.getResponseCode() != 200) throw new IOException("Minecraft artifact request failed with HTTP " + c.getResponseCode());
            MessageDigest digest = MessageDigest.getInstance("SHA-1"); long count = 0;
            try (InputStream in = new BufferedInputStream(c.getInputStream()); BufferedOutputStream out = new BufferedOutputStream(new FileOutputStream(temp))) {
                byte[] b = new byte[32768]; int n; while ((n = in.read(b)) != -1) { count += n; if (count > size) throw new IOException("Minecraft artifact exceeds expected size"); digest.update(b, 0, n); out.write(b, 0, n); }
            }
            if (count != size) throw new IOException("Minecraft artifact size mismatch"); return hex(digest.digest());
        } finally { c.disconnect(); }
    }
    private static void configure(HttpURLConnection c) { c.setConnectTimeout(15000); c.setReadTimeout(30000); c.setInstanceFollowRedirects(false); c.setRequestProperty("User-Agent", "VortexMC-Android"); }
    private static URL checkedUrl(String value) throws Exception {
        URL u = new URL(value); boolean ok = false; for (String host : HOSTS) if (host.equalsIgnoreCase(u.getHost())) ok = true;
        if (!"https".equalsIgnoreCase(u.getProtocol()) || !ok || u.getUserInfo() != null || (u.getPort() != -1 && u.getPort() != 443)) throw new IOException("Minecraft URL is not an approved HTTPS source"); return u;
    }
    private static String normalizeSha1(String s) throws IOException { if (s == null || !s.matches("(?i)[0-9a-f]{40}")) throw new IOException("Invalid official SHA-1"); return s.toLowerCase(Locale.ROOT); }
    private static String hash(File file) throws Exception { MessageDigest d = MessageDigest.getInstance("SHA-1"); try (InputStream in = new BufferedInputStream(new FileInputStream(file))) { byte[] b = new byte[32768]; int n; while ((n = in.read(b)) != -1) d.update(b, 0, n); } return hex(d.digest()); }
    private static String hash(byte[] bytes) throws Exception { return hex(MessageDigest.getInstance("SHA-1").digest(bytes)); }
    private static String hex(byte[] bytes) { StringBuilder s = new StringBuilder(); for (byte b : bytes) s.append(String.format(Locale.ROOT, "%02x", b & 255)); return s.toString(); }
}
