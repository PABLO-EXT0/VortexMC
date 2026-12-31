package space.vortexmc.android;

import android.content.Context;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

import java.io.BufferedInputStream;
import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.RandomAccessFile;
import java.net.HttpURLConnection;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.LinkOption;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;
import java.security.MessageDigest;
import java.security.NoSuchAlgorithmException;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.List;
import java.util.Locale;
import java.util.Set;
import java.util.zip.ZipEntry;
import java.util.zip.ZipFile;

/** Installs a constrained Modrinth .mrpack into an existing private Java instance. */
public final class ModrinthPack {
    private static final int MAX_INDEX = 4 * 1024 * 1024;
    private static final int MAX_ENTRIES = 10000;
    private static final long MAX_ENTRY = 512L * 1024 * 1024;
    private static final long MAX_TOTAL = 2L * 1024 * 1024 * 1024;
    private ModrinthPack() {}

    /** Validate, download and stage package contents before no-replace commit into an instance. */
    public static void install(Context context, File archive, File home) throws IOException {
        install(context, archive, home, new CatalogTransfer((label, done, total) -> {}));
    }
    static void install(Context context, File archive, File home, CatalogTransfer transfer) throws IOException {
        if (context == null || archive == null || home == null) throw new IllegalArgumentException("Context, pack and instance are required");
        Path root = safeHome(home);
        if (!archive.isFile() || Files.isSymbolicLink(archive.toPath())) throw new IOException("Unsafe Modrinth pack archive");
        Path stage = Files.createTempDirectory(root, ".mrpack-stage-");
        List<Path> created = new ArrayList<>();
        boolean installed = false;
        try {
            JSONObject index = readIndex(archive);
            validateIndex(index);
            Set<String> paths = new HashSet<>();
            extractOverrides(archive, stage, paths);
            JSONArray files = index.getJSONArray("files");
            for (int i = 0; i < files.length(); i++) {
                JSONObject item = files.getJSONObject(i);
                String path = cleanRelative(item.getString("path"));
                if (!paths.add(path)) throw new IOException("Duplicate path in Modrinth pack: " + path);
                String env = item.optJSONObject("env") == null ? "required" : item.optJSONObject("env").optString("client", "required");
                if ("unsupported".equals(env) || "optional".equals(env)) continue;
                downloadFile(item, stage.resolve(path), transfer, (i + 1) + "/" + files.length() + " · " + path);
            }
            transfer.check();
            commit(stage, root, created);
            installed = true;
        } catch (JSONException e) {
            throw new IOException("Invalid Modrinth pack index", e);
        } finally {
            if (!installed) for (int i = created.size() - 1; i >= 0; i--) Files.deleteIfExists(created.get(i));
            deleteTree(stage);
        }
    }

    /** Package-visible for deterministic, offline manifest tests. */
    static void validateIndex(JSONObject index) throws IOException {
        try {
            if (index.optInt("formatVersion", -1) != 1 || !"minecraft".equals(index.optString("game", "")))
                throw new IOException("Unsupported Modrinth pack format");
            JSONObject dependencies = index.getJSONObject("dependencies");
            String mc = dependencies.optString("minecraft", "");
            if (!mc.matches("[0-9A-Za-z._-]{1,64}") || mc.contains("..") || mc.startsWith("."))
                throw new IOException("Modrinth pack is missing a valid Minecraft version");
            if (!dependencies.optString("forge", "").isEmpty() || !dependencies.optString("neoforge", "").isEmpty())
                throw new IOException("Forge/NeoForge modpacks are not yet supported on Android.");
            JSONArray files = index.getJSONArray("files");
            if (files.length() > MAX_ENTRIES) throw new IOException("Modrinth pack contains too many files");
            Set<String> seen = new HashSet<>(); long total = 0;
            for (int i = 0; i < files.length(); i++) {
                JSONObject file = files.getJSONObject(i);
                String path = cleanRelative(file.getString("path"));
                if (!seen.add(path)) throw new IOException("Duplicate path in Modrinth pack");
                String env = file.optJSONObject("env") == null ? "required" : file.optJSONObject("env").optString("client", "required");
                if (!("required".equals(env) || "optional".equals(env) || "unsupported".equals(env))) throw new IOException("Invalid client environment");
                long size = file.optLong("fileSize", -1);
                if (size < 0 || size > MAX_ENTRY || (total += size) > MAX_TOTAL) throw new IOException("Modrinth pack exceeds supported download size");
                JSONObject hashes = file.getJSONObject("hashes");
                if (!hashes.optString("sha512", "").matches("(?i)[0-9a-f]{128}")) throw new IOException("Each pack file must have a SHA-512 hash");
                JSONArray urls = file.getJSONArray("downloads");
                if ("required".equals(env)) {
                    boolean trusted = false;
                    for (int j = 0; j < urls.length(); j++) if (trustedDownload(urls.optString(j, ""))) trusted = true;
                    if (!trusted) throw new IOException("Pack file has no trusted Modrinth CDN URL");
                    if (!path.startsWith("mods/") || !path.toLowerCase(Locale.ROOT).endsWith(".jar"))
                        throw new IOException("Downloaded pack files are restricted to mods/*.jar");
                }
            }
        } catch (JSONException e) { throw new IOException("Invalid Modrinth pack index", e); }
    }

