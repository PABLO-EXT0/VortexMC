package space.vortexmc.android;

import android.app.Activity;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.ContentValues;
import android.content.Context;
import android.content.Intent;
import android.net.Uri;
import android.os.Build;
import android.os.Environment;
import android.provider.MediaStore;
import org.json.JSONArray;
import org.json.JSONObject;
import java.io.BufferedOutputStream;
import java.io.BufferedReader;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStreamReader;
import java.io.OutputStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.text.SimpleDateFormat;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Date;
import java.util.List;
import java.util.Locale;
import java.util.zip.ZipEntry;
import java.util.zip.ZipOutputStream;

/** Instance inspection, content toggles, world backups to Downloads, and log viewer feeds. */
final class AndroidInstanceOps {
    private AndroidInstanceOps() {}

    static JSONObject inspect(Context context, Uri tree, String id) throws Exception {
        JSONObject meta = SafInstanceLibrary.readInstanceMetadata(context, tree, id);
        File home = GameHome.stage(context, tree, id);
        JSONObject stats = SessionHistory.read(home);
        String loader = meta.optString("type", "vanilla").equals("horizon")
                ? "horizon"
                : meta.optString("loader", "").isEmpty() ? "vanilla" : meta.optString("loader");
        String version = meta.optString("mc_version", "1.21.4");
        String name = meta.optString("name", id);

        JSONArray mods = scanFiles(new File(home, "mods"), ".jar", true);
        JSONArray packs = scanFiles(new File(home, "resourcepacks"), ".zip", false);
        JSONArray shaders = scanFiles(new File(home, "shaderpacks"), ".zip", false);
        JSONArray datapacks = scanFiles(new File(home, "datapacks"), ".zip", false);
        JSONArray worlds = scanWorlds(new File(home, "saves"));
        JSONArray shots = scanShots(new File(home, "screenshots"));

        long playtimeS = stats.optLong("playtime_s", 0);
        long sessions = stats.optLong("sessions", 0);
        long playedAt = stats.optLong("last_played", 0);

        JSONObject detail = new JSONObject()
                .put("id", id)
                .put("name", name)
                .put("loader", loader)
                .put("version", version)
                .put("is_horizon", "horizon".equals(loader))
                .put("playtime", formatDuration(playtimeS))
                .put("sessions", sessions + (sessions == 1 ? " session" : " sessions"))
                .put("last_played", playedAt > 0
                        ? new SimpleDateFormat("MMM d, yyyy", Locale.US).format(new Date(playedAt * 1000L))
                        : "Never")
                .put("worlds_count", worlds.length())
                .put("shots_count", shots.length())
                .put("mods", mods)
                .put("resourcepacks", packs)
                .put("shaderpacks", shaders)
                .put("datapacks", datapacks)
                .put("worlds", worlds)
                .put("screenshots", shots);
        return new JSONObject().put("instance_detail", detail);
    }

    static JSONObject toggleItem(Context context, Uri tree, String id, String tab, String filename) throws Exception {
        File home = GameHome.stage(context, tree, id);
        File dir = resolveContentDir(home, tab);
        File target = safeChildFile(dir, filename);
        if (!target.exists()) throw new IOException("Item not found.");
        String name = target.getName();
        File next = name.endsWith(".disabled")
                ? new File(dir, name.substring(0, name.length() - ".disabled".length()))
                : new File(dir, name + ".disabled");
        if (next.exists()) throw new IOException("A conflicting file already exists.");
        if (!target.renameTo(next)) throw new IOException("Could not toggle item state.");
        GameHome.archive(context, tree, id, home);
        return inspect(context, tree, id);
    }

    static JSONObject removeItem(Context context, Uri tree, String id, String tab, String filename) throws Exception {
        File home = GameHome.stage(context, tree, id);
        File dir = resolveContentDir(home, tab);
        File target = safeChildFile(dir, filename);
        deleteTree(target, dir);
        GameHome.archive(context, tree, id, home);
        return inspect(context, tree, id);
    }

