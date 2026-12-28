package space.vortexmc.android;

import android.content.Context;
import android.net.Uri;

import org.json.JSONException;
import org.json.JSONObject;

import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileInputStream;
import java.io.IOException;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.LinkOption;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;
import java.util.ArrayList;
import java.util.Collections;
import java.util.Comparator;
import java.util.List;
import java.util.Locale;
import java.util.regex.Pattern;
import java.util.jar.JarEntry;
import java.util.jar.JarFile;

/** Imports and manages locally selected, client-compatible Fabric mod jars. */
public final class FabricMods {
    private static final long MAX_JAR_BYTES = 64L * 1024 * 1024;
    private static final long MAX_EXPANDED_BYTES = 512L * 1024 * 1024;
    private static final int MAX_ENTRIES = 4096;
    private static final int MAX_MANIFEST_BYTES = 256 * 1024;
    private static final Pattern ID = Pattern.compile("[a-z0-9][a-z0-9_.*-]{0,63}");
    private static final Object LOCK = new Object();

    private FabricMods() {}

    public static final class Mod {
        public final String id;
        public final String name;
        public final String version;
        public final boolean enabled;
        public final File file;

        private Mod(String id, String name, String version, boolean enabled, File file) {
            this.id = id; this.name = name; this.version = version; this.enabled = enabled; this.file = file;
        }
    }

    /** Copies a SAF or file-picker URI to private app storage after validating the complete jar. */
    public static Mod importJar(Context context, Uri uri, File home) throws IOException {
        if (context == null || uri == null || home == null) throw new IllegalArgumentException("Context, selected jar and instance home are required");
        synchronized (LOCK) {
            File directory = modsDirectory(home);
            File stage = File.createTempFile(".fabric-mod-", ".part", directory);
            boolean installed = false;
            try {
                try (InputStream input = openSelected(context, uri)) {
                    copyBounded(input, stage);
                }
                Mod metadata = inspect(stage);
                for (Mod existing : list(home))
                    if (existing.id.equals(metadata.id)) throw new IOException("A mod with id " + metadata.id + " is already installed");
                File destination = new File(directory, metadata.id + ".jar");
                if (existsNoFollow(destination.toPath()))
                    throw new IOException("A mod with id " + metadata.id + " is already installed");
                try {
                    Files.move(stage.toPath(), destination.toPath(), StandardCopyOption.ATOMIC_MOVE);
                } catch (java.nio.file.AtomicMoveNotSupportedException e) {
                    throw new IOException("Atomic mod installation is unavailable", e);
                }
                installed = true;
                return new Mod(metadata.id, metadata.name, metadata.version, true, destination);
            } finally {
                if (!installed) Files.deleteIfExists(stage.toPath());
            }
        }
    }

    /** Lists installed jars, rejecting unexpected links or non-private storage. */
    public static List<Mod> list(File home) throws IOException {
        File directory = modsDirectory(home);
        File[] files = directory.listFiles();
        if (files == null) return Collections.emptyList();
        List<Mod> result = new ArrayList<>();
        for (File file : files) {
            if (Files.isSymbolicLink(file.toPath())) throw new IOException("Symbolic link in Fabric mod storage");
            String name = file.getName();
            boolean enabled = name.endsWith(".jar");
            if (!enabled && !name.endsWith(".jar.disabled")) continue;
            if (!file.isFile()) throw new IOException("Unexpected item in Fabric mod storage");
            Mod parsed = inspect(file);
            for (Mod previous : result) if (previous.id.equals(parsed.id))
                throw new IOException("Duplicate Fabric mod id in private storage: " + parsed.id);
            result.add(new Mod(parsed.id, parsed.name, parsed.version, enabled, file));
        }
        result.sort(Comparator.comparing(mod -> mod.id));
        return result;
    }

    /** Enables or disables an installed mod by changing only its private filename. */
    public static Mod setEnabled(File home, String id, boolean enabled) throws IOException {
        if (home == null || id == null || !ID.matcher(id).matches()) throw new IllegalArgumentException("Invalid Fabric mod id");
        synchronized (LOCK) {
            File directory = modsDirectory(home);
            File source = null;
            for (Mod candidate : list(home)) if (candidate.id.equals(id)) {
                if (source != null) throw new IOException("Duplicate Fabric mod id in private storage: " + id);
                source = candidate.file;
            }
            if (source == null) throw new IOException("Installed Fabric mod not found");
            boolean currentlyEnabled = source.getName().endsWith(".jar");
            if (currentlyEnabled == enabled) return toEnabled(inspect(source), enabled, source);
            String baseName = source.getName().endsWith(".jar.disabled")
                    ? source.getName().substring(0, source.getName().length() - ".disabled".length())
                    : source.getName();
            File target = new File(directory, enabled ? baseName : baseName + ".disabled");
            if (Files.isSymbolicLink(target.toPath())) throw new IOException("Symbolic links are not allowed in Fabric mod storage");
            if (!currentlyEnabled && enabled && !baseName.endsWith(".jar"))
                throw new IOException("Disabled mod has an invalid filename");
            Mod metadata = inspect(source);
            if (!id.equals(metadata.id)) throw new IOException("Mod filename does not match its Fabric id");
            if (existsNoFollow(target.toPath())) throw new IOException("Target mod filename already exists");
            try {
                Files.move(source.toPath(), target.toPath(), StandardCopyOption.ATOMIC_MOVE);
            } catch (java.nio.file.AtomicMoveNotSupportedException e) {
                throw new IOException("Atomic mod toggle is unavailable", e);
            }
            return toEnabled(metadata, enabled, target);
        }
    }

