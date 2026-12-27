package space.vortexmc.android;

/** Debug-only state. Access is serialized by MinecraftSession. */
final class OfflineAccess {
    private static boolean M_OWNER = false;
    private static MinecraftSession owner;

    static void verified(MinecraftSession session) {
        owner = java.util.Objects.requireNonNull(session);
        M_OWNER = true;
    }

    static boolean allows(MinecraftSession session) {
        return BuildConfig.DEBUG && M_OWNER && session != null && session == owner;
    }

    static void clear() {
        M_OWNER = false;
        owner = null;
    }
}
