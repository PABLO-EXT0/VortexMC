package space.vortexmc.android;

import java.io.*;
import java.net.*;
import java.nio.charset.StandardCharsets;
import java.nio.file.*;
import java.util.*;
import org.apache.commons.compress.archivers.tar.*;
import org.tukaani.xz.XZInputStream;
import org.json.*;

/** Only installs the pinned Android runtime. No game code or account credentials are fetched. */
final class JavaSetup {
    static final String SHA = "8d41ec401ee59f7722df60ed991f81ad146e130452804bfdd8a05d3436f7bbfe";
    static final String SOURCE = "https://github.com/AngelAuraMC/angelauramc-openjdk-build/releases/download/download_jre21/jre21-android-arm64.tar.xz";
    private static final String FABRIC = "https://meta.fabricmc.net/v2/versions/loader/1.21.4";
    static final long SIZE = 28675516L;

    static String prepare(File root, JSONObject command) throws Exception {
        return prepare(root, command, false);
    }
    static final String X86_SHA = "cb88723961f5f9ad63afa1f212eb199816c27cabfd7dc66567bde1d8fb69713b";
    static String prepare(File root, JSONObject command, boolean x86) throws Exception {
        return prepare(root, command, x86, false);
    }

    static String prepare(File root, JSONObject command, boolean x86, boolean offline) throws Exception {
        String loader = command.getString("loader");
        String mcVersion = command.getString("version");
        if (!("fabric".equals(loader) || "vanilla".equals(loader)))
            throw new IOException("Choose Vanilla or Fabric.");
        if ("fabric".equals(loader) && !"1.21.4".equals(mcVersion))
            throw new IOException("Fabric preview supports Minecraft 1.21.4 only.");
        if (!mcVersion.matches("[0-9]+\\.[0-9]+(\\.[0-9]+)?"))
            throw new IOException("Choose a valid Minecraft release version.");
        Files.createDirectories(root.toPath());
        String label = "Vanilla";
        if ("fabric".equals(loader)) {
            String version = command.optString("loader_version", "");
            if (version.isEmpty()) version = FabricLibraries.VERSION;
            if (!FabricLibraries.VERSION.equals(version))
                throw new IOException("This preview supports Fabric " + FabricLibraries.VERSION + " only.");
            File file = new File(root, "fabric-1.21.4-" + version + ".json");
            if (offline && !file.isFile()) throw new IOException("Reconnect to prepare Fabric.");
            String raw = file.isFile() ? new String(Files.readAllBytes(file.toPath()), StandardCharsets.UTF_8)
                    : get(FABRIC + "/" + version + "/profile/json");
            JSONObject profile = FabricProfile.validate("1.21.4", version, new JSONObject(raw));
            if (offline) FabricLibraries.verifyCache(new File(root, "libraries"));
            else FabricLibraries.install(new File(root, "libraries"), profile);
            save(file, raw);
            label = "Fabric " + version;
        }
        File target = new File(root, "java21-" + (x86 ? X86_SHA : SHA));
        if (!target.exists()) {
            if (offline) throw new IOException("Reconnect to install Java 21.");
            File archive = new File(root, "java21.tar.xz");
            VerifiedDownload.fetch(new URL(x86 ? SOURCE.replace("arm64","x86_64") : SOURCE), archive, x86 ? 29662988L : SIZE, x86 ? X86_SHA : SHA);
            install(archive, target, x86);
            archive.delete();
        }
        verify(target.toPath(), x86);
        return "Java 21 installed. " + label + " ready.";
    }

    private static void save(File file, String text) throws IOException {
        Path tmp = Files.createTempFile(file.getParentFile().toPath(), "profile", ".tmp");
        try {
            Files.write(tmp, text.getBytes(StandardCharsets.UTF_8));
            Files.move(tmp, file.toPath(), StandardCopyOption.ATOMIC_MOVE, StandardCopyOption.REPLACE_EXISTING);
        } finally { Files.deleteIfExists(tmp); }
    }

    private static String get(String url) throws IOException {
        HttpURLConnection conn = (HttpURLConnection)new URL(url).openConnection();
        conn.setConnectTimeout(15000);
        conn.setReadTimeout(30000);
        conn.setInstanceFollowRedirects(false);
        try {
            if (conn.getResponseCode() != 200) throw new IOException("Fabric metadata unavailable.");
            try (InputStream input = conn.getInputStream()) {
                ByteArrayOutputStream data = new ByteArrayOutputStream();
                byte[] buf = new byte[16384];
                for (int n; (n = input.read(buf)) != -1;) {
                    if (data.size() + n > 4194304) throw new IOException("Fabric metadata too large.");
                    data.write(buf, 0, n);
                }
                return data.toString("UTF-8");
            }
        } finally { conn.disconnect(); }
    }

    static void install(File archive, File target, boolean x86) throws IOException {
        Path stage = Files.createTempDirectory(target.getParentFile().toPath(), "java-stage");
        try {
            try (TarArchiveInputStream tar = new TarArchiveInputStream(
                    new XZInputStream(new BufferedInputStream(new FileInputStream(archive)), 65536))) {
                long remaining = 256L << 20;
                Map<Path,Path> notices = new HashMap<>();
                for (TarArchiveEntry entry; (entry = tar.getNextEntry()) != null;) {
                    Path dest = stage.resolve(entry.getName()).normalize();
                    if (!dest.startsWith(stage)) throw new IOException("Invalid runtime path.");
                    if (entry.isDirectory()) { Files.createDirectories(dest); continue; }
                    Files.createDirectories(dest.getParent());
                    if (entry.isSymbolicLink()) {
                        Path source = dest.getParent().resolve(entry.getLinkName()).normalize();
                        if (!dest.startsWith(stage.resolve("legal")) || !source.startsWith(stage.resolve("legal")))
                            throw new IOException("Invalid runtime link.");
                        notices.put(dest, source);
                        continue;
                    }
                    if (entry.isLink() || !entry.isFile() || entry.getSize() < 0 ||
                            (remaining -= entry.getSize()) < 0) throw new IOException("Invalid runtime entry.");
                    if (Files.copy(tar, dest) != entry.getSize()) throw new IOException("Incomplete runtime.");
                }
                for (Map.Entry<Path,Path> notice : notices.entrySet()) Files.copy(notice.getValue(), notice.getKey());
            }
            verify(stage, x86);
            Files.move(stage, target.toPath(), StandardCopyOption.ATOMIC_MOVE);
        } finally {
            if (Files.exists(stage)) try (java.util.stream.Stream<Path> paths = Files.walk(stage)) {
                for (Path path : (Iterable<Path>)paths.sorted(Comparator.reverseOrder())::iterator)
                    Files.deleteIfExists(path);
            }
        }
    }

    static void verify(Path dir, boolean x86) throws IOException {
        Properties p = new Properties();
        try (InputStream in = Files.newInputStream(dir.resolve("release"))) { p.load(in); }
        if (!(x86 ? "\"x86_64\"" : "\"aarch64\"").equals(p.getProperty("OS_ARCH")) || !p.getProperty("JAVA_VERSION","").startsWith("\"21."))
            throw new IOException("Wrong Java runtime.");
        for (String file : new String[]{"lib/server/libjvm.so", "lib/libjli.so", "lib/modules", "legal/java.base/LICENSE"})
            if (Files.size(dir.resolve(file)) == 0) throw new IOException("Incomplete Java runtime.");
    }
}
