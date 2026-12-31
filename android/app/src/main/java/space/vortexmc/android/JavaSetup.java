package space.vortexmc.android;

import java.io.*;
import java.net.*;
import java.nio.charset.StandardCharsets;
import java.nio.file.*;
import java.util.*;
import org.apache.commons.compress.archivers.tar.*;
import org.tukaani.xz.XZInputStream;
import org.json.*;

/** Only installs pinned Android OpenJDK runtimes. No game code or account credentials are fetched. */
final class JavaSetup {
    static final String SHA = "8d41ec401ee59f7722df60ed991f81ad146e130452804bfdd8a05d3436f7bbfe";
    static final String SOURCE = "https://github.com/AngelAuraMC/angelauramc-openjdk-build/releases/download/download_jre21/jre21-android-arm64.tar.xz";
    static final long SIZE = 28675516L;
    static final String X86_SHA = "cb88723961f5f9ad63afa1f212eb199816c27cabfd7dc66567bde1d8fb69713b";

    private static final String FABRIC_META = "https://meta.fabricmc.net/v2/versions/loader/";
    private static final String QUILT_META = "https://meta.quiltmc.org/v3/versions/loader/";

    static final class PreparedRuntime {
        final File javaHome;
        final int javaMajor;
        final String loader;
        final String loaderVersion;
        final String mainClass;
        final JSONObject loaderProfile;
        final String summary;

        PreparedRuntime(File javaHome, int javaMajor, String loader, String loaderVersion,
                        String mainClass, JSONObject loaderProfile, String summary) {
            this.javaHome = javaHome;
            this.javaMajor = javaMajor;
            this.loader = loader;
            this.loaderVersion = loaderVersion;
            this.mainClass = mainClass;
            this.loaderProfile = loaderProfile;
            this.summary = summary;
        }
    }

    private static final class RuntimeSpec {
        final int major;
        final String url;
        final long size;
        final String sha256;

        RuntimeSpec(int major, String url, long size, String sha256) {
            this.major = major;
            this.url = url;
            this.size = size;
            this.sha256 = sha256;
        }
    }

    private static final RuntimeSpec JRE8_ARM64 = new RuntimeSpec(8,
            "https://github.com/AngelAuraMC/angelauramc-openjdk-build/releases/download/download_jre8/jre8-android-arm64.tar.xz",
            28026736L, "9a59124d9791957d55c68be664ab76831f336cf2e1e1cd4414220c6fdbf0e06d");
    private static final RuntimeSpec JRE8_X86 = new RuntimeSpec(8,
            "https://github.com/AngelAuraMC/angelauramc-openjdk-build/releases/download/download_jre8/jre8-android-x86_64.tar.xz",
            29132884L, "b1fbcef4965c17925894febe8216d089c6dd47b37950b5f945a89616443c1d0e");
    private static final RuntimeSpec JRE17_ARM64 = new RuntimeSpec(17,
            "https://github.com/AngelAuraMC/angelauramc-openjdk-build/releases/download/download_jre17/jre17-android-arm64.tar.xz",
            26900804L, "e162c860fe05ee4a4e4af7606437419879f6c748386a7b09fa77d10db6a64091");
    private static final RuntimeSpec JRE17_X86 = new RuntimeSpec(17,
            "https://github.com/AngelAuraMC/angelauramc-openjdk-build/releases/download/download_jre17/jre17-android-x86_64.tar.xz",
            27780012L, "893e27d2aed8b40407f29fe939e2a0f193e5d55f72892a303db634b0808a2b61");
    private static final RuntimeSpec JRE21_ARM64 = new RuntimeSpec(21, SOURCE, SIZE, SHA);
    private static final RuntimeSpec JRE21_X86 = new RuntimeSpec(21,
            "https://github.com/AngelAuraMC/angelauramc-openjdk-build/releases/download/download_jre21/jre21-android-x86_64.tar.xz",
            29662988L, X86_SHA);
    private static final RuntimeSpec JRE25_ARM64 = new RuntimeSpec(25,
            "https://github.com/AngelAuraMC/angelauramc-openjdk-build/releases/download/download_jre25/jre25-android-arm64.tar.xz",
            38031580L, "d3eb7afe2240c26728a1bb440502c5f18ac3883e932d202dd7f0c9bcbbce4c37");
    private static final RuntimeSpec JRE25_X86 = new RuntimeSpec(25,
            "https://github.com/AngelAuraMC/angelauramc-openjdk-build/releases/download/download_jre25/jre25-android-x86_64.tar.xz",
            39061384L, "7fca862ee1b2d5fe23cd9c9c3d9b7ad3c241947ad1a6cc9464ef2e674867105d");

    static int normalizeJavaMajor(int requestedMajor) {
        if (requestedMajor <= 8) return 8;
        if (requestedMajor <= 17) return 17;
        if (requestedMajor <= 21) return 21;
        return 25;
    }

