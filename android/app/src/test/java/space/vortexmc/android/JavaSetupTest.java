package space.vortexmc.android;

import java.io.*;
import java.nio.file.*;
import org.json.*;
import org.junit.*;
import org.junit.rules.TemporaryFolder;
import static org.junit.Assert.*;

@org.junit.runner.RunWith(org.robolectric.RobolectricTestRunner.class)
@org.robolectric.annotation.Config(sdk = 35)
public class JavaSetupTest {
    @Rule public TemporaryFolder temp = new TemporaryFolder();

    @Test public void unsupportedVersionMakesNoFiles() throws Exception {
        File root = temp.getRoot();
        try {
            JavaSetup.prepare(root, new JSONObject().put("version","1.8").put("loader","fabric"));
            fail();
        } catch (IOException expected) { assertEquals(0, root.list().length); }
    }

    @Test public void optInDownloadFromEmptyDirectory() throws Exception {
        Assume.assumeTrue("1".equals(System.getenv("VORTEX_TEST_LIVE_JAVA")));
        File root = temp.getRoot();
        JSONObject cmd = new JSONObject().put("version","1.21.4").put("loader","fabric");
        String status = JavaSetup.prepare(root,cmd);
        assertTrue(status.contains(FabricLibraries.VERSION));
        assertEquals(status, JavaSetup.prepare(root, cmd));
    }

    @Test public void actualAndroidArchiveAndFabricReopen() throws Exception {
        File fixtures = new File("../build");
        File archive = new File(fixtures, "java21.tar.xz");
        Assume.assumeTrue(archive.exists() && new File(fixtures, "fabric-profile.json").exists()
                && new File(fixtures, "fabric-list.json").exists());
        File root = temp.getRoot();
        String stable = FabricProfile.stableLoader("1.21.4", new JSONArray(new String(
                Files.readAllBytes(new File(fixtures, "fabric-list.json").toPath()), "UTF-8")));
        Files.copy(archive.toPath(), new File(root,"java21.tar.xz").toPath());
        Files.copy(new File(fixtures,"fabric-profile.json").toPath(),new File(root,"fabric-1.21.4-"+stable+".json").toPath());
        assertEquals(FabricLibraries.VERSION, stable);
        Path jars = new File(fixtures, "fabric-jars").toPath();
        try (java.util.stream.Stream<Path> paths = Files.walk(jars)) {
            for (Path jar : (Iterable<Path>)paths::iterator) {
                if (!Files.isRegularFile(jar)) continue;
                Path dest = new File(root,"libraries").toPath().resolve(jars.relativize(jar));
                Files.createDirectories(dest.getParent());
                Files.copy(jar, dest);
            }
        }
        JSONObject cmd = new JSONObject().put("version","1.21.4").put("loader","fabric");
        String result = JavaSetup.prepare(root, cmd);
        assertTrue(result.contains(stable));
        assertFalse(new File(root,"java21.tar.xz").exists());
        assertEquals(result, JavaSetup.prepare(root,cmd));
        assertTrue(JavaSetup.prepare(root,cmd.put("loader","vanilla")).contains("Vanilla"));
    }
}
