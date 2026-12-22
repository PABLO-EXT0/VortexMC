package space.vortexmc.client.hud;

/** The eight compass points for a Minecraft yaw. Pure math, no game classes. */
public final class HudFacing {
    private static final String[] NAMES = {"N", "NE", "E", "SE", "S", "SW", "W", "NW"};

    private HudFacing() {
    }

    /** Index into the compass names for a yaw in degrees. Yaw 180 faces north, 0 south, -90 east, 90 west. */
    public static int index(float yawDegrees) {
        double v = (yawDegrees + 202.5) % 360.0;
        if (v < 0) {
            v += 360.0;
        }
        return (int) (v / 45.0) % 8;
    }

    /** Compass name, such as "N" or "NE", for a yaw in degrees. */
    public static String name(float yawDegrees) {
        return NAMES[index(yawDegrees)];
    }
}
