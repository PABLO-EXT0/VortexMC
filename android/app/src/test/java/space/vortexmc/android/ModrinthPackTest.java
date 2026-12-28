package space.vortexmc.android;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertTrue;
import static org.junit.Assert.fail;

import android.content.Context;

import org.json.JSONArray;
import org.json.JSONObject;
import org.junit.Test;
import org.junit.runner.RunWith;
import org.robolectric.RobolectricTestRunner;
import org.robolectric.RuntimeEnvironment;
import org.robolectric.annotation.Config;

import java.io.File;
import java.io.FileOutputStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.util.UUID;
import java.util.zip.ZipEntry;
import java.util.zip.ZipOutputStream;

@RunWith(RobolectricTestRunner.class)
@Config(sdk = 35)
public final class ModrinthPackTest {
    @Test public void acceptsSupportedManifestAndClientOptionalFiles() throws Exception {
        JSONObject index = validIndex().put("files", new JSONArray().put(modFile("mods/required.jar", "required", "https://cdn.modrinth.com/data/project/file.jar"))
                .put(modFile("mods/optional.jar", "optional", "https://cdn.modrinth.com/data/project/optional.jar")));
        ModrinthPack.validateIndex(index);
        assertEquals("mods/example.jar", ModrinthPack.cleanRelative("mods/example.jar"));
    }

    @Test public void rejectsWrongGameLoaderBadHashesUrlsAndUnsafePaths() throws Exception {
        expectRejected(validIndex().put("dependencies", new JSONObject().put("minecraft", "1.21.1").put("fabric-loader", FabricLibraries.VERSION)));
        expectRejected(validIndex().put("dependencies", new JSONObject().put("minecraft", "1.21.4").put("fabric-loader", "0.20.2")));
        expectRejected(validIndex().put("files", new JSONArray().put(modFile("mods/a.jar", "required", "https://example.org/a.jar"))));
        JSONObject badHash = modFile("mods/a.jar", "required", "https://cdn.modrinth.com/data/a/b.jar");
        badHash.put("hashes", new JSONObject().put("sha512", "not-a-hash"));
        expectRejected(validIndex().put("files", new JSONArray().put(badHash)));
        for (String path : new String[]{"../escape", "/absolute", "mods\\evil.jar", "mods/../../evil.jar", "mods/start.sh", "mods/native.so"}) {
            try { ModrinthPack.cleanRelative(path); fail("accepted unsafe path " + path); }
            catch (java.io.IOException expected) { }
        }
    }

    @Test public void importsOverridesAndSkipsUnsupportedClientFileOffline() throws Exception {
        File home = Files.createTempDirectory("mrpack-home-" + UUID.randomUUID()).toFile();
        File archive = new File(home, "offline.mrpack");
        try {
            JSONObject skipped = modFile("mods/unsupported.jar", "unsupported", "https://cdn.modrinth.com/data/project/ignored.jar")
                    .put("unused", "marker");
            JSONObject optional = modFile("mods/optional.jar", "optional", "https://cdn.modrinth.com/data/project/optional.jar");
            writePack(archive, validIndex().put("files", new JSONArray().put(skipped).put(optional)), "overrides/config/example.txt", "local config");
            Context context = RuntimeEnvironment.getApplication();
            ModrinthPack.install(context, archive, home);
            assertEquals("local config", new String(Files.readAllBytes(new File(home, "config/example.txt").toPath()), StandardCharsets.UTF_8));
            assertFalse(new File(home, "mods/ignored.jar").exists());
            assertFalse(new File(home, "mods/optional.jar").exists());
        } finally { deleteTree(home); }
    }

    @Test public void failedCommitRollsBackFilesCreatedByThisImport() throws Exception {
        File home = Files.createTempDirectory("mrpack-rollback-" + UUID.randomUUID()).toFile();
        File archive = new File(home, "offline.mrpack");
        try {
            File alreadyThere = new File(home, "z-existing.txt"); Files.write(alreadyThere.toPath(), "keep".getBytes(StandardCharsets.UTF_8));
            writePack(archive, validIndex(), "overrides/a-new.txt", "new", "overrides/z-existing.txt", "replacement");
            try { ModrinthPack.install(RuntimeEnvironment.getApplication(), archive, home); fail("expected collision"); }
            catch (java.io.IOException expected) { assertTrue(expected.getMessage().contains("overwrite")); }
            assertFalse(new File(home, "a-new.txt").exists());
            assertEquals("keep", new String(Files.readAllBytes(alreadyThere.toPath()), StandardCharsets.UTF_8));
        } finally { deleteTree(home); }
    }

