package space.vortexmc.client.cheats;

import net.minecraft.network.chat.Component;

/** The single-player cheats. Each one is switched on and off in the cheats screen or with its key. */
public enum Cheat {
    FLY,
    SPEED,
    HIGH_JUMP,
    STEP,
    NO_FALL,
    GOD,
    NO_HUNGER,
    FAST_MINE,
    REACH,
    XRAY,
    FULL_BRIGHT,
    MOB_FINDER;

    /** Stable lower-case name used in translation keys. */
    public String id() {
        return name().toLowerCase(java.util.Locale.ROOT);
    }

    /** The name shown in the cheats screen. */
    public Component displayName() {
        return Component.translatable("vortexclient.cheat." + id());
    }

    /** One line describing what the cheat does. */
    public Component description() {
        return Component.translatable("vortexclient.cheat." + id() + ".desc");
    }
}
