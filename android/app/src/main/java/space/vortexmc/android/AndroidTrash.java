package space.vortexmc.android;

import android.content.Context;
import android.net.Uri;
import org.json.JSONArray;
import org.json.JSONObject;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.util.Arrays;
import java.util.Comparator;
import java.util.Locale;

/** Soft-delete trash bin for Android instances stored safely under private app storage. */
final class AndroidTrash {
    private static final String DIR = "trash";
    private static final int KEEP_DAYS = 30;

    private AndroidTrash() {}

    static File root(Context context) {
        return new File(context.getFilesDir(), DIR);
    }

    static JSONObject moveToTrash(Context context, Uri tree, String id) throws Exception {
        JSONObject meta = SafInstanceLibrary.readInstanceMetadata(context, tree, id);
        String name = meta.getString("name");
        File home = GameHome.stage(context, tree, id);
        File destRoot = new File(root(context), id);
        File destGame = new File(destRoot, "minecraft");
        if (destRoot.exists()) deleteRecursive(destRoot, root(context));
        if (!destGame.mkdirs()) throw new IOException("Cannot create trash entry folder");
        long bytes = copyDir(home, destGame);
        JSONObject envelope = new JSONObject()
                .put("id", id)
                .put("title", name)
                .put("loader", meta.optString("type", "vanilla").equals("horizon")
                        ? "horizon" : meta.optString("loader", "").isEmpty() ? "vanilla" : meta.optString("loader"))
                .put("version", meta.optString("mc_version", "1.21.4"))
                .put("size_bytes", bytes)
                .put("deleted_at", System.currentTimeMillis())
                .put("instance", meta);
        Files.write(new File(destRoot, "meta.json").toPath(),
                envelope.toString().getBytes(StandardCharsets.UTF_8));
        JSONObject list = SafInstanceLibrary.deleteInstance(context, tree, id, name);
        list.put("message", "Moved \"" + name + "\" to Trash.");
        list.put("trash", list(context).getJSONObject("trash"));
        return list;
    }

    static JSONObject restore(Context context, Uri tree, String id) throws Exception {
        File entry = safeEntry(context, id);
        File metaFile = new File(entry, "meta.json");
        if (!metaFile.isFile()) throw new IOException("Trash entry metadata is missing.");
        JSONObject env = new JSONObject(new String(Files.readAllBytes(metaFile.toPath()), StandardCharsets.UTF_8));
        JSONObject instanceMeta = env.getJSONObject("instance");
        JSONObject list = SafInstanceLibrary.restoreFromTrash(context, tree, instanceMeta, new File(entry, "minecraft"));
        deleteRecursive(entry, root(context));
        list.put("message", "Restored \"" + env.optString("title", id) + "\".");
        list.put("trash", list(context).getJSONObject("trash"));
        return list;
    }

    static JSONObject purge(Context context, String id) throws Exception {
        File entry = safeEntry(context, id);
        deleteRecursive(entry, root(context));
        JSONObject out = list(context);
        out.put("message", "Removed from Trash permanently.");
        return out;
    }

    static JSONObject empty(Context context) throws Exception {
        File dir = root(context);
        if (dir.isDirectory()) {
            File[] entries = dir.listFiles();
            if (entries != null) {
                for (File e : entries) deleteRecursive(e, dir);
            }
        }
        JSONObject out = list(context);
        out.put("message", "Trash emptied.");
        return out;
    }

