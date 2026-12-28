package space.vortexmc.android;

import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.nio.channels.FileChannel;
import java.nio.channels.FileLock;
import java.nio.channels.OverlappingFileLockException;
import java.nio.file.Files;
import java.nio.file.LinkOption;
import java.nio.file.Path;
import java.nio.file.StandardOpenOption;
import java.nio.file.StandardCopyOption;
import java.security.MessageDigest;
import java.util.ArrayList;
import java.util.Collections;
import java.util.Comparator;
import java.util.List;
import java.util.UUID;

/** Safe local copy of complete Java worlds between already staged game homes. */
public final class WorldTransfer {
    private WorldTransfer() {}

    /** Returns complete, copyable world directory names from {@code home/saves}. */
    public static List<String> list(File home) throws Exception {
        File saves = savesDirectory(home, false);
        File[] children = saves.listFiles();
        if (children == null) throw new IOException("Cannot read worlds folder");
        List<String> worlds = new ArrayList<>();
        for (File child : children) {
            if (!isRealDirectory(child.toPath())) continue;
            String name = child.getName();
            try {
                validateName(name);
                try (WorldLock ignored = acquireWorldLock(child.toPath())) {
                    inspectWorld(child.toPath());
                    worlds.add(name);
                }
            } catch (Exception ignored) { /* Omit incomplete or unsafe folders from selection. */ }
        }
        Collections.sort(worlds, String.CASE_INSENSITIVE_ORDER);
        return worlds;
    }

    /** Copies a complete world without replacing the source or any target entry. */
    public static File copy(File sourceHome, String worldName, File targetHome) throws Exception {
        validateName(worldName);
        File sourceSaves = savesDirectory(sourceHome, false);
        File targetSaves = savesDirectory(targetHome, true);
        Path source = sourceSaves.toPath().resolve(worldName).toRealPath(LinkOption.NOFOLLOW_LINKS);
        if (!source.startsWith(sourceSaves.toPath()) || !isRealDirectory(source)) throw new IOException("Unsafe world folder");
        try (WorldLock ignored = acquireWorldLock(source)) {
            inspectWorld(source);
            byte[] expected = digestTree(source);

            Path target = targetSaves.toPath().resolve(worldName);
            if (Files.exists(target, LinkOption.NOFOLLOW_LINKS)) throw new IOException("A world with that name already exists");
            Path staging = targetSaves.toPath().resolve(".vortex-world-transfer-" + UUID.randomUUID());
            try {
                copyTree(source, staging, true);
                inspectWorld(staging);
                if (!MessageDigest.isEqual(expected, digestTree(staging))) throw new IOException("World integrity check failed");
                // The lock excludes Minecraft while the source is being copied and verified.
                inspectWorld(source);
                if (!MessageDigest.isEqual(expected, digestTree(source))) throw new IOException("Source world changed during transfer");
                if (Files.exists(target, LinkOption.NOFOLLOW_LINKS)) throw new IOException("A world with that name already exists");
                try {
                    Files.move(staging, target, StandardCopyOption.ATOMIC_MOVE);
                } catch (java.nio.file.AtomicMoveNotSupportedException e) {
                    throw new IOException("Target storage does not support a safe atomic world transfer", e);
                }
                return target.toFile();
            } finally {
                if (Files.exists(staging, LinkOption.NOFOLLOW_LINKS)) deleteTree(staging);
            }
        }
    }

    private static File savesDirectory(File home, boolean create) throws Exception {
        if (home == null) throw new IllegalArgumentException("Game home is required");
        if (Files.isSymbolicLink(home.toPath())) throw new IOException("Game home cannot be a symbolic link");
        Path root = home.getCanonicalFile().toPath();
        if (!isRealDirectory(root)) throw new IOException("Game home is unavailable or unsafe");
        Path saves = root.resolve("saves");
        if (create && !Files.exists(saves, LinkOption.NOFOLLOW_LINKS)) {
            try { Files.createDirectory(saves); }
            catch (java.nio.file.FileAlreadyExistsException raced) { /* Validate the entry below. */ }
        }
        if (!isRealDirectory(saves)) throw new IOException("Game home has no safe saves folder");
        return saves.toFile();
    }

    private static void inspectWorld(Path root) throws Exception {
        if (!isRealDirectory(root)) throw new IOException("World folder is unsafe");
        Path level = root.resolve("level.dat");
        if (!isRegularFile(level)) throw new IOException("World is incomplete: level.dat is missing");
        inspectTree(root);
    }

    private static void inspectTree(Path root) throws Exception {
        File[] entries = root.toFile().listFiles();
        if (entries == null) throw new IOException("Cannot read world contents");
        for (File entry : entries) {
            Path path = entry.toPath();
            if (Files.isSymbolicLink(path)) throw new IOException("World contains a symbolic link");
            if (root.equals(path.getParent()) && "session.lock".equals(entry.getName())) {
                if (!isRegularFile(path)) throw new IOException("World has an unsupported session.lock");
                continue;
            }
            if (isRealDirectory(path)) inspectTree(path);
            else if (!isRegularFile(path)) throw new IOException("World contains an unsupported file");
        }
    }

