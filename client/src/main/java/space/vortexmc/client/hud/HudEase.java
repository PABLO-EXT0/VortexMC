package space.vortexmc.client.hud;

/**
 * Key press feedback over real time: a key fills fast when pressed and empties more slowly when released (about
 * 120 ms). Pure math, no game classes.
 */
public final class HudEase {
    public static final float RISE_MILLIS = 50F;
    public static final float FALL_MILLIS = 120F;

    private HudEase() {
    }

    /** Moves {@code progress} (0 to 1) toward 1 when {@code down}, or toward 0 otherwise, by the real time elapsed. */
    public static float advance(float progress, boolean down, float elapsedMillis) {
        float p = Math.max(0F, Math.min(1F, progress));
        float elapsed = Math.max(0F, elapsedMillis);
        if (down) {
            return Math.min(1F, p + elapsed / RISE_MILLIS);
        }
        return Math.max(0F, p - elapsed / FALL_MILLIS);
    }

    /** Ease-in-out curve for a 0 to 1 progress value. */
    public static float curve(float progress) {
        float k = Math.max(0F, Math.min(1F, progress));
        return k * k * (3F - 2F * k);
    }
}
