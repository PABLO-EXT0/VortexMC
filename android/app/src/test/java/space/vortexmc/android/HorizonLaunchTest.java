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
        for (String name : new String[]{"horizon-resources.json","android-downloads-v2.json","audio-complete.json"})
            assertTrue(new File(data, name).createNewFile());
        HorizonLaunch.validateHome(root, home);
        File outside = temp.newFolder("outside");
        Files.createSymbolicLink(new File(outside, ".local").toPath(), new File(home, ".local").toPath());
        assertThrows(IOException.class, () -> HorizonLaunch.validateHome(root, outside));
    }
}
