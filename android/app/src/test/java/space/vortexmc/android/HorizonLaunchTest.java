package space.vortexmc.android;

import java.io.File;
import java.io.IOException;
import java.nio.file.Files;
import org.junit.Rule;
import org.junit.Test;
import org.junit.rules.TemporaryFolder;
import static org.junit.Assert.*;

public class HorizonLaunchTest {
    @Rule public TemporaryFolder temp = new TemporaryFolder();

    @Test public void onlyPreparedInstanceHomesAreAccepted() throws Exception {
        File root = temp.getRoot();
        File home = temp.newFolder("game-homes", "scope", "instance");
        assertThrows(IOException.class, () -> HorizonLaunch.validateHome(root, home));
        File data = new File(home, ".local/horizon-client/26.3");
        assertTrue(data.mkdirs());
        writeResources(data);
        HorizonLaunch.validateHome(root, home);
        File outside = temp.newFolder("outside");
        Files.createSymbolicLink(new File(outside, ".local").toPath(), new File(home, ".local").toPath());
        assertThrows(IOException.class, () -> HorizonLaunch.validateHome(root, outside));
    }

    private static void writeResources(File dir) throws IOException {
        assertTrue(new File(dir,"assets").mkdir());
        for (String name : HorizonLaunch.MARKERS)
            Files.write(new File(dir,name).toPath(), "{}".getBytes(java.nio.charset.StandardCharsets.UTF_8));
    }

    @Test public void incompleteImportRollsBackAndRetryDoesNotReplaceData() throws Exception {
        File home = temp.newFolder("game-homes","scope","new-instance").getCanonicalFile();
        File parent = new File(home,".local/horizon-client");
        assertThrows(IOException.class, () -> GameHome.stageResources(home, dir -> {
            writeResources(dir);
            Files.delete(new File(dir,"asset-index.json").toPath());
        }));
        assertEquals(0,parent.list().length);
        GameHome.stageResources(home,HorizonLaunchTest::writeResources);
        HorizonLaunch.validateHome(temp.getRoot(),home);
        assertThrows(IOException.class, () -> GameHome.stageResources(home, dir -> fail("Would overwrite")));
        assertEquals(1,parent.list().length);
    }

    @Test public void redirectedResourceParentIsRejectedBeforeCopy() throws Exception {
        File home=temp.newFolder("game-homes","scope","instance").getCanonicalFile();
        File outside=temp.newFolder("external");
        Files.createSymbolicLink(new File(home,".local").toPath(),outside.toPath());
        assertThrows(IOException.class, () -> GameHome.stageResources(home, dir -> fail("Escaped")));
        assertEquals(0,outside.list().length);
    }
}