    static JSONObject backupWorlds(Activity activity, Uri tree, String id) throws Exception {
        JSONObject meta = SafInstanceLibrary.readInstanceMetadata(activity, tree, id);
        String instName = meta.optString("name", id).replaceAll("[^A-Za-z0-9._-]", "_");
        File home = GameHome.stage(activity, tree, id);
        File saves = new File(home, "saves");
        if (!saves.isDirectory() || saves.listFiles() == null || saves.listFiles().length == 0) {
            throw new IOException("This instance has no saved worlds yet.");
        }
        String stamp = new SimpleDateFormat("yyyyMMdd-HHmmss", Locale.US).format(new Date());
        String archiveName = instName + "-worlds-" + stamp + ".zip";
        String savedLocation;
        if (Build.VERSION.SDK_INT >= 29) {
            ContentValues cv = new ContentValues();
            cv.put(MediaStore.Downloads.DISPLAY_NAME, archiveName);
            cv.put(MediaStore.Downloads.MIME_TYPE, "application/zip");
            cv.put(MediaStore.Downloads.RELATIVE_PATH, Environment.DIRECTORY_DOWNLOADS + "/VortexMC-Backups");
            Uri outUri = activity.getContentResolver().insert(MediaStore.Downloads.EXTERNAL_CONTENT_URI, cv);
            if (outUri == null) throw new IOException("Could not create backup in Downloads.");
            try (OutputStream os = activity.getContentResolver().openOutputStream(outUri)) {
                if (os == null) throw new IOException("Could not open Downloads backup stream.");
                zipDirectory(saves, os);
            }
            savedLocation = "Downloads/VortexMC-Backups/" + archiveName;
        } else {
            File dir = new File(Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_DOWNLOADS), "VortexMC-Backups");
            if (!dir.isDirectory() && !dir.mkdirs()) throw new IOException("Cannot create backup directory.");
            File out = new File(dir, archiveName);
            try (FileOutputStream fos = new FileOutputStream(out)) {
                zipDirectory(saves, fos);
            }
            savedLocation = out.getAbsolutePath();
        }
        return new JSONObject().put("notification", new JSONObject()
                .put("id", "backup-" + stamp)
                .put("title", "Worlds backed up")
                .put("body", savedLocation)
                .put("level", "info"));
    }

    static JSONObject collectLogs(Context context, Uri tree, String source, String instanceId, String lastCrashLog) {
        JSONArray lines = new JSONArray();
        String gameState = "stopped";
        try {
            if ("game".equals(source) && tree != null && instanceId != null && !instanceId.isEmpty()) {
                File home = GameHome.stage(context, tree, instanceId);
                File latest = new File(home, "logs/latest.log");
                File horizonErr = new File(home, "horizon-android-error.txt");
                if (latest.isFile()) {
                    appendFileTail(latest, lines, 200);
                }
                if (horizonErr.isFile()) {
                    appendFileTail(horizonErr, lines, 50);
                }
                if (lines.length() == 0 && lastCrashLog != null && !lastCrashLog.isEmpty()) {
                    for (String line : lastCrashLog.split("\n")) lines.put(line);
                }
            } else {
                Process p = new ProcessBuilder("logcat", "-d", "-t", "180", "-v", "time",
                        "VortexMC:V", "Horizon:V", "VortexJavaGame:V", "AndroidRuntime:E", "*:S")
                        .redirectErrorStream(true).start();
                try (BufferedReader br = new BufferedReader(new InputStreamReader(p.getInputStream(), StandardCharsets.UTF_8))) {
                    String line;
                    while ((line = br.readLine()) != null) lines.put(line);
                }
            }
            if (lines.length() == 0 && lastCrashLog != null && !lastCrashLog.isEmpty()) {
                for (String line : lastCrashLog.split("\n")) lines.put(line);
            }
        } catch (Exception e) {
            lines.put("Unable to read log stream: " + e.getMessage());
        }
        try {
            return new JSONObject().put("logs", new JSONObject()
                    .put("source", source == null ? "launcher" : source)
                    .put("instance_id", instanceId == null ? "" : instanceId)
                    .put("game_state", gameState)
                    .put("lines", lines));
        } catch (Exception ignored) {
            return new JSONObject();
        }
    }

    static void copyOrShareLogs(Activity activity, String text, boolean share) {
        if (text == null || text.isEmpty()) text = "(No log output yet)";
        ClipboardManager cb = activity.getSystemService(ClipboardManager.class);
        if (cb != null) cb.setPrimaryClip(ClipData.newPlainText("VortexMC Logs", text));
        if (share) {
            Intent send = new Intent(Intent.ACTION_SEND)
                    .setType("text/plain")
                    .putExtra(Intent.EXTRA_SUBJECT, "VortexMC Logs")
                    .putExtra(Intent.EXTRA_TEXT, text);
            activity.startActivity(Intent.createChooser(send, "Share logs"));
        }
    }

    private static JSONArray scanFiles(File dir, String ext, boolean modFiles) {
        JSONArray arr = new JSONArray();
        if (!dir.isDirectory()) return arr;
        File[] list = dir.listFiles();
        if (list == null) return arr;
        Arrays.sort(list, (a, b) -> a.getName().compareToIgnoreCase(b.getName()));
        for (File f : list) {
            if (!f.isFile() || f.getName().startsWith(".")) continue;
            String n = f.getName();
            boolean disabled = n.endsWith(".disabled");
            String base = disabled ? n.substring(0, n.length() - ".disabled".length()) : n;
            if (modFiles && !base.toLowerCase(Locale.ROOT).endsWith(ext)) continue;
            if (!modFiles && !base.toLowerCase(Locale.ROOT).endsWith(".zip")) continue;
            try {
                arr.put(new JSONObject()
                        .put("file", n)
                        .put("name", base.replaceAll("(?i)[.](jar|zip)$", ""))
                        .put("detail", formatSize(f.length()))
                        .put("enabled", !disabled));
            } catch (Exception ignored) { }
        }
        return arr;
    }

    private static JSONArray scanWorlds(File saves) {
        JSONArray arr = new JSONArray();
        if (!saves.isDirectory()) return arr;
        File[] list = saves.listFiles();
        if (list == null) return arr;
        Arrays.sort(list, (a, b) -> Long.compare(b.lastModified(), a.lastModified()));
        for (File f : list) {
            if (!f.isDirectory() || f.getName().startsWith(".")) continue;
            if (!new File(f, "level.dat").isFile()) continue;
            try {
                arr.put(new JSONObject()
                        .put("file", f.getName())
                        .put("name", f.getName())
                        .put("detail", new SimpleDateFormat("MMM d, HH:mm", Locale.US).format(new Date(f.lastModified()))));
            } catch (Exception ignored) { }
        }
        return arr;
    }

    private static JSONArray scanShots(File shots) {
        JSONArray arr = new JSONArray();
        if (!shots.isDirectory()) return arr;
        File[] list = shots.listFiles();
        if (list == null) return arr;
        Arrays.sort(list, (a, b) -> Long.compare(b.lastModified(), a.lastModified()));
        for (File f : list) {
            if (!f.isFile() || !f.getName().toLowerCase(Locale.ROOT).endsWith(".png")) continue;
            try {
                arr.put(new JSONObject()
                        .put("file", f.getName())
                        .put("name", f.getName())
                        .put("detail", formatSize(f.length())));
            } catch (Exception ignored) { }
        }
        return arr;
    }

    private static File resolveContentDir(File home, String tab) throws IOException {
        String folder;
        switch (tab == null ? "" : tab) {
            case "mods": folder = "mods"; break;
            case "packs": case "resourcepacks": folder = "resourcepacks"; break;
            case "shaders": case "shaderpacks": folder = "shaderpacks"; break;
            case "datapacks": folder = "datapacks"; break;
            case "saves": folder = "saves"; break;
            default: throw new IOException("Unsupported content tab: " + tab);
        }
        return new File(home, folder);
    }

    private static File safeChildFile(File dir, String name) throws IOException {
        if (name == null || name.isEmpty() || name.contains("/") || name.contains("\\") || ".".equals(name) || "..".equals(name)) {
            throw new IOException("Invalid filename");
        }
        File canDir = dir.getCanonicalFile();
        File target = new File(canDir, name).getCanonicalFile();
        if (!target.getParentFile().equals(canDir)) throw new IOException("Unsafe path");
        return target;
    }

    private static void deleteTree(File target, File base) throws IOException {
        File can = target.getCanonicalFile();
        File canBase = base.getCanonicalFile();
        if (!can.toPath().startsWith(canBase.toPath()) || can.equals(canBase)) throw new IOException("Unsafe delete");
        if (can.isDirectory()) {
            File[] children = can.listFiles();
            if (children != null) for (File c : children) deleteTree(c, canBase);
        }
        if (!can.delete()) throw new IOException("Could not remove item");
    }

    private static void zipDirectory(File rootDir, OutputStream out) throws IOException {
        try (ZipOutputStream zos = new ZipOutputStream(new BufferedOutputStream(out))) {
            zipChildren(rootDir, "", zos);
        }
    }

    private static void zipChildren(File dir, String prefix, ZipOutputStream zos) throws IOException {
        File[] files = dir.listFiles();
        if (files == null) return;
        byte[] buf = new byte[32768];
        for (File f : files) {
            if (Files.isSymbolicLink(f.toPath())) continue;
            String entryName = prefix.isEmpty() ? f.getName() : prefix + "/" + f.getName();
            if (f.isDirectory()) {
                zipChildren(f, entryName, zos);
            } else if (f.isFile()) {
                zos.putNextEntry(new ZipEntry(entryName));
                try (FileInputStream in = new FileInputStream(f)) {
                    int n;
                    while ((n = in.read(buf)) >= 0) zos.write(buf, 0, n);
                }
                zos.closeEntry();
            }
        }
    }

    private static void appendFileTail(File file, JSONArray dest, int maxLines) throws IOException {
        List<String> all = Files.readAllLines(file.toPath(), StandardCharsets.UTF_8);
        int start = Math.max(0, all.size() - maxLines);
        for (int i = start; i < all.size(); i++) dest.put(all.get(i));
    }

    private static String formatDuration(long s) {
        if (s < 60) return s + "s";
        long mins = s / 60;
        if (mins < 60) return mins + "m";
        return (mins / 60) + "h " + (mins % 60) + "m";
    }

    private static String formatSize(long bytes) {
        if (bytes < 1024) return bytes + " B";
        if (bytes < 1048576) return String.format(Locale.US, "%.1f KiB", bytes / 1024.0);
        return String.format(Locale.US, "%.1f MiB", bytes / 1048576.0);
    }
}
