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
    private static final String MANIFEST_URL = "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";
    private static final long MANIFEST_CACHE_TTL_MS = 6L * 60L * 60L * 1000L;
    private static final List<String> FALLBACK_VERSIONS = Collections.unmodifiableList(Arrays.asList(
            "1.21.5", "1.21.4", "1.21.1", "1.20.6", "1.20.4", "1.20.1", "1.19.4", "1.19.2", "1.18.2", "1.16.5"));
    private static final String[] HOSTS = {"piston-data.mojang.com", "piston-meta.mojang.com", "resources.download.minecraft.net", "libraries.minecraft.net", "launcher.mojang.com", "launchermeta.mojang.com"};
    private static final long MAX_METADATA = 16L << 20, MAX_INDEX = 32L << 20, MAX_OBJECT = 512L << 20;
    private static final int ASSET_WORKERS = 8;
    private static final long REQUEST_PACING_MS = 25;
    private static long nextRequestAt;
    private MinecraftFiles() {}

    static boolean isValidVersionId(String id) {
        return id != null && id.matches("[0-9A-Za-z._-]{1,64}") && !id.startsWith(".") && !id.contains("..");
    }

    /** Returns available LWJGL 3 Minecraft versions (1.13+ releases, optionally 2024+ snapshots). */
    public static List<String> listAvailableVersions(File cacheFile, boolean includeSnapshots) {
        byte[] manifestBytes = null;
        if (cacheFile != null && cacheFile.isFile() && cacheFile.length() <= MAX_METADATA
                && (System.currentTimeMillis() - cacheFile.lastModified()) < MANIFEST_CACHE_TTL_MS) {
            try {
                manifestBytes = Files.readAllBytes(cacheFile.toPath());
            } catch (IOException ignored) {}
        }
        if (manifestBytes == null) {
            try {
                manifestBytes = fetchUnpinnedMetadata(new URL(MANIFEST_URL), MAX_METADATA);
                if (cacheFile != null) {
                    try {
                        File parent = cacheFile.getCanonicalFile().getParentFile();
                        if (parent != null) ensureDirectory(parent);
                        File tmp = File.createTempFile("manifest-", ".tmp", parent);
                        try {
                            Files.write(tmp.toPath(), manifestBytes);
                            Files.move(tmp.toPath(), cacheFile.toPath(), StandardCopyOption.ATOMIC_MOVE, StandardCopyOption.REPLACE_EXISTING);
                        } finally {
                            Files.deleteIfExists(tmp.toPath());
                        }
                    } catch (IOException ignored) {}
                }
            } catch (Exception ignored) {
                if (cacheFile != null && cacheFile.isFile() && cacheFile.length() <= MAX_METADATA) {
                    try {
                        manifestBytes = Files.readAllBytes(cacheFile.toPath());
                    } catch (IOException ignored2) {}
                }
            }
        }
        if (manifestBytes != null) {
            try {
                JSONArray versions = new JSONObject(new String(manifestBytes, "UTF-8")).getJSONArray("versions");
                List<String> result = new ArrayList<>();
                for (int i = 0; i < versions.length(); i++) {
                    JSONObject entry = versions.getJSONObject(i);
                    String id = entry.optString("id", "");
                    String type = entry.optString("type", "");
                    String releaseTime = entry.optString("releaseTime", "");
                    if (!isValidVersionId(id)) continue;
                    boolean keepRelease = "release".equals(type) && releaseTime.compareTo("2018-07-18T00:00:00") >= 0;
                    boolean keepSnapshot = includeSnapshots && "snapshot".equals(type) && releaseTime.compareTo("2024-01-01T00:00:00") >= 0;
                    if (keepRelease || keepSnapshot) {
                        result.add(id);
                    }
                }
                if (!result.isEmpty()) return Collections.unmodifiableList(result);
            } catch (Exception ignored) {}
        }
        return FALLBACK_VERSIONS;
    }

    /** Monotonic installation progress. Cancellation is checked before every network attempt. */
    public interface Progress {
        void update(String stage, int done, int total, long bytes, long totalBytes);
        boolean cancelled();
    }

    /** Downloads official 1.21.4 metadata and files. Entitlement is checked by the caller. */
    public static Installation install(File root) throws Exception {
        return install(root, VERSION, null);
    }

    public static Installation install(File root, Progress progress) throws Exception {
        return install(root, VERSION, progress);
    }

    public static Installation install(File root, String versionId, Progress progress) throws Exception {
        if (root == null) throw new IllegalArgumentException("Instance root is required");
        String target = (versionId == null || versionId.trim().isEmpty()) ? VERSION : versionId.trim();
        if (!isValidVersionId(target)) {
            throw new IOException("Unsupported Minecraft version format: " + target);
        }
        File base = root.getCanonicalFile(); ensureDirectory(base);
        checkCancelled(progress);
        String expectedSha = VERSION.equals(target) ? VERSION_JSON_SHA1 : null;
        String metaUrl = VERSION.equals(target) ? VERSION_JSON_URL : null;
        if (expectedSha == null) {
            report(progress, "Fetching Minecraft " + target + " manifest", 0, 1, 0, 0);
            byte[] manifestBytes = fetchUnpinnedMetadata(new URL(MANIFEST_URL), MAX_METADATA);
            JSONArray versions = new JSONObject(new String(manifestBytes, "UTF-8")).getJSONArray("versions");
            for (int i = 0; i < versions.length(); i++) {
                JSONObject entry = versions.getJSONObject(i);
                if (target.equals(entry.optString("id"))) {
                    expectedSha = normalizeSha1(entry.getString("sha1"));
                    metaUrl = entry.getString("url");
                    break;
                }
            }
            if (expectedSha == null || metaUrl == null) {
                throw new IOException("Minecraft version " + target + " was not found in Mojang's manifest.");
            }
        }
        File metadata = new File(base, expectedSha + ".json");
        byte[] bytes;
        if (metadata.isFile() && metadata.length() <= MAX_METADATA && expectedSha.equals(hash(metadata))) {
            bytes = Files.readAllBytes(metadata.toPath());
        } else {
            bytes = fetchMetadata(new URL(metaUrl), expectedSha, MAX_METADATA);
            File tmp = File.createTempFile("metadata-", ".tmp", base);
            try {
                Files.write(tmp.toPath(), bytes);
                Files.move(tmp.toPath(), metadata.toPath(), StandardCopyOption.ATOMIC_MOVE, StandardCopyOption.REPLACE_EXISTING);
            } finally { Files.deleteIfExists(tmp.toPath()); }
        }
        Files.write(new File(base, target + ".sha1").toPath(), expectedSha.getBytes("UTF-8"));
        JSONObject version = new JSONObject(new String(bytes, "UTF-8"));
        if (!target.equals(version.optString("id"))) throw new IOException("Unexpected Minecraft metadata version");
        return resolveVersion(base, version, false, progress);
    }

    /** Downloads and verifies client, assets, and the Android-applicable library classpath. */
    public static Installation resolve(File root, JSONObject version) throws Exception {
        return resolve(root, version, false);
    }

    static Installation resolve(File root, JSONObject version, Progress progress) throws Exception {
        return resolve(root, version, false, progress);
    }

    static Installation cached(File root, MinecraftSession session) throws Exception {
        return cached(root, VERSION, session, null);
    }

    static Installation cached(File root, MinecraftSession session, Progress progress) throws Exception {
        return cached(root, VERSION, session, progress);
    }

    static Installation cached(File root, String versionId, MinecraftSession session, Progress progress) throws Exception {
        if (!MinecraftSession.canPlayOffline(session)) throw new SecurityException("Verify Minecraft ownership first.");
        String target = (versionId == null || versionId.trim().isEmpty()) ? VERSION : versionId.trim();
        if (!isValidVersionId(target)) throw new IOException("Unsupported Minecraft version format: " + target);
        String expectedSha = VERSION.equals(target) ? VERSION_JSON_SHA1 : null;
        if (expectedSha == null) {
            File pointer = new File(root, target + ".sha1");
            if (pointer.isFile() && pointer.length() <= 128) {
                String raw = new String(Files.readAllBytes(pointer.toPath()), "UTF-8").trim().toLowerCase(Locale.ROOT);
                if (raw.matches("[0-9a-f]{40}")) expectedSha = raw;
            }
        }
        File metadata = expectedSha == null ? null : new File(root, expectedSha + ".json");
        if (metadata == null || !metadata.isFile() || metadata.length() > MAX_METADATA || !expectedSha.equals(hash(metadata)))
            throw new IOException("Connect once to install Minecraft " + target + ".");
        return resolveVersion(root, new JSONObject(new String(Files.readAllBytes(metadata.toPath()), "UTF-8")), true, progress);
    }

    private static Installation resolve(File root, JSONObject version, boolean offline) throws Exception {
        return resolve(root, version, offline, null);
    }

    private static Installation resolve(File root, JSONObject version, boolean offline, Progress progress) throws Exception {
        if (root == null || version == null) throw new IllegalArgumentException("Root and version metadata are required");
        return resolveVersion(root, version, offline, progress);
    }

    private static Installation resolveVersion(File root, JSONObject version, boolean offline, Progress progress) throws Exception {
        if (root == null || version == null) throw new IllegalArgumentException("Root and version metadata are required");
        String id = version.optString("id");
        if (!isValidVersionId(id)) throw new IOException("Unsupported Minecraft version id");
        File base = root.getCanonicalFile(); ensureDirectory(base);
        List<Artifact> audit = new ArrayList<>();
        JSONObject downloads = version.getJSONObject("downloads"), ci = downloads.getJSONObject("client");
        File client = new File(base, "versions/" + id + "/" + id + ".jar");
        report(progress,"Preparing client",0,1,0,ci.getLong("size"));
        fetchArtifact(offline, ci.getString("url"), client, ci.getLong("size"), ci.getString("sha1"), 512L << 20, progress);
        report(progress,"Client ready",1,1,ci.getLong("size"),ci.getLong("size"));
        audit.add(new Artifact(client, ci.getLong("size"), ci.getString("sha1")));

        JSONObject ai = version.getJSONObject("assetIndex"); String indexId = ai.getString("id");
        if (!indexId.matches("[A-Za-z0-9._-]{1,128}")) throw new IOException("Invalid asset index id");
        File indexFile = new File(base, "assets/indexes/" + indexId + ".json");
        report(progress,"Preparing asset index",0,1,0,ai.getLong("size"));
        fetchArtifact(offline, ai.getString("url"), indexFile, ai.getLong("size"), ai.getString("sha1"), MAX_INDEX, progress);
        report(progress,"Asset index ready",1,1,ai.getLong("size"),ai.getLong("size"));
        audit.add(new Artifact(indexFile, ai.getLong("size"), ai.getString("sha1")));
        JSONObject objects = new JSONObject(new String(Files.readAllBytes(indexFile.toPath()), "UTF-8")).getJSONObject("objects");
        long total = 0;
        LinkedHashMap<String, Artifact> assets = new LinkedHashMap<>();
        for (Iterator<String> it = objects.keys(); it.hasNext();) {
            JSONObject object = objects.getJSONObject(it.next()); String sha = object.getString("hash").toLowerCase(Locale.ROOT); long size = object.getLong("size");
            if (!sha.matches("[0-9a-f]{40}") || size < 0 || size > MAX_OBJECT) throw new IOException("Invalid asset object metadata");
            total = Math.addExact(total, size); if (total > (8L << 30)) throw new IOException("Asset index exceeds supported size");
            String prefix = sha.substring(0, 2);
            File assetFile = new File(base, "assets/objects/" + prefix + "/" + sha);
            if (assets.containsKey(sha) && assets.get(sha).size != size) throw new IOException("Conflicting asset sizes");
            assets.putIfAbsent(sha, new Artifact(assetFile, size, sha, "https://resources.download.minecraft.net/" + prefix + "/" + sha));
        }
        downloadBatch(assets.values(), offline, progress, "Preparing assets");
        audit.addAll(assets.values());

        List<Artifact> libFiles = new ArrayList<>();
        List<File> libraries = new ArrayList<>(); JSONArray entries = version.optJSONArray("libraries");
        if (entries != null) for (int i = 0; i < entries.length(); i++) {
            JSONObject library = entries.getJSONObject(i);
            if (!applies(library.optJSONArray("rules")) || isLwjgl(library.optString("name", ""))) continue;
            JSONObject all = library.optJSONObject("downloads"); JSONObject artifact = all == null ? null : all.optJSONObject("artifact");
            if (artifact == null) continue; // Omit native classifiers; the app supplies Android natives.
            File dest = safeChild(new File(base, "libraries"), artifact.getString("path"));
            checkedUrl(artifact.getString("url"));
            long length = artifact.getLong("size");
            if (length < 0 || length > (256L << 20)) throw new IOException("Invalid library size");
            libFiles.add(new Artifact(dest, length, artifact.getString("sha1"), artifact.getString("url")));
            libraries.add(dest);
            audit.add(new Artifact(dest, artifact.getLong("size"), artifact.getString("sha1")));
        }
        downloadBatch(libFiles, offline, progress, "Preparing libraries");
        long checked = 0, auditBytes = sumSizes(audit);
        int processed = 0;
        report(progress, "Verifying files", 0, audit.size(), 0, auditBytes);
        for (Artifact artifact : audit) {
            checkCancelled(progress);
            verify(artifact);
            checked += artifact.size;
            report(progress, "Verifying files", ++processed, audit.size(), checked, auditBytes);
        }
        report(progress, "Ready", audit.size(), audit.size(), sumSizes(audit), sumSizes(audit));
        JSONObject javaVersion = version.optJSONObject("javaVersion");
        int javaMajor = javaVersion != null ? javaVersion.optInt("majorVersion", 8) : 8;
        String mainClass = version.optString("mainClass", "net.minecraft.client.main.Main");
        if (mainClass.isEmpty()) mainClass = "net.minecraft.client.main.Main";
        return new Installation(client, new File(base, "assets"), Collections.unmodifiableList(libraries), indexId, javaMajor, mainClass, id);
    }

    private static final class Artifact {
        final File file; final long size; final String sha1; final String url;
        Artifact(File file, long size, String sha1) { this(file, size, sha1, null); }
        Artifact(File file, long size, String sha1, String url) { this.file=file; this.size=size; this.sha1=sha1; this.url=url; }
    }

    private static long sumSizes(Collection<Artifact> artifacts) throws IOException {
        long n=0; for (Artifact a:artifacts) try { n=Math.addExact(n,a.size); } catch (ArithmeticException e) { throw new IOException("Asset size overflow",e); } return n;
    }

    private static void downloadBatch(Collection<Artifact> files, boolean offline, Progress progress,
                                      String stage) throws Exception {
        long totalBytes = sumSizes(files);
        List<Artifact> missing = new ArrayList<>();
        class Totals {
            long bytes;
            int done;
            final java.util.Map<Artifact, Long> pending = new java.util.IdentityHashMap<>();
            synchronized void add(Artifact file) {
                pending.remove(file);
                bytes += file.size;
                done++;
                publish();
            }
            synchronized void received(Artifact file, long count) {
                pending.put(file, count);
                publish();
            }
            private void publish() {
                long current = bytes;
                for (long n : pending.values()) current += n;
                report(progress, stage, done, files.size(), current, totalBytes);
            }
        }
        Totals totals = new Totals();
        report(progress, stage, 0, files.size(), 0, totalBytes);
        for (Artifact file : files) {
            checkCancelled(progress);
            if (isVerified(file)) totals.add(file);
            else if (offline) throw new IOException("Missing or damaged game file. Reconnect to repair the instance.");
            else missing.add(file);
        }
        // Absolute per-file byte counts replace previous attempts rather than double-count retries.
        DownloadBatch.run(missing, ASSET_WORKERS, progress, file ->
                fetchArtifact(false, file.url, file.file, file.size, file.sha1, MAX_OBJECT, new Progress() {
                    public void update(String name, int done, int total, long bytes, long size) {
                        totals.received(file, bytes);
                    }
                    public boolean cancelled() { return progress != null && progress.cancelled(); }
                }), totals::add);
    }

    private static boolean isVerified(Artifact a) throws Exception {
        return a.file.isFile() && a.file.length()==a.size && normalizeSha1(a.sha1).equals(hash(a.file));
    }
    private static void verify(Artifact a) throws Exception {
        if (!isVerified(a)) throw new IOException("Minecraft integrity audit failed for " + a.file.getName());
    }
    private static void checkCancelled(Progress p) throws IOException { if (Thread.currentThread().isInterrupted() || (p!=null && p.cancelled())) throw new IOException("Minecraft download cancelled"); }
    private static void report(Progress p,String stage,int done,int total,long bytes,long totalBytes) { if (p!=null) p.update(stage,done,total,bytes,totalBytes); }

    public static final class Installation {
        public final File client, assets;
        public final List<File> libraries;
        public final String assetIndex;
        public final int javaMajor;
        public final String mainClass;
        public final String versionId;

        Installation(File client, File assets, List<File> libraries, String assetIndex) {
            this(client, assets, libraries, assetIndex, 21, "net.minecraft.client.main.Main", VERSION);
        }

        Installation(File client, File assets, List<File> libraries, String assetIndex,
                     int javaMajor, String mainClass, String versionId) {
            this.client = client;
            this.assets = assets;
            this.libraries = libraries;
            this.assetIndex = assetIndex;
            this.javaMajor = javaMajor;
            this.mainClass = mainClass;
            this.versionId = versionId;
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
        fetchArtifact(offline,address,dest,size,sha1,maximum,null);
    }
    private static void fetchArtifact(boolean offline, String address, File dest, long size, String sha1, long maximum, Progress progress) throws Exception {
        if (size < 0 || size > maximum) throw new IOException("Artifact exceeds supported size");
        URL url = checkedUrl(address); String expected = normalizeSha1(sha1);
        if (dest.isFile() && dest.length() == size && expected.equals(hash(dest))) return;
        if (offline) throw new IOException("Missing or damaged game file. Reconnect to repair the instance.");
        File parent = dest.getCanonicalFile().getParentFile(); ensureDirectory(parent);
        File temporary = File.createTempFile(".vortex-mc-", ".part", parent); boolean installed = false;
        try {
            String actual = null;
            for (int attempt=0;attempt<5;attempt++) {
                checkCancelled(progress);
                try {
                    actual = download(url, temporary, size, progress);
                    if (!expected.equals(actual))
                        throw new RetryableDownloadException("Official Minecraft artifact SHA-1 mismatch", 0);
                    break;
                } catch (IOException failure) {
                    if (attempt == 4 || !retryable(failure)) throw failure;
                    long retryAfter = failure instanceof RetryableDownloadException
                            ? ((RetryableDownloadException) failure).retryAfterMs : 0;
                    if (retryAfter > 30000) throw new IOException("Rate limited. Try again later.");
                    long wait = Math.max(retryAfter, 500L << attempt);
                    while (wait > 0) {
                        checkCancelled(progress);
                        Thread.sleep(Math.min(100, wait));
                        wait -= 100;
                    }
                }
            }
            checkCancelled(progress);
            if (!expected.equals(actual)) throw new IOException("Official Minecraft artifact SHA-1 mismatch");
            try { Files.move(temporary.toPath(), dest.toPath(), StandardCopyOption.ATOMIC_MOVE, StandardCopyOption.REPLACE_EXISTING); }
            catch (AtomicMoveNotSupportedException e) { throw new IOException("Atomic artifact install unavailable", e); }
            installed = true;
        } finally { if (!installed) Files.deleteIfExists(temporary.toPath()); }
    }
    private static byte[] fetchUnpinnedMetadata(URL url, long maximum) throws Exception {
        checkedUrl(url.toString()); HttpURLConnection c = (HttpURLConnection) url.openConnection(); configure(c);
        try {
            if (c.getResponseCode() != 200) throw new IOException("Minecraft manifest request failed");
            ByteArrayOutputStream out = new ByteArrayOutputStream();
            try (InputStream in = new BufferedInputStream(c.getInputStream())) {
                byte[] b = new byte[32768]; int n; while ((n = in.read(b)) != -1) { if ((long) out.size() + n > maximum) throw new IOException("Minecraft manifest too large"); out.write(b, 0, n); }
            }
            return out.toByteArray();
        } finally { c.disconnect(); }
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
    private static String download(URL url, File temp, long size, Progress progress) throws Exception {
        paceRequest();
        HttpURLConnection c = (HttpURLConnection) url.openConnection(); configure(c);
        try {
            int status=c.getResponseCode(); if (status != 200) { IOException failure=new IOException("Minecraft artifact request failed with HTTP " + status); if(status==429 || status>=500) failure=new RetryableDownloadException(failure.getMessage(), retryAfter(c)); throw failure; }
            MessageDigest digest = MessageDigest.getInstance("SHA-1"); long count = 0;
            try (InputStream in = new BufferedInputStream(c.getInputStream()); BufferedOutputStream out = new BufferedOutputStream(new FileOutputStream(temp))) {
                byte[] b = new byte[32768]; int n; while ((n = in.read(b)) != -1) { checkCancelled(progress); count += n; if (count > size) throw new IOException("Minecraft artifact exceeds expected size"); digest.update(b, 0, n); out.write(b, 0, n); if(progress!=null) progress.update("Downloading files",0,1,count,size); }
            }
            if (count != size) throw new RetryableDownloadException("Minecraft artifact size mismatch", 0); return hex(digest.digest());
        } finally { c.disconnect(); }
    }
    private static boolean retryable(IOException e) { return e instanceof RetryableDownloadException || e instanceof SocketTimeoutException || e instanceof SocketException || e instanceof EOFException; }
    private static long retryAfter(HttpURLConnection c) {
        String value=c.getHeaderField("Retry-After"); if(value==null) return 0;
        try { return Math.max(0,Long.parseLong(value.trim())*1000L); }
        catch(NumberFormatException ignored) { try { return Math.max(0,Date.parse(value)-System.currentTimeMillis()); } catch(Exception invalid) { return 0; } }
    }
    private static final class RetryableDownloadException extends IOException { final long retryAfterMs; RetryableDownloadException(String message,long delay) { super(message); retryAfterMs=delay; } }
    private static synchronized void paceRequest() throws InterruptedException { long now=System.nanoTime()/1000000L, wait=nextRequestAt-now; if(wait>0) Thread.sleep(wait); nextRequestAt=System.nanoTime()/1000000L+REQUEST_PACING_MS; }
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
