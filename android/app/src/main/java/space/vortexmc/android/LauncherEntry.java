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

    private MicrosoftSignIn signIn;

    private void openLauncher() {
        startActivity(new Intent(this, VortexActivity.class));
        finish();
    }

    private void showSignInPrompt() {
        boolean canContinue = MinecraftSession.canPlayOffline(MinecraftSession.forPlay()) || allowed(BuildConfig.DEBUG, BuildConfig.ALLOW_SIGNED_OUT_TESTING, false);
        AlertDialog.Builder prompt = new AlertDialog.Builder(this).setTitle("Microsoft sign-in")
            .setMessage("Sign in to verify your Minecraft Java ownership before launching a game.")
            .setPositiveButton("Sign in with Microsoft", (d,w) -> { signIn = new MicrosoftSignIn(this, this::openLauncher, this::showSignInPrompt); signIn.start(); })
            .setNegativeButton("Close", (d,w) -> finish()).setOnCancelListener(d -> finish());
        if (canContinue) prompt.setNeutralButton("Continue without signing in", (d,w) -> openLauncher());
        prompt.show();
    }

    @Override protected void onDestroy() {
        if (signIn != null) signIn.cancel();
        super.onDestroy();
    }

    @Override protected void onCreate(Bundle state) {
        super.onCreate(state);
        MinecraftSession.initialize(this);
        if (MicrosoftSignIn.enabled()) {
            MinecraftSession owner = MinecraftSession.forPlay();
            if (owner != null && MinecraftSession.canPlayOffline(owner)) {
                new AlertDialog.Builder(this).setTitle("Minecraft account")
                    .setMessage("Verified player: " + owner.name)
                    .setPositiveButton("Continue", (d,w) -> openLauncher())
                    .setNegativeButton("Sign out", (d,w) -> {
                        MinecraftSession.signOut();
                        showSignInPrompt();
                    })
                    .setNeutralButton("Close", (d,w) -> finish())
                    .setOnCancelListener(d -> finish()).show();
            } else {
                showSignInPrompt();
            }
            return;
        }
        if (MinecraftSession.canPlayOffline(MinecraftSession.forPlay()) || allowed(BuildConfig.DEBUG, BuildConfig.ALLOW_SIGNED_OUT_TESTING, MinecraftSession.current() != null)) {
            openLauncher();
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
