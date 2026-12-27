package space.vortexmc.android;

/** Debug-only state. Access is serialized by MinecraftSession. */
final class OfflineAccess {
    private static boolean M_OWNER = false;
    private static MinecraftSession owner;

    private static OwnerRecord record;

    static String[] initialize(android.content.Context context) {
        record = new OwnerRecord(context.getNoBackupFilesDir(), OwnerRecord::deviceKey);
        return record.read();
    }

    static void verified(MinecraftSession session) throws java.io.IOException {
        if (record == null) throw new java.io.IOException("Offline profile storage is unavailable.");
        try { record.save(session.uuid, session.name); }
        catch (Exception e) { throw new java.io.IOException("Could not remember offline ownership.", e); }
        activate(session);
    }

    static void activate(MinecraftSession session) {
        owner = java.util.Objects.requireNonNull(session);
        M_OWNER = true;
    }

    static boolean allows(MinecraftSession session) {
        return BuildConfig.DEBUG && M_OWNER && session != null && session == owner;
    }

    static void clear() {
        M_OWNER = false;
        owner = null;
        if (record != null) record.delete();
    }
}
