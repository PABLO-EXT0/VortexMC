package space.vortexmc.android;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertTrue;
import static org.junit.Assert.fail;

import org.json.JSONArray;
import org.json.JSONObject;
import org.junit.Test;
import java.io.File;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.security.MessageDigest;

/** Offline resolver and verified-cache tests. No Mojang files are downloaded by these tests. */
@org.junit.runner.RunWith(org.robolectric.RobolectricTestRunner.class)
@org.robolectric.annotation.Config(sdk = 35)
public final class MinecraftFilesTest {
    @Test public void resolvesVerifiedCachedClientAssetsAndApplicableLibraries() throws Exception {
        File root = temporaryDirectory();
        byte[] client = "test-client".getBytes(StandardCharsets.UTF_8);
        byte[] asset = "test-asset".getBytes(StandardCharsets.UTF_8);
        byte[] library = "test-library".getBytes(StandardCharsets.UTF_8);
        File clientFile = new File(root, "versions/1.21.4/1.21.4.jar"); write(clientFile, client);
        File indexFile = new File(root, "assets/indexes/test-index.json");
        File objectFile = new File(root, "assets/objects/" + sha1(asset).substring(0, 2) + "/" + sha1(asset)); write(objectFile, asset);
        JSONObject index = new JSONObject().put("objects", new JSONObject()
                .put("minecraft/sounds/test.ogg", new JSONObject().put("hash", sha1(asset)).put("size", asset.length))
                .put("minecraft/sounds/duplicate.ogg", new JSONObject().put("hash", sha1(asset)).put("size", asset.length)));
        write(indexFile, index.toString().getBytes(StandardCharsets.UTF_8));
        File libraryFile = new File(root, "libraries/example/library/1/library-1.jar"); write(libraryFile, library);

        JSONArray libraries = new JSONArray()
                .put(new JSONObject().put("name", "example:library:1").put("downloads", new JSONObject().put("artifact",
                        artifact("https://libraries.minecraft.net/example/library/1/library-1.jar", "example/library/1/library-1.jar", library))))
                .put(new JSONObject().put("name", "org.lwjgl:lwjgl:3.3").put("downloads", new JSONObject().put("artifact",
                        artifact("https://libraries.minecraft.net/org/lwjgl/lwjgl/3.3/lwjgl-3.3.jar", "org/lwjgl/lwjgl/3.3/lwjgl-3.3.jar", library))))
                .put(new JSONObject().put("name", "example:native:1").put("downloads", new JSONObject().put("classifiers",
                        new JSONObject().put("natives-linux", artifact("https://libraries.minecraft.net/native.jar", "native.jar", library)))));
        JSONObject version = new JSONObject().put("id", "1.21.4")
                .put("downloads", new JSONObject().put("client", artifact("https://launcher.mojang.com/client.jar", "client.jar", client)))
                .put("assetIndex", artifact("https://piston-meta.mojang.com/index.json", "index.json", Files.readAllBytes(indexFile.toPath())).put("id", "test-index"))
                .put("libraries", libraries);

        final int[] lastAssetProgress = {-1,-1}; final long[] lastAssetBytes = {-1,-1};
        MinecraftFiles.Installation result = MinecraftFiles.resolve(root, version, new MinecraftFiles.Progress() {
            public void update(String stage,int done,int total,long bytes,long totalBytes) {
                if ("Preparing assets".equals(stage)) { lastAssetProgress[0]=done; lastAssetProgress[1]=total; lastAssetBytes[0]=bytes; lastAssetBytes[1]=totalBytes; }
            }
            public boolean cancelled() { return false; }
        });
        assertEquals(clientFile.getCanonicalFile(), result.client.getCanonicalFile());
        assertEquals(new File(root, "assets").getCanonicalFile(), result.assets.getCanonicalFile());
        assertEquals("test-index", result.assetIndex);
        assertEquals(1, result.libraries.size());
        assertEquals("Same SHA-1 must be planned and counted once",1,lastAssetProgress[1]);
        assertEquals(1,lastAssetProgress[0]);
        assertEquals(asset.length,lastAssetBytes[0]);
        assertEquals(asset.length,lastAssetBytes[1]);
        assertEquals(libraryFile.getCanonicalFile(), result.libraries.get(0).getCanonicalFile());
        assertFalse(new File(root, "libraries/org/lwjgl/lwjgl/3.3/lwjgl-3.3.jar").exists());
        assertFalse(new File(root, "libraries/native.jar").exists());

        try {
            MinecraftFiles.resolve(root,version,new MinecraftFiles.Progress() {
                public void update(String stage,int done,int total,long bytes,long totalBytes) { }
                public boolean cancelled() { return true; }
            });
            fail("Expected cancellation before asset verification");
        } catch (java.io.IOException expected) { assertTrue(expected.getMessage().contains("cancelled")); }
        assertTrue("Previously installed client remains available",clientFile.isFile());
        assertTrue("Previously installed asset remains available",objectFile.isFile());

        try {
            MinecraftFiles.resolve(root,version,new MinecraftFiles.Progress() {
                public void update(String stage,int done,int total,long bytes,long totalBytes) throws RuntimeException {
                    if ("Verifying files".equals(stage)) try { Files.write(objectFile.toPath(),"tampered".getBytes(StandardCharsets.UTF_8)); }
                    catch (Exception e) { throw new RuntimeException(e); }
                }
                public boolean cancelled() { return false; }
            });
            fail("Expected final integrity audit rejection");
        } catch (java.io.IOException expected) { assertTrue(expected.getMessage().contains("integrity audit")); }
    }

    @Test public void rejectsUnsupportedVersionBeforeNetworkOrFileChanges() throws Exception {
        File root = temporaryDirectory();
        try { MinecraftFiles.resolve(root, new JSONObject().put("id", "1.21.5")); fail("Expected unsupported version rejection"); }
        catch (java.io.IOException expected) { assertTrue(expected.getMessage().contains("Only Minecraft 1.21.4")); }
        assertEquals(0, root.list().length);
    }

    @Test public void refusesNonOfficialArtifactHost() throws Exception {
        File root = temporaryDirectory();
        JSONObject version = new JSONObject().put("id", "1.21.4")
                .put("downloads", new JSONObject().put("client", new JSONObject().put("url", "https://attacker.invalid/client.jar")
                        .put("size", 1).put("sha1", "0000000000000000000000000000000000000000")));
        try { MinecraftFiles.resolve(root, version); fail("Expected non-official URL rejection"); }
        catch (java.io.IOException expected) { assertTrue(expected.getMessage().contains("approved HTTPS source")); }
    }

    private static JSONObject artifact(String url, String path, byte[] bytes) throws Exception {
        return new JSONObject().put("url", url).put("path", path).put("size", bytes.length).put("sha1", sha1(bytes));
    }
    private static File temporaryDirectory() throws Exception {
        File dir = File.createTempFile("minecraft-files-test-", ""); assertTrue(dir.delete()); assertTrue(dir.mkdir()); return dir;
    }
    private static void write(File file, byte[] bytes) throws Exception {
        Files.createDirectories(file.toPath().getParent()); Files.write(file.toPath(), bytes);
    }
    private static String sha1(byte[] bytes) throws Exception {
        StringBuilder out = new StringBuilder(); for (byte b : MessageDigest.getInstance("SHA-1").digest(bytes)) out.append(String.format("%02x", b & 255)); return out.toString();
    }
}
