package space.vortexmc.client.feature;

import net.minecraft.client.Minecraft;
import net.minecraft.client.server.IntegratedServer;

/** Where a feature may run. Single-player-only tools use {@link #OWN_WORLD_ONLY}, and cheats use {@link #SOLO_WORLD_ONLY}. */
public enum FeatureGroup {
    /** Available in every context, including remote servers and the title screen. */
    EVERYWHERE,
    /** Available only in a world run by this game's own integrated server (single player or LAN host). */
    OWN_WORLD_ONLY,
    /** Available only in the player's own single-player world: integrated server running and not open to LAN. */
    SOLO_WORLD_ONLY;

    /** Pure rule, no game state: whether a feature in this group may run given the context. */
    public boolean isAvailable(boolean inOwnWorld) {
        return this == EVERYWHERE || inOwnWorld;
    }

    /** True only when a world is loaded and its server is this game's own integrated server. Never true on a remote server or the title screen. */
    public static boolean inOwnWorld(Minecraft minecraft) {
        return minecraft.level != null && minecraft.hasSingleplayerServer();
    }

    /**
     * True only when a world is loaded, its server is this game's integrated server, and that server is not open to LAN.
     * A LAN host or a LAN guest is not a single-player world.
     */
    public static boolean inSoloWorld(Minecraft minecraft) {
        if (minecraft.level == null || !minecraft.hasSingleplayerServer()) {
            return false;
        }
        IntegratedServer server = minecraft.getSingleplayerServer();
        return server != null && !server.isPublished();
    }
}