    @Test public void rejectsUnexpectedArchiveContentAndDuplicatePaths() throws Exception {
        File home = Files.createTempDirectory("mrpack-reject-" + UUID.randomUUID()).toFile();
        File archive = new File(home, "invalid.mrpack");
        try {
            writePack(archive, validIndex(), "untrusted.jar", "payload");
            try { ModrinthPack.install(RuntimeEnvironment.getApplication(), archive, home); fail("expected archive rejection"); }
            catch (java.io.IOException expected) { assertTrue(expected.getMessage().contains("outside Modrinth overrides")); }
            assertFalse(new File(home, "untrusted.jar").exists());
            JSONObject duplicate = validIndex().put("files", new JSONArray().put(modFile("mods/same.jar", "unsupported", "https://cdn.modrinth.com/data/a.jar"))
                    .put(modFile("mods/same.jar", "unsupported", "https://cdn.modrinth.com/data/b.jar")));
            expectRejected(duplicate);
        } finally { deleteTree(home); }
    }

    @Test public void refusesSymlinkedDestinationParentWithoutWritingOutsideHome() throws Exception {
        File home = Files.createTempDirectory("mrpack-link-home-" + UUID.randomUUID()).toFile();
        File outside = Files.createTempDirectory("mrpack-link-out-" + UUID.randomUUID()).toFile();
        File archive = new File(home, "linked.mrpack");
        try {
            Files.createSymbolicLink(new File(home, "config").toPath(), outside.toPath());
            writePack(archive, validIndex(), "overrides/config/prefs.txt", "must not escape");
            try { ModrinthPack.install(RuntimeEnvironment.getApplication(), archive, home); fail("expected symlink rejection"); }
            catch (java.io.IOException expected) { assertTrue(expected.getMessage().contains("Unsafe existing directory")); }
            assertFalse(new File(outside, "prefs.txt").exists());
        } finally { deleteTree(home); deleteTree(outside); }
    }

    private static JSONObject validIndex() throws Exception {
        return new JSONObject().put("formatVersion", 1).put("game", "minecraft")
                .put("dependencies", new JSONObject().put("minecraft", "1.21.4").put("fabric-loader", FabricLibraries.VERSION))
                .put("files", new JSONArray());
    }
    private static JSONObject modFile(String env, String url) throws Exception { return modFile("mods/example.jar", env, url); }
    private static JSONObject modFile(String path, String env, String url) throws Exception {
        String hash = new String(new char[128]).replace('\0', 'a');
        return new JSONObject().put("path", path).put("fileSize", 0)
                .put("hashes", new JSONObject().put("sha512", hash)).put("downloads", new JSONArray().put(url))
                .put("env", new JSONObject().put("client", env));
    }
    private static void expectRejected(JSONObject index) throws Exception {
        try { ModrinthPack.validateIndex(index); fail("expected invalid manifest rejection"); }
        catch (java.io.IOException expected) { }
    }
    private static void writePack(File target, JSONObject index, String... pairs) throws Exception {
        try (ZipOutputStream zip = new ZipOutputStream(new FileOutputStream(target))) {
            zip.putNextEntry(new ZipEntry("modrinth.index.json")); zip.write(index.toString().getBytes(StandardCharsets.UTF_8)); zip.closeEntry();
            for (int i = 0; i < pairs.length; i += 2) { zip.putNextEntry(new ZipEntry(pairs[i])); zip.write(pairs[i + 1].getBytes(StandardCharsets.UTF_8)); zip.closeEntry(); }
        }
    }
    private static void deleteTree(File root) throws Exception {
        if (!root.exists()) return;
        try (java.util.stream.Stream<java.nio.file.Path> paths = Files.walk(root.toPath())) {
            for (java.nio.file.Path p : (Iterable<java.nio.file.Path>) paths.sorted(java.util.Comparator.reverseOrder())::iterator) Files.deleteIfExists(p);
        }
    }
}
