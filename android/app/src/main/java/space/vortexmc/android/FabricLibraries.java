package space.vortexmc.android;

import java.io.*;
import java.net.URL;
import org.json.*;

/** Size and SHA-256 from Fabric Meta and Fabric Maven for the tested loader. */
final class FabricLibraries {
    static final String VERSION = "0.20.1";
    private static final class Artifact {
        final String name, hash;
        final long size;
        Artifact(String name, long size, String hash) {
            this.name = name;
            this.size = size;
            this.hash = hash;
        }
    }
    private static final Artifact[] LOCK = {
        new Artifact("org.ow2.asm:asm:9.10.1", 126151, "ed825d10ab1399c8c0cb669e688cf0c8c82629b4c8399b58352b68e92ca10fcb"),
        new Artifact("org.ow2.asm:asm-analysis:9.10.1", 35140, "dede75a21306b65974ecd8f87114ff6970f09fb794157a4ca09ab25c888c2bfc"),
        new Artifact("org.ow2.asm:asm-commons:9.10.1", 74840, "6d0abefb7cbf972ea16edb37ec14835372505063a45f976ab7ea889ed9497895"),
        new Artifact("org.ow2.asm:asm-tree:9.10.1", 51958, "3dfb0d5b6a106cd40b5b250e39935fbf2f927f4477546a5369a3ac609cf0506b"),
        new Artifact("org.ow2.asm:asm-util:9.10.1", 95628, "1bb99d091fba2597dc6d51193e9bbcf0d8447e7ed96bd8f0198b18152f09655c"),
        new Artifact("net.fabricmc:sponge-mixin:0.17.5+mixin.0.8.7", 1551593, "03f0065023bfc3045d71bfb99872451d9ad5a0800a5a0dac34ab8c7d5c134f5d"),
        new Artifact("net.fabricmc:intermediary:1.21.4", 701826, "6aea9971d72e14f03f2c167ee2c24edd5eb0a59fc3eaedcbdf5c2ad0f0c36786"),
        new Artifact("net.fabricmc:fabric-loader:0.20.1", 1988880, "d0c5a082e07410aaff9de7ab196aa6b4236002870f9ba3ad5c1260fcce5110ad"),
    };

    static void install(File root, JSONObject profile) throws Exception {
        JSONArray libs = profile.getJSONArray("libraries");
        if (!"net.fabricmc.loader.impl.launch.knot.KnotClient".equals(profile.getString("mainClass"))
                || libs.length() != LOCK.length) throw new IOException("Unexpected Fabric profile.");
        for (int i = 0; i < LOCK.length; i++) {
            if (!LOCK[i].name.equals(libs.getJSONObject(i).getString("name")))
                throw new IOException("Fabric libraries changed. Update the developer build.");
        }
        for (Artifact a : LOCK) {
            String path = pathFor(a);
            VerifiedDownload.fetch(new URL("https://maven.fabricmc.net/" + path),
                    new File(root, path), a.size, a.hash);
        }
    }

    private static String pathFor(Artifact a) {
        String[] parts = a.name.split(":");
        return parts[0].replace('.', '/') + "/" + parts[1] + "/" + parts[2]
                + "/" + parts[1] + "-" + parts[2] + ".jar";
    }

    static void verifyCache(File root) throws IOException {
        for (Artifact a : LOCK) {
            File jar = new File(root, pathFor(a));
            if (!jar.isFile() || jar.length() != a.size || !a.hash.equals(VerifiedDownload.hashFile(jar)))
                throw new IOException("Reconnect to install or repair Fabric.");
        }
    }

    static String classPath(File root) throws IOException {
        StringBuilder paths = new StringBuilder();
        for (Artifact artifact : LOCK) {
            File jar = new File(root, pathFor(artifact));
            if (!jar.isFile() || jar.length() != artifact.size) throw new IOException("Incomplete Fabric cache");
            paths.append(File.pathSeparator).append(jar.getAbsolutePath());
        }
        return paths.toString();
    }

    static boolean overrides(File library) {
        String normalized = library.getPath().replace('\\', '/');
        for (Artifact a : LOCK) {
            String[] parts = a.name.split(":");
            String prefix = "/" + parts[0].replace('.', '/') + "/" + parts[1] + "/";
            if (normalized.contains(prefix)) return true;
        }
        return false;
    }
}