    private static RuntimeSpec runtimeSpec(int major, boolean x86) {
        int norm = normalizeJavaMajor(major);
        switch (norm) {
            case 8: return x86 ? JRE8_X86 : JRE8_ARM64;
            case 17: return x86 ? JRE17_X86 : JRE17_ARM64;
            case 21: return x86 ? JRE21_X86 : JRE21_ARM64;
            default: return x86 ? JRE25_X86 : JRE25_ARM64;
        }
    }

    static File runtimeDir(File root, int major, boolean x86) {
        RuntimeSpec spec = runtimeSpec(major, x86);
        return new File(root, "java" + spec.major + "-" + spec.sha256);
    }

    static String prepare(File root, JSONObject command) throws Exception {
        return prepare(root, command, false);
    }

    static String prepare(File root, JSONObject command, boolean x86) throws Exception {
        return prepare(root, command, x86, false);
    }

    static String prepare(File root, JSONObject command, boolean x86, boolean offline) throws Exception {
        return prepareRuntime(root, command, 21, x86, offline).summary;
    }

    static PreparedRuntime prepareRuntime(File root, JSONObject command, int requiredJavaMajor,
                                          boolean x86, boolean offline) throws Exception {
        String loader = command.getString("loader").trim().toLowerCase(Locale.ROOT);
        String mcVersion = command.getString("version").trim();
        if (!("vanilla".equals(loader) || "fabric".equals(loader) || "quilt".equals(loader)))
            throw new IOException("Choose Vanilla, Fabric, or Quilt.");
        if (!MinecraftFiles.isValidVersionId(mcVersion))
            throw new IOException("Choose a valid Minecraft version.");
        Files.createDirectories(root.toPath());
        String label = "Vanilla";
        String loaderVersion = "";
        String mainClass = "net.minecraft.client.main.Main";
        JSONObject profile = null;
        if ("fabric".equals(loader) || "quilt".equals(loader)) {
            boolean isQuilt = "quilt".equals(loader);
            String displayName = isQuilt ? "Quilt" : "Fabric";
            String metaBase = isQuilt ? QUILT_META : FABRIC_META;
            loaderVersion = command.optString("loader_version", "").trim();
            if (loaderVersion.isEmpty()) {
                if (offline) {
                    File cached = findCachedLoaderProfile(root, loader, mcVersion);
                    if (cached == null) throw new IOException("Reconnect to prepare " + displayName + ".");
                    String prefix = loader + "-" + mcVersion + "-";
                    String name = cached.getName();
                    loaderVersion = name.substring(prefix.length(), name.length() - 5);
                } else {
                    JSONArray versions = new JSONArray(get(metaBase + mcVersion));
                    loaderVersion = FabricProfile.stableLoader(mcVersion, versions);
                }
            }
            if (!loaderVersion.matches("[0-9A-Za-z._+-]{1,64}") || loaderVersion.contains(".."))
                throw new IOException("Invalid " + displayName + " loader version.");
            File file = new File(root, loader + "-" + mcVersion + "-" + loaderVersion + ".json");
            if (offline && !file.isFile()) throw new IOException("Reconnect to prepare " + displayName + ".");
            String raw = file.isFile()
                    ? new String(Files.readAllBytes(file.toPath()), StandardCharsets.UTF_8)
                    : get(metaBase + mcVersion + "/" + loaderVersion + "/profile/json");
            profile = FabricProfile.validateLoader(loader, mcVersion, loaderVersion, new JSONObject(raw));
            if (offline) FabricLibraries.verifyCache(new File(root, "libraries"), profile);
            else FabricLibraries.install(new File(root, "libraries"), profile);
            save(file, raw);
            mainClass = profile.getString("mainClass");
            label = displayName + " " + loaderVersion;
        }
        RuntimeSpec spec = runtimeSpec(requiredJavaMajor, x86);
        File target = new File(root, "java" + spec.major + "-" + spec.sha256);
        if (!target.exists()) {
            if (offline) throw new IOException("Reconnect to install Java " + spec.major + ".");
            File archive = new File(root, "java" + spec.major + ".tar.xz");
            VerifiedDownload.fetch(new URL(spec.url), archive, spec.size, spec.sha256);
            install(archive, target, spec.major, x86);
            archive.delete();
        }
        verify(target.toPath(), spec.major, x86);
        String summary = "Java " + spec.major + " installed. " + label + " ready.";
        return new PreparedRuntime(target, spec.major, loader, loaderVersion, mainClass, profile, summary);
    }