    public static File modsDirectory(File home) throws IOException {
        if (home == null) throw new IllegalArgumentException("Instance home is required");
        File root = home.getCanonicalFile();
        if (!root.isDirectory() || Files.isSymbolicLink(home.toPath())) throw new IOException("Unsafe private instance home");
        File directory = new File(root, "mods");
        if (!directory.exists() && !directory.mkdir()) throw new IOException("Could not create private mod storage");
        if (Files.isSymbolicLink(directory.toPath()) || !directory.isDirectory() ||
                !directory.getCanonicalFile().getParentFile().equals(root))
            throw new IOException("Unsafe private mod storage");
        return directory;
    }

    private static Mod toEnabled(Mod mod, boolean enabled, File file) {
        return new Mod(mod.id, mod.name, mod.version, enabled, file);
    }

    private static boolean existsNoFollow(Path path) { return Files.exists(path, LinkOption.NOFOLLOW_LINKS); }

    private static InputStream openSelected(Context context, Uri uri) throws IOException {
        if ("file".equalsIgnoreCase(uri.getScheme())) {
            String path = uri.getPath();
            if (path == null) throw new IOException("Selected file path is invalid");
            File file = new File(path);
            if (Files.isSymbolicLink(file.toPath()) || !file.isFile()) throw new IOException("Selected jar must be a regular file");
            return new FileInputStream(file);
        }
        InputStream input = context.getContentResolver().openInputStream(uri);
        if (input == null) throw new IOException("Could not open selected jar");
        return input;
    }

    private static void copyBounded(InputStream input, File target) throws IOException {
        try (java.io.OutputStream output = Files.newOutputStream(target.toPath())) {
            byte[] buffer = new byte[16384];
            long total = 0;
            for (int count; (count = input.read(buffer)) != -1;) {
                total += count;
                if (total > MAX_JAR_BYTES) throw new IOException("Fabric mod jar exceeds 64 MiB");
                output.write(buffer, 0, count);
            }
            if (total == 0) throw new IOException("Selected jar is empty");
        }
    }

    private static Mod inspect(File file) throws IOException {
        if (Files.isSymbolicLink(file.toPath()) || !file.isFile() || file.length() <= 0 || file.length() > MAX_JAR_BYTES)
            throw new IOException("Fabric mod must be a regular jar no larger than 64 MiB");
        byte[] manifest = null;
        int count = 0;
        long expanded = 0;
        try (JarFile jar = new JarFile(file, false)) {
            java.util.Enumeration<JarEntry> entries = jar.entries();
            while (entries.hasMoreElements()) {
                JarEntry entry = entries.nextElement();
                if (++count > MAX_ENTRIES) throw new IOException("Fabric mod jar has too many entries");
                validateEntryName(entry.getName());
                long size = entry.getSize(), compressed = entry.getCompressedSize();
                if (size < 0 || compressed < 0) throw new IOException("Fabric mod jar has invalid entry sizes");
                expanded += size;
                if (expanded > MAX_EXPANDED_BYTES || (size > 1024 * 1024 && compressed == 0) ||
                        (compressed > 0 && size / compressed > 1000))
                    throw new IOException("Fabric mod jar has unsafe expanded content");
                if ("fabric.mod.json".equals(entry.getName())) {
                    if (manifest != null) throw new IOException("Fabric mod jar has duplicate fabric.mod.json");
                    try (InputStream input = jar.getInputStream(entry)) { manifest = readBounded(input, MAX_MANIFEST_BYTES); }
                }
            }
        } catch (java.util.zip.ZipException e) {
            throw new IOException("Selected file is not a valid jar", e);
        }
        if (manifest == null) throw new IOException("Jar does not contain fabric.mod.json");
        try {
            JSONObject json = new JSONObject(new String(manifest, StandardCharsets.UTF_8));
            String id = json.optString("id", "");
            String version = json.optString("version", "");
            String environment = json.optString("environment", "*");
            if (!ID.matcher(id).matches()) throw new IOException("Invalid Fabric mod id");
            if (version.isEmpty() || version.length() > 128 || version.contains("\n") || version.contains("\r"))
                throw new IOException("Invalid Fabric mod version");
            if (!("*".equals(environment) || "client".equals(environment)))
                throw new IOException("This mod is not compatible with the Java client");
            String name = json.optString("name", id);
            if (name.isEmpty() || name.length() > 128) name = id;
            return new Mod(id, name, version, true, file);
        } catch (JSONException e) {
            throw new IOException("Malformed fabric.mod.json", e);
        }
    }

    private static void validateEntryName(String name) throws IOException {
        if (name == null || name.isEmpty() || name.startsWith("/") || name.startsWith("\\") || name.indexOf('\0') >= 0 || name.indexOf('\\') >= 0)
            throw new IOException("Unsafe path in Fabric mod jar");
        String lower = name.toLowerCase(Locale.ROOT);
        if (lower.matches("^[a-z]:.*")) throw new IOException("Unsafe path in Fabric mod jar");
        for (String part : name.split("/", -1)) if ("..".equals(part)) throw new IOException("Unsafe path in Fabric mod jar");
    }

    private static byte[] readBounded(InputStream input, int limit) throws IOException {
        ByteArrayOutputStream data = new ByteArrayOutputStream();
        byte[] buffer = new byte[8192];
        for (int count; (count = input.read(buffer)) != -1;) {
            if (data.size() + count > limit) throw new IOException("fabric.mod.json is too large");
            data.write(buffer, 0, count);
        }
        return data.toByteArray();
    }
}
