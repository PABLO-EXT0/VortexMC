package space.vortexmc.client.cheats;

import java.util.List;
import net.minecraft.client.Minecraft;
import space.vortexmc.client.feature.FeatureGroup;

/**
 * The game-facing side of the cheats: the one shared set of switches, and the rule that decides when they may run.
 *
 * <p>Cheats run only in the player's own single-player world (see {@link FeatureGroup#SOLO_WORLD_ONLY}). Nothing here
 * is saved to disk, and everything is cleared on disconnect.
 */
public final class Cheats {
    private static final CheatSwitches SWITCHES = new CheatSwitches(Cheats::allowed);

    private Cheats() {
    }

    /** Registers the cheats' tick, damage and world events. */
    public static void init() {
        CheatEffects.init();
        CheatClient.init();
    }

    /** True only in the player's own single-player world, never on a remote server, Realms, or a world open to LAN. */
    public static boolean allowed() {
        return FeatureGroup.SOLO_WORLD_ONLY.isAvailable(FeatureGroup.inSoloWorld(Minecraft.getInstance()));
    }

    /** True when the cheat is on and allowed right now. */
    public static boolean isOn(Cheat cheat) {
        return SWITCHES.isOn(cheat);
    }

    /** Flips a cheat. Returns whether it is now on. Does nothing and returns false when cheats are not allowed. */
    public static boolean toggle(Cheat cheat) {
        boolean next = !SWITCHES.isOn(cheat);
        SWITCHES.set(cheat, next);
        return SWITCHES.isOn(cheat);
    }

    /** The cheats that are on right now, in enum order. */
    public static List<Cheat> active() {
        return SWITCHES.active();
    }

    /** The multiplier level for SPEED and FLY. */
    public static int speedLevel() {
        return SWITCHES.speedLevel();
    }

    /** Sets the multiplier level for SPEED and FLY, clamped to 2 through 10. */
    public static void setSpeedLevel(int level) {
        SWITCHES.setSpeedLevel(level);
    }

    /** Switches every cheat off. Returns whether any cheat was on. */
    public static boolean clear() {
        return SWITCHES.clear();
    }

    /**
     * How much faster the player flies. SPEED applies to flying too, so it scales flight by the speed level while both
     * FLY and SPEED are on. Otherwise flight is vanilla speed.
     */
    public static float flySpeedScale() {
        return isOn(Cheat.FLY) && isOn(Cheat.SPEED) ? speedLevel() : 1.0F;
    }
}
