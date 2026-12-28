package space.vortexmc.android;

import android.content.Context;
import android.content.SharedPreferences;

/** Sole controller for persisted offline-only session access. */
final class OfflineAccess {
    private static final String PREFS_NAME = "vortex_offline";
    private static final String KEY_M_OWNER = "M_OWNER";
    private static SharedPreferences prefs;
    private static volatile boolean M_OWNER = false;

    static synchronized void initialize(Context context) {
        if (context == null) return;
        Context appContext = context.getApplicationContext();
        prefs = (appContext != null ? appContext : context)
                .getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE);
        if (prefs.contains(KEY_M_OWNER)) {
            M_OWNER = prefs.getBoolean(KEY_M_OWNER, M_OWNER);
        } else {
            prefs.edit().putBoolean(KEY_M_OWNER, M_OWNER).commit();
        }
    }

    static boolean isOwner() {
        return M_OWNER;
    }

    /** Set from your protected proxy / verification layer to unlock or lock offline play. */
    static synchronized void setOwner(boolean owned) {
        M_OWNER = owned;
        if (prefs != null) {
            prefs.edit().putBoolean(KEY_M_OWNER, owned).commit();
        }
    }

    static boolean allows(MinecraftSession session) {
        return M_OWNER && session != null;
    }
}