    private static File findCachedLoaderProfile(File root, String loader, String mcVersion) {
        String prefix = loader + "-" + mcVersion + "-";
        File[] files = root.listFiles((dir, name) -> name.startsWith(prefix) && name.endsWith(".json"));
        if (files == null || files.length == 0) return null;
        Arrays.sort(files, Comparator.comparing(File::getName));
        return files[files.length - 1];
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
            if (conn.getResponseCode() != 200) throw new IOException("Loader metadata unavailable.");
            try (InputStream input = conn.getInputStream()) {
                ByteArrayOutputStream data = new ByteArrayOutputStream();
                byte[] buf = new byte[16384];
                for (int n; (n = input.read(buf)) != -1;) {
                    if (data.size() + n > 4194304) throw new IOException("Loader metadata too large.");
                    data.write(buf, 0, n);
                }
                return data.toString("UTF-8");
            }
        } finally { conn.disconnect(); }
    }

    static void install(File archive, File target, boolean x86) throws IOException {
        install(archive, target, 21, x86);
    }

    static void install(File archive, File target, int major, boolean x86) throws IOException {
        Path stage = Files.createTempDirectory(target.getParentFile().toPath(), "java-stage");
        try {
            try (TarArchiveInputStream tar = new TarArchiveInputStream(
                    new XZInputStream(new BufferedInputStream(new FileInputStream(archive)), 65536))) {
                long remaining = 256L << 20;
                Map<Path,Path> links = new LinkedHashMap<>();
                for (TarArchiveEntry entry; (entry = tar.getNextEntry()) != null;) {
                    Path dest = stage.resolve(entry.getName()).normalize();
                    if (!dest.startsWith(stage)) throw new IOException("Invalid runtime path.");
                    if (entry.isDirectory()) { Files.createDirectories(dest); continue; }
                    Files.createDirectories(dest.getParent());
                    if (entry.isSymbolicLink()) {
                        Path source = dest.getParent().resolve(entry.getLinkName()).normalize();
                        if (!source.startsWith(stage))
                            throw new IOException("Invalid runtime link.");
                        links.put(dest, source);
                        continue;
                    }
                    if (entry.isLink() || !entry.isFile() || entry.getSize() < 0 ||
                            (remaining -= entry.getSize()) < 0) throw new IOException("Invalid runtime entry.");
                    if (Files.copy(tar, dest) != entry.getSize()) throw new IOException("Incomplete runtime.");
                }
                for (Map.Entry<Path,Path> link : links.entrySet()) {
                    Path src = link.getValue();
                    int hops = 0;
                    while (links.containsKey(src)) {
                        if (++hops > 16) throw new IOException("Invalid runtime link cycle.");
                        src = links.get(src);
                    }
                    if (!Files.isRegularFile(src)) continue;
                    Files.createDirectories(link.getKey().getParent());
                    Files.copy(src, link.getKey(), StandardCopyOption.REPLACE_EXISTING);
                }
            }
            verify(stage, major, x86);
            Files.move(stage, target.toPath(), StandardCopyOption.ATOMIC_MOVE);
        } finally {
            if (Files.exists(stage)) try (java.util.stream.Stream<Path> paths = Files.walk(stage)) {
                for (Path path : (Iterable<Path>)paths.sorted(Comparator.reverseOrder())::iterator)
                    Files.deleteIfExists(path);
            }
        }
    }

    static void verify(Path dir, boolean x86) throws IOException {
        verify(dir, 21, x86);
    }

    static void verify(Path dir, int major, boolean x86) throws IOException {
        int norm = normalizeJavaMajor(major);
        Properties p = new Properties();
        try (InputStream in = Files.newInputStream(dir.resolve("release"))) { p.load(in); }
        String expectedArch = x86 ? "\"x86_64\"" : "\"aarch64\"";
        if (!expectedArch.equals(p.getProperty("OS_ARCH")))
            throw new IOException("Wrong Java runtime.");
        String ver = p.getProperty("JAVA_VERSION", "");
        boolean verOk = (norm == 8)
                ? (ver.startsWith("\"1.8.") || ver.startsWith("\"8."))
                : ver.startsWith("\"" + norm + ".");
        if (!verOk)
            throw new IOException("Wrong Java runtime.");
        String archDir = x86 ? "amd64" : "aarch64";
        boolean modernLayout = Files.isRegularFile(dir.resolve("lib/server/libjvm.so"))
                && Files.isRegularFile(dir.resolve("lib/libjli.so"))
                && Files.isRegularFile(dir.resolve("lib/modules"))
                && Files.size(dir.resolve("lib/server/libjvm.so")) > 0
                && Files.size(dir.resolve("lib/libjli.so")) > 0
                && Files.size(dir.resolve("lib/modules")) > 0;
        boolean jre8Layout = Files.isRegularFile(dir.resolve("lib/" + archDir + "/server/libjvm.so"))
                && Files.isRegularFile(dir.resolve("lib/" + archDir + "/jli/libjli.so"))
                && Files.size(dir.resolve("lib/" + archDir + "/server/libjvm.so")) > 0
                && Files.size(dir.resolve("lib/" + archDir + "/jli/libjli.so")) > 0;
        if (!modernLayout && !jre8Layout)
            throw new IOException("Incomplete Java runtime.");
    }
}
