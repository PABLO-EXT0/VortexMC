package space.vortexmc.android;

import android.content.Context;
import android.content.SharedPreferences;
import java.io.IOException;

/** Debug-only preferences. No login credentials are saved. */
final class OfflineAccess {
    private static final String M_OWNER = "M_OWNER";
    private static SharedPreferences prefs;
    private static MinecraftSession owner;

    static String[] initialize(Context context) {
        prefs = context.getSharedPreferences("developer_offline", Context.MODE_PRIVATE);
        if (!prefs.getBoolean(M_OWNER, BuildConfig.M_OWNER)) return null;
        String id = prefs.getString("uuid", "");
        String name = prefs.getString("name", "");
        if (!id.matches("[0-9a-f]{32}") || !name.matches("[A-Za-z0-9_]{1,16}")) return null;
        return new String[]{id, name};
    }

    static void verified(MinecraftSession session) throws IOException {
        if (prefs == null || !prefs.edit().putString("uuid", session.uuid).putString("name", session.name)
                .putBoolean(M_OWNER, true).commit()) throw new IOException("Could not save offline profile.");
        activate(session);
    }

    static void activate(MinecraftSession session) { owner = session; }

    static boolean allows(MinecraftSession session) {
        return BuildConfig.DEBUG && session != null && session == owner && prefs.getBoolean(M_OWNER, BuildConfig.M_OWNER);
    }

    static void clear() {
        owner = null;
        if (prefs != null && !prefs.edit().clear().commit())
            throw new IllegalStateException("Could not clear offline profile.");
    }
}
