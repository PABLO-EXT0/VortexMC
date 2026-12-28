package space.vortexmc.android;

import java.io.*;
import java.nio.file.Files;
import java.util.zip.*;
import org.junit.Rule;
import org.junit.Test;
import org.junit.rules.TemporaryFolder;
import static org.junit.Assert.*;

public class InstancePacksTest {
    @Rule public TemporaryFolder temp=new TemporaryFolder();

    private File pack(String entry) throws Exception {
        File file=temp.newFile();
        try(ZipOutputStream zip=new ZipOutputStream(new FileOutputStream(file))) {
            zip.putNextEntry(new ZipEntry(entry));
            zip.write(new byte[]{123,125});
            zip.closeEntry();
        }
        return file;
    }

    @Test public void archivesMustMatchSelectedTypeAndRejectTraversal() throws Exception {
        File resource=pack("pack.mcmeta");
        InstancePacks.validate(resource,InstancePacks.Kind.RESOURCE);
        assertThrows(IOException.class,()->InstancePacks.validate(resource,InstancePacks.Kind.SHADER));
        InstancePacks.validate(pack("shaders/test.fsh"),InstancePacks.Kind.SHADER);
        assertThrows(IOException.class,()->InstancePacks.validate(pack("shaders/../bad"),InstancePacks.Kind.SHADER));
    }

    @Test public void togglesAreIsolatedAndCannotOverwriteOrEscape() throws Exception {
        File home=temp.newFolder();
        InstancePacks.Kind kind=InstancePacks.Kind.RESOURCE;
        java.nio.file.Path dir=InstancePacks.directory(home,kind);
        Files.copy(pack("pack.mcmeta").toPath(),dir.resolve("pack.zip"));
        InstancePacks.toggle(home,kind,"pack.zip");
        assertEquals("pack.zip.disabled",InstancePacks.list(home,kind).get(0));
        assertTrue(InstancePacks.list(temp.newFolder(),kind).isEmpty());
        Files.createFile(dir.resolve("pack.zip"));
        assertThrows(IOException.class,()->InstancePacks.toggle(home,kind,"pack.zip.disabled"));
        assertThrows(IOException.class,()->InstancePacks.toggle(home,kind,"../bad.zip"));
        assertEquals(0,Files.size(dir.resolve("pack.zip")));
        Files.delete(dir.resolve("pack.zip"));
        InstancePacks.toggle(home,kind,"pack.zip.disabled");
        assertTrue(Files.size(dir.resolve("pack.zip"))>0);
    }
}