    static JSONObject list(Context context) throws Exception {
        File dir = root(context);
        JSONArray rows = new JSONArray();
        long totalBytes = 0;
        long now = System.currentTimeMillis();
        long expiryMs = KEEP_DAYS * 86_400_000L;
        if (dir.isDirectory()) {
            File[] entries = dir.listFiles();
            if (entries != null) {
                Arrays.sort(entries, Comparator.comparingLong(File::lastModified).reversed());
                for (File entry : entries) {
                    if (!entry.isDirectory() || Files.isSymbolicLink(entry.toPath())) continue;
                    File metaFile = new File(entry, "meta.json");
                    if (!metaFile.isFile()) continue;
                    try {
                        JSONObject env = new JSONObject(new String(Files.readAllBytes(metaFile.toPath()), StandardCharsets.UTF_8));
                        long deletedAt = env.optLong("deleted_at", now);
                        long ageMs = Math.max(0, now - deletedAt);
                        if (ageMs >= expiryMs) {
                            deleteRecursive(entry, dir);
                            continue;
                        }
                        int daysLeft = Math.max(1, (int) Math.ceil((expiryMs - ageMs) / 86_400_000.0));
                        long bytes = env.optLong("size_bytes", 0);
                        totalBytes += bytes;
                        String loader = env.optString("loader", "vanilla");
                        String version = env.optString("version", "");
                        rows.put(new JSONObject()
                                .put("id", env.getString("id"))
                                .put("title", env.optString("title", entry.getName()))
                                .put("subtitle", loader + (version.isEmpty() ? "" : " · " + version))
                                .put("size_text", formatSize(bytes))
                                .put("left_text", daysLeft + (daysLeft == 1 ? " day left" : " days left"))
                                .put("can_restore", true)
                                .put("kind", "instance")
                                .put("kind_text", "Instance")
                                .put("island", "@" + env.getString("id"))
                                .put("days", daysLeft));
                    } catch (Exception ignored) { }
                }
            }
        }
        String summary = rows.length() == 0
                ? "Trash is empty · Kept " + KEEP_DAYS + " days"
                : rows.length() + (rows.length() == 1 ? " item · " : " items · ") + formatSize(totalBytes)
                        + " · Kept " + KEEP_DAYS + " days";
        JSONObject trash = new JSONObject()
                .put("items", rows)
                .put("summary", summary)
                .put("keep_days", KEEP_DAYS)
                .put("count_all", rows.length())
                .put("count_instances", rows.length());
        return new JSONObject().put("trash", trash);
    }

    private static File safeEntry(Context context, String id) throws IOException {
        if (id == null || id.isEmpty() || id.contains("/") || id.contains("\\") || ".".equals(id) || "..".equals(id)) {
            throw new IllegalArgumentException("Invalid trash id");
        }
        File base = root(context).getCanonicalFile();
        File entry = new File(base, id).getCanonicalFile();
        if (!entry.getParentFile().equals(base) || !entry.isDirectory()) {
            throw new IOException("Trash item not found.");
        }
        return entry;
    }

    private static long copyDir(File src, File dst) throws IOException {
        if (Files.isSymbolicLink(src.toPath())) return 0;
        long total = 0;
        File[] children = src.listFiles();
        if (children == null) return 0;
        byte[] buf = new byte[65536];
        for (File f : children) {
            if (Files.isSymbolicLink(f.toPath())) continue;
            File out = new File(dst, f.getName());
            if (f.isDirectory()) {
                if (!out.isDirectory() && !out.mkdirs()) throw new IOException("Failed to copy folder");
                total += copyDir(f, out);
            } else if (f.isFile()) {
                try (FileInputStream in = new FileInputStream(f); FileOutputStream os = new FileOutputStream(out)) {
                    int n;
                    while ((n = in.read(buf)) >= 0) {
                        os.write(buf, 0, n);
                        total += n;
                    }
                }
            }
        }
        return total;
    }

    private static void deleteRecursive(File target, File base) throws IOException {
        if (!target.exists()) return;
        File can = target.getCanonicalFile();
        File canBase = base.getCanonicalFile();
        if (!can.toPath().startsWith(canBase.toPath()) || can.equals(canBase)) {
            throw new IOException("Refused unsafe trash delete");
        }
        if (can.isDirectory()) {
            File[] children = can.listFiles();
            if (children != null) {
                for (File c : children) deleteRecursive(c, canBase);
            }
        }
        if (!can.delete()) throw new IOException("Failed to delete trash item");
    }

    private static String formatSize(long bytes) {
        if (bytes < 1024) return bytes + " B";
        if (bytes < 1024 * 1024) return String.format(Locale.US, "%.1f KiB", bytes / 1024.0);
        if (bytes < 1024L * 1024 * 1024) return String.format(Locale.US, "%.1f MiB", bytes / 1048576.0);
        return String.format(Locale.US, "%.2f GiB", bytes / 1073741824.0);
    }
}
