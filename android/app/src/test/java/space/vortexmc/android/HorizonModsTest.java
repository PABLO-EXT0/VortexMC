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
import java.util.UUID;
import java.util.zip.ZipEntry;
import java.util.zip.ZipOutputStream;

@RunWith(RobolectricTestRunner.class)
@Config(sdk = 35, manifest = Config.NONE)
public final class HorizonModsTest {
    private Context context;
    private File base, home, source;

    @Before public void setUp() throws Exception {
        context=RuntimeEnvironment.getApplication();
        base=new File(context.getCacheDir(),"horizon-mod-test-"+UUID.randomUUID());
        assertTrue(base.mkdirs()); home=new File(base,"instance-a"); assertTrue(home.mkdir()); source=new File(base,"selected.hmod");
    }

    @Test public void importsContentModOffAndTogglesInInstanceSwitchFile() throws Exception {
        writeMod(source,"sample_mod","Sample Mod","1.0.0","assets/sample_mod/lang/en_us.json");
        HorizonMods.Mod imported=HorizonMods.importMod(context,Uri.fromFile(source),home);
        assertEquals("sample_mod",imported.id); assertEquals("Sample Mod",imported.name); assertEquals("1.0.0",imported.version); assertFalse(imported.enabled);
        assertEquals(home.getCanonicalFile(),new File(home,"horizon-mods/sample_mod.hmod").getCanonicalFile().getParentFile().getParentFile());
        assertFalse(new String(Files.readAllBytes(new File(home,"horizon-mods.txt").toPath()), StandardCharsets.UTF_8).contains("mod.sample_mod:true"));
        HorizonMods.Mod enabled=HorizonMods.setEnabled(home,"sample_mod",true); assertTrue(enabled.enabled);
        assertTrue(new String(Files.readAllBytes(new File(home,"horizon-mods.txt").toPath()), StandardCharsets.UTF_8).contains("mod.sample_mod:true"));
        assertTrue(HorizonMods.list(home).get(0).enabled);
        HorizonMods.Mod disabled=HorizonMods.setEnabled(home,"sample_mod",false); assertFalse(disabled.enabled);
        assertFalse(HorizonMods.list(home).get(0).enabled);
        File second = new File(base,"instance-b"); assertTrue(second.mkdir()); assertTrue(HorizonMods.list(second).isEmpty());
    }

    @Test public void rejectsNativeModExtension() throws Exception {
        File nativeMod=new File(base,"native.hnmod"); writeMod(nativeMod,"native_mod","Native","1","mod.wasm");
        try { HorizonMods.importMod(context,Uri.fromFile(nativeMod),home); fail("expected native mod rejection"); }
        catch(java.io.IOException expected) { assertTrue(expected.getMessage().contains(".hnmod")); }
    }

    @Test public void rejectsBadManifestTraversalAndNonZip() throws Exception {
        writeMod(source,"Bad-ID","Bad","1","assets/a"); expectFailure("Invalid Horizon mod id");
        writeMod(source,"sample","Sample","1","../outside"); expectFailure("Unsafe path");
        Files.write(source.toPath(),"not a zip".getBytes(StandardCharsets.UTF_8)); expectFailure("valid Horizon .hmod");
        assertFalse(new File(home,"outside").exists());
    }

    @Test public void rejectsUnknownManifestFieldsAndDuplicateImports() throws Exception {
        writeMod(source,"sample_mod","Sample","1","assets/sample_mod/a");
        HorizonMods.importMod(context,Uri.fromFile(source),home);
        writeMod(source,"sample_mod","Sample","2","assets/sample_mod/b"); expectFailure("already installed");
        writeModWithManifest(source,"id = \"another\"\nname = \"Another\"\nversion = \"1\"\napi = \"0.2\"\ncapabilities = [\"registries\"]\nnetwork = true\n");
        expectFailure("Unknown horizon-mod.toml key");
    }

    private void expectFailure(String message) throws Exception {
        try { HorizonMods.importMod(context,Uri.fromFile(source),home); fail("expected rejection: "+message); }
        catch(java.io.IOException expected) { assertTrue(expected.getMessage(),expected.getMessage().contains(message)); }
    }
    private static void writeMod(File file,String id,String name,String version,String extra) throws Exception {
        String manifest="id = \""+id+"\"\nname = \""+name+"\"\nversion = \""+version+"\"\napi = \"0.2\"\ncapabilities = [\"registries\"]\n";
        writeModWithManifest(file,manifest,extra);
    }
    private static void writeModWithManifest(File file,String manifest) throws Exception { writeModWithManifest(file,manifest,"assets/example/file.txt"); }
    private static void writeModWithManifest(File file,String manifest,String extra) throws Exception {
        try(ZipOutputStream zip=new ZipOutputStream(new FileOutputStream(file))) {
            add(zip,"horizon-mod.toml",manifest); add(zip,extra,"example");
        }
    }
    private static void add(ZipOutputStream zip,String name,String content) throws Exception {
        zip.putNextEntry(new ZipEntry(name)); zip.write(content.getBytes(StandardCharsets.UTF_8)); zip.closeEntry();
    }
}
