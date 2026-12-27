package space.vortexmc.android;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.Intent;
import android.os.Bundle;

/** Launcher access is distinct from ownership checks for game downloads and play. */
public final class LauncherEntry extends Activity {
    static boolean allowed(boolean debug, boolean developerOptIn, boolean signedIn) {
        return signedIn || (debug && developerOptIn);
    }

    @Override protected void onCreate(Bundle state) {
        super.onCreate(state);
        MinecraftSession.initialize(this);
        if (MinecraftSession.canPlayOffline(MinecraftSession.forPlay()) || allowed(BuildConfig.DEBUG, BuildConfig.ALLOW_SIGNED_OUT_TESTING, MinecraftSession.current() != null)) {
            startActivity(new Intent(this, VortexActivity.class));
            finish();
            return;
        }
        new AlertDialog.Builder(this)
            .setTitle("Microsoft sign-in required")
            .setMessage("Sign-in is unavailable in this preview. Use the developer build for signed-out launcher testing.")
            .setPositiveButton("Close", (dialog, which) -> finish())
            .setOnCancelListener(dialog -> finish())
            .show();
    }
}
