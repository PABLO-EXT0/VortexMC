package space.vortexmc.android;

import java.io.ByteArrayInputStream;
import java.io.File;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;
import org.junit.Rule;
import org.junit.Test;
import org.junit.rules.TemporaryFolder;
import static org.junit.Assert.*;

public class HorizonSetupTest {
    @Rule public TemporaryFolder temp=new TemporaryFolder();

    @Test public void corruptedArchiveIsRejectedAndScratchCannotDeleteHomes() throws Exception {
        File root=temp.getRoot().getCanonicalFile();
        File scratch=Files.createTempDirectory(root.toPath(),".horizon-install-").toFile();
        Path zip=new File(scratch,"engine-data.zip").toPath();
        assertThrows(IOException.class, () -> HorizonSetup.copyTables(new ByteArrayInputStream(new byte[]{42}),zip));
        File home=temp.newFolder("game-homes","scope","instance").getCanonicalFile();
        assertThrows(IOException.class, () -> GameHome.clearSetup(home,root));
        GameHome.clearSetup(scratch,root);
        assertFalse(scratch.exists());
        assertTrue(home.isDirectory());
    }

    @Test public void newlyPreparedTablesMoveAsOneDirectoryAndLeaveWorldsAlone() throws Exception {
        File root=temp.getRoot().getCanonicalFile();
        File home=temp.newFolder("game-homes","scope","instance").getCanonicalFile();
        File world=new File(home,"saves/Original");
        assertTrue(world.mkdirs());
        Path scratch=Files.createTempDirectory(root.toPath(),".horizon-install-");
        Path source=Files.createDirectory(scratch.resolve("26.3"));
        Files.createDirectory(source.resolve("assets"));
        for(String marker:HorizonLaunch.MARKERS) Files.write(source.resolve(marker),new byte[]{123,125});
        GameHome.stageResources(home, target -> Files.move(source,target.toPath(),
                StandardCopyOption.ATOMIC_MOVE,StandardCopyOption.REPLACE_EXISTING));
        GameHome.clearSetup(scratch.toFile(),root);
        HorizonLaunch.validateHome(root,home);
        assertTrue(world.isDirectory());
        assertEquals("Downloading verified resources",HorizonSetup.stage((1L<<32)|4500));
    }
}
