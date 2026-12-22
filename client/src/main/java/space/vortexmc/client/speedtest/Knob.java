package space.vortexmc.client.speedtest;

import java.util.Locale;

/**
 * The video settings the speed test may lower. Every knob is stored as an int "level" where a lower level is
 * cheaper to render: booleans are 1 (on) and 0 (off), enums use their ordinal, entity distance is in quarters
 * (5 = 1.25x), and distances are in chunks.
 */
public enum Knob {
    ENTITY_SHADOWS,
    BIOME_BLEND,
    CLOUDS,
    PARTICLES,
    AMBIENT_OCCLUSION,
    ENTITY_DISTANCE,
    SIMULATION_DISTANCE,
    RENDER_DISTANCE;

    /** Translation key of the setting's name. */
    public String key() {
        return "vortexclient.speedtest.setting." + name().toLowerCase(Locale.ROOT);
    }
}
