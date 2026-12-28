package space.vortexmc.android;

import android.content.Context;
import android.content.SharedPreferences;
import org.json.JSONArray;
import org.json.JSONObject;
import java.net.InetSocketAddress;
import java.net.Socket;
import java.util.Locale;
import java.util.UUID;

/** Saved multiplayer servers and TCP reachability checks for Android. */
final class AndroidServers {
    private static final String PREFS = "vortex-servers";
    private static final String KEY = "saved";

    private AndroidServers() {}

    static JSONObject list(Context context) throws Exception {
        JSONArray saved = loadArray(context);
        return new JSONObject().put("servers", new JSONObject().put("saved", saved));
    }

    static JSONObject add(Context context, String name, String address) throws Exception {
        String cleanName = name == null ? "" : name.trim();
        String cleanAddr = address == null ? "" : address.trim();
        if (cleanAddr.isEmpty() || cleanAddr.length() > 128 || cleanAddr.indexOf('\n') >= 0 || cleanAddr.indexOf('\r') >= 0) {
            throw new IllegalArgumentException("Enter a valid server address (e.g. play.example.net).");
        }
        if (cleanName.isEmpty()) cleanName = cleanAddr;
        JSONArray saved = loadArray(context);
        JSONObject row = new JSONObject()
                .put("id", "srv-" + UUID.randomUUID().toString().replace("-", "").substring(0, 8))
                .put("name", cleanName.length() > 48 ? cleanName.substring(0, 48) : cleanName)
                .put("address", cleanAddr)
                .put("status", "Checking…")
                .put("ping", "");
        saved.put(row);
        saveArray(context, saved);
        return pingAll(context);
    }

    static JSONObject remove(Context context, String id) throws Exception {
        JSONArray saved = loadArray(context);
        JSONArray kept = new JSONArray();
        for (int i = 0; i < saved.length(); i++) {
            JSONObject row = saved.optJSONObject(i);
            if (row != null && !id.equals(row.optString("id"))) kept.put(row);
        }
        saveArray(context, kept);
        return new JSONObject().put("servers", new JSONObject().put("saved", kept));
    }

    static JSONObject pingAll(Context context) throws Exception {
        JSONArray saved = loadArray(context);
        for (int i = 0; i < saved.length(); i++) {
            JSONObject row = saved.optJSONObject(i);
            if (row == null) continue;
            String addr = row.optString("address", "");
            if (addr.isEmpty()) continue;
            String host = addr;
            int port = 25565;
            int colon = addr.lastIndexOf(':');
            if (colon > 0 && colon < addr.length() - 1 && !addr.contains("]")) {
                host = addr.substring(0, colon);
                try { port = Math.max(1, Math.min(65535, Integer.parseInt(addr.substring(colon + 1)))); }
                catch (NumberFormatException ignored) { port = 25565; }
            }
            long start = System.nanoTime();
            try (Socket socket = new Socket()) {
                socket.connect(new InetSocketAddress(host, port), 1500);
                long ms = Math.max(1, (System.nanoTime() - start) / 1_000_000L);
                row.put("status", "Online");
                row.put("ping", ms + " ms");
            } catch (Exception offline) {
                row.put("status", "Offline");
                row.put("ping", "");
            }
        }
        saveArray(context, saved);
        return new JSONObject().put("servers", new JSONObject().put("saved", saved));
    }

    private static JSONArray loadArray(Context context) {
        SharedPreferences p = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE);
        try { return new JSONArray(p.getString(KEY, "[]")); }
        catch (Exception e) { return new JSONArray(); }
    }

    private static void saveArray(Context context, JSONArray array) {
        context.getSharedPreferences(PREFS, Context.MODE_PRIVATE).edit().putString(KEY, array.toString()).apply();
    }
}
