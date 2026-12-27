package space.vortexmc.android;

/** The temporary development grant is absent from production builds. */
final class OfflineAccess {
    static String[] initialize(android.content.Context context) { return null; }
    static void activate(MinecraftSession session) {}
    static void verified(MinecraftSession session) {}
    static boolean allows(MinecraftSession session) { return false; }
    static void clear() {}
}
