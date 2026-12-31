package space.vortexmc.android;

import org.json.JSONArray;
import org.json.JSONObject;
import java.io.File;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.AtomicMoveNotSupportedException;
import java.nio.file.Files;
import java.nio.file.LinkOption;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;
import java.util.Locale;

/** Private, per-instance play totals and a short log containing no identifying data. */
final class SessionHistory {
    private static final String FILE = ".vortex-play-stats.json";
    private static final int RECENT_LIMIT = 20;
    private static final long MAX_BYTES = 64 * 1024;

    private SessionHistory() {}

    static void record(File home, long elapsedSeconds, int status) {
        record(home, elapsedSeconds, status, false, 0);
    }

    static int systemReason(android.content.Context context, boolean horizon, long since) {
        // Never copy descriptions, process arguments, user names, or stack traces.
        if (android.os.Build.VERSION.SDK_INT < 30) return 0;
        try {
            android.app.ActivityManager manager=context.getSystemService(android.app.ActivityManager.class);
            String process=context.getPackageName()+(horizon ? ":horizon" : ":game");
            for (android.app.ApplicationExitInfo event : manager.getHistoricalProcessExitReasons(null,0,20)) {
                if (event.getTimestamp() >= since && process.equals(event.getProcessName())) return event.getReason();
            }
        } catch (RuntimeException ignored) { }
        return 0;
    }

    static synchronized void record(File home, long elapsedSeconds, int status, boolean horizon, int reason) {
        try {
            Path directory = checkedHome(home);
            Path destination = directory.resolve(FILE);
            rejectLink(destination);
            JSONObject stats = readAt(destination);
            long duration = Math.max(0, elapsedSeconds);
            long total = Math.max(0, stats.optLong("playtime_s", 0));
            long sessions = Math.max(0, stats.optLong("sessions", 0));
            long previousLongest = Math.max(0, stats.optLong("longest_session_s", 0));
            long now = System.currentTimeMillis() / 1000;
            JSONArray recent = cleanRecent(stats.optJSONArray("recent"));
            JSONArray next = new JSONArray();
            String outcome = status == 0 ? "Session completed" : "Session ended unexpectedly";
            next.put(outcome + " · " + formatDuration(duration));
            for (int i = 0; i < recent.length() && i < RECENT_LIMIT - 1; i++) next.put(recent.optString(i));
            JSONArray previous=cleanFailures(stats.optJSONArray("failures"));
            JSONArray failures=new JSONArray();
            if (status!=0) failures.put(new JSONObject().put("timestamp",now).put("horizon",horizon)
                    .put("code",status).put("reason",reason));
            for(int i=0;i<previous.length() && failures.length()<RECENT_LIMIT;i++)
                failures.put(previous.getJSONObject(i));
            JSONObject updated = new JSONObject()
                    .put("failures",failures)
                    .put("playtime_s", saturatedAdd(total, duration))
                    .put("sessions", sessions == Long.MAX_VALUE ? sessions : sessions + 1)
                    .put("longest_session_s", Math.max(previousLongest, duration))
                    .put("last_played", now)
                    .put("recent", next);
            writeAtomically(directory, destination, updated);
        } catch (Exception ignored) {
            // Statistics are best-effort and must never break launching or closing a game.
        }
    }

    static synchronized JSONObject read(File home) {
        try {
            Path directory = checkedHome(home);
            Path destination = directory.resolve(FILE);
            rejectLink(destination);
            JSONObject source = readAt(destination);
            return new JSONObject()
                    .put("playtime_s", Math.max(0, source.optLong("playtime_s", 0)))
                    .put("sessions", Math.max(0, source.optLong("sessions", 0)))
                    .put("longest_session_s", Math.max(0, source.optLong("longest_session_s", 0)))
                    .put("last_played", Math.max(0, source.optLong("last_played", 0)))
                    .put("failures",cleanFailures(source.optJSONArray("failures")))
                    .put("recent", cleanRecent(source.optJSONArray("recent")));
        } catch (Exception ignored) {
            return empty();
        }
    }

    private static Path checkedHome(File home) throws IOException {
        if (home == null) throw new IOException("Missing instance home");
        Path path = home.toPath().toAbsolutePath().normalize();
        rejectLink(path);
        if (!Files.isDirectory(path, LinkOption.NOFOLLOW_LINKS)) throw new IOException("Invalid instance home");
        return path;
    }

    private static void rejectLink(Path path) throws IOException {
        if (Files.isSymbolicLink(path)) throw new IOException("Symbolic links are not allowed");
    }