    static String cleanRelative(String value) throws IOException {
        if (value == null || value.isEmpty() || value.length() > 240 || value.startsWith("/") || value.startsWith("\\") || value.indexOf('\\') >= 0 || value.indexOf('\0') >= 0 || value.indexOf(':') >= 0)
            throw new IOException("Unsafe path in Modrinth pack");
        String[] parts = value.split("/", -1);
        for (String part : parts) if (part.isEmpty() || ".".equals(part) || "..".equals(part)) throw new IOException("Unsafe path in Modrinth pack");
        String lower = value.toLowerCase(Locale.ROOT);
        if (lower.endsWith(".sh") || lower.endsWith(".bat") || lower.endsWith(".cmd") || lower.endsWith(".ps1") || lower.endsWith(".so") || lower.endsWith(".dll") || lower.endsWith(".dylib") || lower.endsWith(".exe"))
            throw new IOException("Executable content is not allowed in a Modrinth pack");
        return value;
    }

    private static JSONObject readIndex(File archive) throws IOException {
        try (ZipFile zip = new ZipFile(archive)) {
            ZipEntry entry = zip.getEntry("modrinth.index.json");
            if (entry == null || entry.isDirectory() || entry.getSize() < 1 || entry.getSize() > MAX_INDEX) throw new IOException("Missing or oversized modrinth.index.json");
            byte[] bytes = readBounded(zip.getInputStream(entry), MAX_INDEX);
            try { return new JSONObject(new String(bytes, StandardCharsets.UTF_8)); }
            catch (JSONException e) { throw new IOException("Invalid Modrinth pack index", e); }
        }
    }

    private static void extractOverrides(File archive, Path stage, Set<String> paths) throws IOException {
        rejectSymlinks(archive);
        long total = 0; int count = 0;
        try (ZipFile zip = new ZipFile(archive)) {
            java.util.Enumeration<? extends ZipEntry> entries = zip.entries();
            while (entries.hasMoreElements()) {
                ZipEntry entry = entries.nextElement(); String name = entry.getName();
                if (++count > MAX_ENTRIES + 2) throw new IOException("Modrinth pack has too many archive entries");
                if (entry.isDirectory() || "modrinth.index.json".equals(name)) continue;
                if (!name.startsWith("overrides/")) throw new IOException("Unexpected content outside Modrinth overrides");
                String relative = cleanRelative(name.substring("overrides/".length()));
                if (!paths.add(relative)) throw new IOException("Duplicate path in Modrinth pack");
                if (relative.startsWith("mods/") || relative.startsWith("libraries/") || relative.startsWith("versions/") || relative.startsWith("natives/"))
                    throw new IOException("Overrides may contain configuration and data only");
                long size = entry.getSize(); if (size < 0 || size > MAX_ENTRY || (total += size) > MAX_TOTAL) throw new IOException("Pack overrides exceed supported size");
                Path target = stage.resolve(relative).normalize(); if (!target.startsWith(stage)) throw new IOException("Unsafe override path");
                Files.createDirectories(target.getParent());
                try (InputStream in = zip.getInputStream(entry); FileOutputStream out = new FileOutputStream(target.toFile())) { copyBounded(in, out, size); }
            }
        }
    }