    private static void copyTree(Path source, Path target, boolean worldRoot) throws Exception {
        if (Files.isSymbolicLink(source)) throw new IOException("World contains a symbolic link");
        if (isRealDirectory(source)) {
            Files.createDirectory(target);
            File[] entries = source.toFile().listFiles();
            if (entries == null) throw new IOException("Cannot read world contents");
            for (File entry : entries) {
                String name = entry.getName();
                validateName(name);
                if (worldRoot && "session.lock".equals(name)) continue;
                copyTree(entry.toPath(), target.resolve(name), false);
            }
        } else if (isRegularFile(source)) {
            try (FileInputStream in = new FileInputStream(source.toFile());
                 FileOutputStream out = new FileOutputStream(target.toFile())) {
                byte[] buffer = new byte[65536];
                int count;
                while ((count = in.read(buffer)) != -1) out.write(buffer, 0, count);
                out.getFD().sync();
            }
        } else throw new IOException("World contains an unsupported file");
    }

    private static byte[] digestTree(Path root) throws Exception {
        MessageDigest digest = MessageDigest.getInstance("SHA-256");
        digestEntry(root, root, digest);
        return digest.digest();
    }

    private static void digestEntry(Path root, Path item, MessageDigest digest) throws Exception {
        String relative = root.equals(item) ? "" : root.relativize(item).toString().replace(File.separatorChar, '/');
        if ("session.lock".equals(relative)) return;
        File file = item.toFile();
        if (Files.isSymbolicLink(item)) throw new IOException("World contains a symbolic link");
        if (isRealDirectory(item)) {
            digest.update((byte) 'D'); digest.update(relative.getBytes("UTF-8")); digest.update((byte) 0);
            File[] children = file.listFiles();
            if (children == null) throw new IOException("Cannot read world contents");
            List<File> ordered = new ArrayList<>(); Collections.addAll(ordered, children);
            Collections.sort(ordered, new Comparator<File>() { @Override public int compare(File a, File b) { return a.getName().compareTo(b.getName()); } });
            for (File child : ordered) digestEntry(root, child.toPath(), digest);
        } else if (isRegularFile(item)) {
            digest.update((byte) 'F'); digest.update(relative.getBytes("UTF-8")); digest.update((byte) 0);
            try (FileInputStream in = new FileInputStream(file)) {
                byte[] buffer = new byte[65536]; int count;
                while ((count = in.read(buffer)) != -1) digest.update(buffer, 0, count);
            }
        } else throw new IOException("World contains an unsupported file");
    }

    private static boolean isRealDirectory(Path path) {
        return Files.isDirectory(path, LinkOption.NOFOLLOW_LINKS) && !Files.isSymbolicLink(path);
    }
    private static boolean isRegularFile(Path path) {
        return Files.isRegularFile(path, LinkOption.NOFOLLOW_LINKS) && !Files.isSymbolicLink(path);
    }
    private static WorldLock acquireWorldLock(Path world) throws Exception {
        Path lockPath = world.resolve("session.lock");
        if (!Files.exists(lockPath, LinkOption.NOFOLLOW_LINKS)) return new WorldLock(null, null);
        if (!isRegularFile(lockPath)) throw new IOException("World has an unsupported session.lock");
        FileChannel channel = null;
        try {
            channel = FileChannel.open(lockPath, StandardOpenOption.READ, StandardOpenOption.WRITE);
            FileLock lock;
            try { lock = channel.tryLock(); }
            catch (OverlappingFileLockException active) { throw new IOException("World is open in another game session", active); }
            if (lock == null) throw new IOException("World is open in another game session");
            return new WorldLock(channel, lock);
        } catch (Exception failure) {
            if (channel != null) try { channel.close(); } catch (IOException ignored) {}
            throw failure;
        }
    }
    private static final class WorldLock implements AutoCloseable {
        final FileChannel channel; final FileLock lock;
        WorldLock(FileChannel channel, FileLock lock) { this.channel = channel; this.lock = lock; }
        @Override public void close() throws IOException {
            if (lock != null) lock.release();
            if (channel != null) channel.close();
        }
    }
    private static void validateName(String name) {
        if (name == null || name.isEmpty() || name.length() > 255 || ".".equals(name) || "..".equals(name)
                || name.indexOf('/') >= 0 || name.indexOf('\\') >= 0 || name.indexOf('\0') >= 0)
            throw new IllegalArgumentException("Invalid world name");
    }
    private static void deleteTree(Path path) throws Exception {
        if (Files.isSymbolicLink(path)) throw new IOException("Refusing unsafe staging cleanup");
        if (isRealDirectory(path)) {
            File[] entries = path.toFile().listFiles();
            if (entries == null) throw new IOException("Cannot clean transfer staging");
            for (File entry : entries) deleteTree(entry.toPath());
        }
        Files.delete(path);
    }
}