    private static JSONObject readAt(Path path) throws IOException {
        rejectLink(path);
        if (!Files.exists(path, LinkOption.NOFOLLOW_LINKS)) return empty();
        if (!Files.isRegularFile(path, LinkOption.NOFOLLOW_LINKS)) throw new IOException("Invalid stats file");
        if (Files.size(path) > MAX_BYTES) throw new IOException("Stats file is too large");
        try {
            return new JSONObject(new String(Files.readAllBytes(path), StandardCharsets.UTF_8));
        } catch (org.json.JSONException | RuntimeException malformed) {
            return empty();
        }
    }

    private static void writeAtomically(Path directory, Path destination, JSONObject value) throws IOException {
        rejectLink(destination);
        Path temp = Files.createTempFile(directory, ".vortex-play-stats-", ".tmp");
        try {
            byte[] encoded = value.toString().getBytes(StandardCharsets.UTF_8);
            if (encoded.length > MAX_BYTES) throw new IOException("Stats file is too large");
            Files.write(temp, encoded);
            temp.toFile().setReadable(false, false);
            temp.toFile().setWritable(false, false);
            temp.toFile().setReadable(true, true);
            temp.toFile().setWritable(true, true);
            rejectLink(destination);
            try {
                Files.move(temp, destination, StandardCopyOption.ATOMIC_MOVE, StandardCopyOption.REPLACE_EXISTING);
            } catch (AtomicMoveNotSupportedException unsupported) {
                Files.move(temp, destination, StandardCopyOption.REPLACE_EXISTING);
            }
            destination.toFile().setReadable(false, false);
            destination.toFile().setWritable(false, false);
            destination.toFile().setReadable(true, true);
            destination.toFile().setWritable(true, true);
        } finally {
            Files.deleteIfExists(temp);
        }
    }

    private static JSONArray cleanFailures(JSONArray input) throws org.json.JSONException {
        JSONArray output=new JSONArray();
        for (int i=0;input!=null && i<input.length() && output.length()<RECENT_LIMIT;i++) {
            JSONObject item=input.optJSONObject(i);
            if (item==null || item.optLong("timestamp")<=0 || item.optInt("code")==0) continue;
            output.put(new JSONObject().put("timestamp",item.optLong("timestamp"))
                    .put("code",item.optInt("code")).put("reason",item.optInt("reason"))
                    .put("horizon",item.optBoolean("horizon")));
        }
        return output;
    }

    static String describe(int code, int reason) {
        if (code!=Integer.MIN_VALUE) {
            switch(code) {
                case -1: return "Launch request expired";
                case -2: return "Insufficient memory";
                case -3: return "Java startup failed";
                case -4: return "Exited before first frame";
                case -103: return "JLI loading failed";
                case -110: return "JVM loading failed";
                case -111: return "Java library loading failed";
                case -112: return "Java networking library loading failed";
                default: return "Exit code "+code;
            }
        }
        switch (reason) {
            case android.app.ApplicationExitInfo.REASON_CRASH: return "Android exception";
            case android.app.ApplicationExitInfo.REASON_CRASH_NATIVE: return "Native crash";
            case android.app.ApplicationExitInfo.REASON_LOW_MEMORY: return "Android reclaimed memory";
            case android.app.ApplicationExitInfo.REASON_ANR: return "Game stopped responding";
            case android.app.ApplicationExitInfo.REASON_SIGNALED: return "Process terminated by signal";
            case android.app.ApplicationExitInfo.REASON_USER_REQUESTED: return "Stopped by user";
            default: return "Process closed without reporting a result";
        }
    }

    private static JSONArray cleanRecent(JSONArray source) {
        JSONArray result = new JSONArray();
        if (source == null) return result;
        for (int i = 0; i < source.length() && result.length() < RECENT_LIMIT; i++) {
            String line = source.optString(i, "");
            if (line.matches("Session (completed|ended unexpectedly) · [0-9]+(s|m|h)( [0-9]+m)?")) result.put(line);
        }
        return result;
    }

    private static String formatDuration(long seconds) {
        long hours = seconds / 3600, minutes = (seconds % 3600) / 60, remainder = seconds % 60;
        if (hours > 0) return String.format(Locale.ROOT, "%dh %dm", hours, minutes);
        if (minutes > 0) return String.format(Locale.ROOT, "%dm", minutes);
        return String.format(Locale.ROOT, "%ds", remainder);
    }

    private static long saturatedAdd(long a, long b) {
        return Long.MAX_VALUE - a < b ? Long.MAX_VALUE : a + b;
    }

    private static JSONObject empty() {
        JSONObject value = new JSONObject();
        try {
            value.put("playtime_s", 0).put("sessions", 0).put("longest_session_s", 0)
                    .put("last_played", 0).put("recent", new JSONArray()).put("failures",new JSONArray());
        } catch (org.json.JSONException ignored) { }
        return value;
    }
}