    private static void downloadFile(JSONObject item, Path destination, CatalogTransfer transfer, String label) throws IOException {
        JSONArray urls = item.optJSONArray("downloads"); String address = "";
        for (int i = 0; urls != null && i < urls.length(); i++) if (trustedDownload(urls.optString(i, ""))) { address = urls.optString(i); break; }
        if (address.isEmpty()) throw new IOException("No approved Modrinth download URL");
        URL url = new URL(address); HttpURLConnection connection = (HttpURLConnection) url.openConnection();
        connection.setInstanceFollowRedirects(false); connection.setConnectTimeout(15000); connection.setReadTimeout(30000);
        connection.setRequestProperty("User-Agent", "VortexMC/Android (Modrinth pack)");
        Files.createDirectories(destination.getParent());
        try {
            if (connection.getResponseCode() != HttpURLConnection.HTTP_OK) throw new IOException("Modrinth CDN request failed with HTTP " + connection.getResponseCode());
            MessageDigest digest = sha512(); long size = 0; long expected = item.getLong("fileSize");
            transfer.progress(label, 0, expected);
            try (InputStream in = new BufferedInputStream(connection.getInputStream()); FileOutputStream out = new FileOutputStream(destination.toFile())) {
                byte[] buffer = new byte[32768]; int n;
                while ((n = in.read(buffer)) != -1) { size += n; if (size > expected || size > MAX_ENTRY) throw new IOException("Modrinth file exceeded declared size"); digest.update(buffer, 0, n); out.write(buffer, 0, n); transfer.progress(label, size, expected); }
            }
            if (size != expected || !hex(digest.digest()).equalsIgnoreCase(item.getJSONObject("hashes").getString("sha512"))) throw new IOException("Modrinth file size or SHA-512 verification failed");
        } catch (JSONException e) { throw new IOException("Invalid Modrinth file metadata", e); }
        finally { connection.disconnect(); }
    }

    private static void commit(Path stage, Path root, List<Path> created) throws IOException {
        List<Path> staged = new ArrayList<>();
        try (java.util.stream.Stream<Path> stream = Files.walk(stage)) { stream.filter(Files::isRegularFile).forEach(staged::add); }
        staged.sort(java.util.Comparator.comparing(p -> stage.relativize(p).toString()));
        for (Path source : staged) {
            Path relative = stage.relativize(source); Path target = root.resolve(relative).normalize();
            if (!target.startsWith(root)) throw new IOException("Pack destination escaped instance");
            Path parent = target.getParent(); ensureSafeParents(root, parent);
            if (Files.exists(target, LinkOption.NOFOLLOW_LINKS))
                throw new IOException("Pack would overwrite or follow an existing instance path: " + relative);
            try { Files.move(source, target, StandardCopyOption.ATOMIC_MOVE); }
            catch (java.nio.file.AtomicMoveNotSupportedException e) { throw new IOException("Atomic pack installation unavailable", e); }
            created.add(target);
        }
    }

    private static void ensureSafeParents(Path root, Path parent) throws IOException {
        Path base = root.toRealPath(); Path relative = base.relativize(parent.toAbsolutePath().normalize()); Path cursor = base;
        for (Path part : relative) {
            cursor = cursor.resolve(part);
            if (Files.exists(cursor, LinkOption.NOFOLLOW_LINKS)) {
                if (Files.isSymbolicLink(cursor) || !Files.isDirectory(cursor, LinkOption.NOFOLLOW_LINKS) || !cursor.toRealPath().startsWith(base))
                    throw new IOException("Unsafe existing directory in pack destination");
            } else Files.createDirectory(cursor);
        }
    }

