package space.vortexmc.android;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertTrue;
import static org.junit.Assert.fail;

import android.content.Context;
import android.net.Uri;

import org.junit.Before;
import org.junit.Test;
import org.junit.runner.RunWith;
import org.robolectric.RuntimeEnvironment;
import org.robolectric.RobolectricTestRunner;
import org.robolectric.annotation.Config;

import java.io.File;
import java.io.FileOutputStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.util.List;
import java.util.UUID;
import java.util.jar.JarEntry;
import java.util.jar.JarOutputStream;

@RunWith(RobolectricTestRunner.class)
@Config(sdk = 35, manifest = Config.NONE)
public final class FabricModsTest {
    private Context context;
    private File base;
    private File home;
    private File source;

    @Before public void setUp() throws Exception {
        context = RuntimeEnvironment.getApplication();
        base = new File(context.getCacheDir(), "fabric-mod-test-" + UUID.randomUUID());
        assertTrue(base.mkdirs());
        home = new File(base, "instance-a");
        assertTrue(home.mkdir());
        source = new File(base, "selected.jar");
    }

    @Test public void importsSelectedClientJarIntoPerInstancePrivateMods() throws Exception {
        writeJar(source, "modid", "client", "assets/modid/file.txt");
        FabricMods.Mod mod = FabricMods.importJar(context, Uri.fromFile(source), home);
        assertEquals("modid", mod.id);
        assertEquals("Example mod", mod.name);
        assertEquals("1.2.3", mod.version);
        assertTrue(mod.enabled);
        assertTrue(mod.file.isFile());
        assertEquals(home.getCanonicalFile(), mod.file.getParentFile().getParentFile().getCanonicalFile());
        assertEquals(1, FabricMods.list(home).size());
    }

    @Test public void enableDisableAndListKeepModInItsInstanceOnly() throws Exception {
        writeJar(source, "cool_mod", "*", "assets/cool_mod/a");
        FabricMods.Mod imported = FabricMods.importJar(context, Uri.fromFile(source), home);
        File desktopStyleName = new File(imported.file.getParentFile(), "cool-mod-1.2.3.jar");
        assertTrue(imported.file.renameTo(desktopStyleName));
        assertEquals("cool_mod", FabricMods.list(home).get(0).id);
        FabricMods.Mod disabled = FabricMods.setEnabled(home, "cool_mod", false);
        assertFalse(disabled.enabled);
        assertEquals("cool-mod-1.2.3.jar.disabled", disabled.file.getName());
        File second = new File(base, "instance-b");
        try { FabricMods.list(second); fail("Missing homes must not be created by a mod operation"); }
        catch (java.io.IOException expected) { assertFalse(second.exists()); }
        assertTrue(second.mkdir());
        assertTrue(FabricMods.list(second).isEmpty());
        FabricMods.Mod enabled = FabricMods.setEnabled(home, "cool_mod", true);
        assertTrue(enabled.enabled);
        assertEquals("cool-mod-1.2.3.jar", enabled.file.getName());
        List<FabricMods.Mod> listed = FabricMods.list(home);
        assertEquals(1, listed.size());
        assertTrue(listed.get(0).enabled);
    }

    @Test public void rejectsServerOnlyMod() throws Exception {
        writeJar(source, "servermod", "server", "data/servermod/a");
        expectImportFailure("not compatible");
        assertEquals(0, FabricMods.list(home).size());
    }

    @Test public void rejectsInvalidIdAndMissingManifest() throws Exception {
        writeJar(source, "../bad", "client", "assets/a");
        expectImportFailure("Invalid Fabric mod id");
        writeJarWithoutManifest(source);
        expectImportFailure("does not contain fabric.mod.json");
    }

    @Test public void rejectsZipTraversalEntry() throws Exception {
        writeJar(source, "modid", "client", "../outside.txt");
        expectImportFailure("Unsafe path");
        assertFalse(new File(home, "outside.txt").exists());
    }

    @Test public void duplicateImportDoesNotOverwriteInstalledMod() throws Exception {
        writeJar(source, "modid", "client", "assets/modid/first.txt");
        FabricMods.Mod installed = FabricMods.importJar(context, Uri.fromFile(source), home);
        byte[] before = Files.readAllBytes(installed.file.toPath());
        writeJar(source, "modid", "client", "assets/modid/second.txt");
        expectImportFailure("already installed");
        assertTrue(java.util.Arrays.equals(before, Files.readAllBytes(installed.file.toPath())));
    }

    @Test public void rejectsSelectedSymbolicLink() throws Exception {
        writeJar(source, "modid", "client", "assets/modid/a");
        File link = new File(base, "linked.jar");
        Files.createSymbolicLink(link.toPath(), source.toPath());
        try {
            FabricMods.importJar(context, Uri.fromFile(link), home);
            fail("expected selected symlink to be rejected");
        } catch (java.io.IOException expected) { assertTrue(expected.getMessage().contains("regular file")); }
    }

    private void expectImportFailure(String text) throws Exception {
        try {
            FabricMods.importJar(context, Uri.fromFile(source), home);
            fail("expected import rejection containing " + text);
        } catch (java.io.IOException expected) { assertTrue(expected.getMessage(), expected.getMessage().contains(text)); }
    }

    private static void writeJar(File file, String id, String environment, String extraEntry) throws Exception {
        String json = "{\"schemaVersion\":1,\"id\":\"" + id + "\",\"version\":\"1.2.3\",\"name\":\"Example mod\",\"environment\":\"" + environment + "\"}";
        try (JarOutputStream out = new JarOutputStream(new FileOutputStream(file))) {
            add(out, "fabric.mod.json", json);
            add(out, extraEntry, "content");
        }
    }

    private static void writeJarWithoutManifest(File file) throws Exception {
        try (JarOutputStream out = new JarOutputStream(new FileOutputStream(file))) { add(out, "readme.txt", "no manifest"); }
    }

    private static void add(JarOutputStream out, String name, String content) throws Exception {
        out.putNextEntry(new JarEntry(name));
        out.write(content.getBytes(StandardCharsets.UTF_8));
        out.closeEntry();
    }
}
