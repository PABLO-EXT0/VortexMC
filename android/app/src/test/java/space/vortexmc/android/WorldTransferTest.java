package space.vortexmc.android;

import static org.junit.Assert.*;

import org.junit.Test;

import java.io.File;
import java.nio.channels.FileChannel;
import java.nio.channels.FileLock;
import java.nio.file.Files;
import java.nio.file.StandardOpenOption;
import java.util.Arrays;
import java.util.List;

public final class WorldTransferTest {
    @Test public void listsOnlyCompleteWorldsAndCopiesWithIntegrity() throws Exception {
        File root = Files.createTempDirectory("world-transfer").toFile();
        try {
            File source = home(root, "source"); File target = home(root, "target");
            File world = world(source, "A World");
            Files.write(new File(world, "level.dat").toPath(), new byte[]{1, 2, 3});
            assertTrue(new File(world, "region").mkdir());
            Files.write(new File(world, "region/r.0.0.mca").toPath(), new byte[]{4, 5, 6, 7});
            new File(source, "saves/incomplete").mkdirs();
            assertEquals(Arrays.asList("A World"), WorldTransfer.list(source));

            File copied = WorldTransfer.copy(source, "A World", target);
            assertEquals(new File(target, "saves/A World").getCanonicalFile(), copied.getCanonicalFile());
            assertArrayEquals(new byte[]{1, 2, 3}, Files.readAllBytes(new File(copied, "level.dat").toPath()));
            assertArrayEquals(new byte[]{4, 5, 6, 7}, Files.readAllBytes(new File(copied, "region/r.0.0.mca").toPath()));
            Files.write(new File(copied, "level.dat").toPath(), new byte[]{9});
            assertArrayEquals(new byte[]{1, 2, 3}, Files.readAllBytes(new File(world, "level.dat").toPath()));
            try { WorldTransfer.copy(source, "A World", target); fail("existing destination must not be overwritten"); }
            catch (java.io.IOException expected) { }
        } finally { remove(root); }
    }

    @Test public void allowsStaleLockButSkipsItAndCreatesTargetSaves() throws Exception {
        File root = Files.createTempDirectory("world-transfer-lock").toFile();
        try {
            File source = home(root, "source"); File target = home(root, "target");
            File incomplete = world(source, "incomplete");
            try { WorldTransfer.copy(source, "incomplete", target); fail("level.dat is required"); }
            catch (java.io.IOException expected) { }
            File stale = world(source, "stale"); Files.write(new File(stale, "level.dat").toPath(), new byte[]{1, 2});
            Files.write(new File(stale, "session.lock").toPath(), new byte[]{0});
            assertTrue(WorldTransfer.list(source).contains("stale"));
            File targetSaves = new File(target, "saves"); assertTrue(targetSaves.delete());
            File copied = WorldTransfer.copy(source, "stale", target);
            assertTrue(targetSaves.isDirectory());
            assertFalse(new File(copied, "session.lock").exists());
            assertArrayEquals(new byte[]{1, 2}, Files.readAllBytes(new File(copied, "level.dat").toPath()));
        } finally { remove(root); }
    }

    @Test public void rejectsActiveSessionLock() throws Exception {
        File root = Files.createTempDirectory("world-transfer-active-lock").toFile();
        try {
            File source = home(root, "source"); File target = home(root, "target");
            File active = world(source, "active"); Files.write(new File(active, "level.dat").toPath(), new byte[]{1});
            File lockFile = new File(active, "session.lock"); Files.write(lockFile.toPath(), new byte[]{0});
            try (FileChannel channel = FileChannel.open(lockFile.toPath(), StandardOpenOption.READ, StandardOpenOption.WRITE);
                 FileLock held = channel.lock()) {
                assertFalse(WorldTransfer.list(source).contains("active"));
                try { WorldTransfer.copy(source, "active", target); fail("active lock must be rejected"); }
                catch (java.io.IOException expected) { }
            }
            assertEquals(0, new File(target, "saves").list().length);
        } finally { remove(root); }
    }

    @Test public void rejectsTraversalAndSymbolicLinks() throws Exception {
        File root = Files.createTempDirectory("world-transfer-links").toFile();
        try {
            File source = home(root, "source"); File target = home(root, "target");
            File real = world(source, "real"); Files.write(new File(real, "level.dat").toPath(), new byte[]{1});
            try { Files.createSymbolicLink(new File(source, "saves/linked").toPath(), real.toPath()); }
            catch (UnsupportedOperationException | java.io.IOException | SecurityException unavailable) { return; }
            assertFalse(WorldTransfer.list(source).contains("linked"));
            try { WorldTransfer.copy(source, "../outside", target); fail("traversal must be rejected"); }
            catch (IllegalArgumentException expected) { }
            try { WorldTransfer.copy(source, "linked", target); fail("linked world must be rejected"); }
            catch (java.io.IOException expected) { }
            assertEquals(0, new File(target, "saves").list().length);
        } finally { remove(root); }
    }

    private static File home(File root, String name) throws Exception {
        File home = new File(root, name); assertTrue(home.mkdirs()); assertTrue(new File(home, "saves").mkdir()); return home;
    }
    private static File world(File home, String name) throws Exception {
        File world = new File(home, "saves/" + name); assertTrue(world.mkdir()); return world;
    }
    private static void remove(File file) throws Exception {
        if (file == null || !Files.exists(file.toPath(), java.nio.file.LinkOption.NOFOLLOW_LINKS)) return;
        if (Files.isSymbolicLink(file.toPath())) { Files.delete(file.toPath()); return; }
        File[] children = file.listFiles(); if (children != null) for (File child : children) remove(child);
        Files.delete(file.toPath());
    }
}