    /** Inspect central-directory Unix mode bits; ZipEntry does not expose symlink attributes. */
    private static void rejectSymlinks(File archive) throws IOException {
        try (RandomAccessFile file = new RandomAccessFile(archive, "r")) {
            long length = file.length(); int tailLength = (int) Math.min(length, 65557);
            byte[] tail = new byte[tailLength]; file.seek(length - tailLength); file.readFully(tail);
            int eocd = -1;
            for (int i = tail.length - 22; i >= 0; i--) if (le32(tail, i) == 0x06054b50L) { eocd = i; break; }
            if (eocd < 0) throw new IOException("Invalid Modrinth ZIP archive");
            long centralOffset = le32(tail, eocd + 16); int count = le16(tail, eocd + 10);
            if (count > MAX_ENTRIES + 2) throw new IOException("Modrinth pack has too many archive entries");
            file.seek(centralOffset);
            for (int i = 0; i < count; i++) {
                byte[] header = new byte[46]; file.readFully(header);
                if (le32(header, 0) != 0x02014b50L) throw new IOException("Invalid Modrinth ZIP directory");
                int madeBy = le16(header, 4), nameLength = le16(header, 28), extraLength = le16(header, 30), commentLength = le16(header, 32);
                long external = le32(header, 38); int mode = (int) (external >>> 16);
                if ((madeBy >>> 8) == 3 && (mode & 0170000) == 0120000) throw new IOException("Symbolic links are not allowed in Modrinth packs");
                file.seek(file.getFilePointer() + nameLength + extraLength + commentLength);
            }
        } catch (java.io.EOFException e) { throw new IOException("Invalid Modrinth ZIP directory", e); }
    }
    private static int le16(byte[] b, int p) { return (b[p] & 255) | ((b[p + 1] & 255) << 8); }
    private static long le32(byte[] b, int p) { return ((long) le16(b, p)) | (((long) le16(b, p + 2)) << 16); }

    private static boolean trustedDownload(String value) {
        try { URL u = new URL(value); return "https".equalsIgnoreCase(u.getProtocol()) && "cdn.modrinth.com".equalsIgnoreCase(u.getHost()) && u.getUserInfo() == null && (u.getPort() == -1 || u.getPort() == 443) && u.getPath().startsWith("/data/"); }
        catch (Exception e) { return false; }
    }
    private static Path safeHome(File home) throws IOException {
        if (Files.isSymbolicLink(home.toPath()) || !home.isDirectory()) throw new IOException("Unsafe private instance home");
        return home.getCanonicalFile().toPath();
    }
    private static byte[] readBounded(InputStream in, int max) throws IOException { try (InputStream input = in; java.io.ByteArrayOutputStream out = new java.io.ByteArrayOutputStream()) { byte[] b = new byte[8192]; int n; while ((n=input.read(b))!=-1) { if (out.size()+n > max) throw new IOException("Modrinth index is too large"); out.write(b,0,n); } return out.toByteArray(); } }
    private static void copyBounded(InputStream in, FileOutputStream out, long expected) throws IOException { byte[] b=new byte[8192]; long nTotal=0; int n; while((n=in.read(b))!=-1){nTotal+=n;if(nTotal>expected || nTotal>MAX_ENTRY)throw new IOException("Override expanded beyond declared size");out.write(b,0,n);} if(nTotal!=expected)throw new IOException("Override size mismatch"); }
    private static void deleteTree(Path path) { if (path == null || !Files.exists(path, LinkOption.NOFOLLOW_LINKS)) return; try (java.util.stream.Stream<Path> s=Files.walk(path)) { s.sorted(java.util.Comparator.reverseOrder()).forEach(p->{try{Files.deleteIfExists(p);}catch(IOException ignored){}}); } catch(IOException ignored){} }
    private static MessageDigest sha512() { try { return MessageDigest.getInstance("SHA-512"); } catch (NoSuchAlgorithmException e) { throw new AssertionError(e); } }
    private static String hex(byte[] b) { StringBuilder s=new StringBuilder(); for(byte x:b)s.append(String.format(Locale.ROOT,"%02x",x&255)); return s.toString(); }
}
