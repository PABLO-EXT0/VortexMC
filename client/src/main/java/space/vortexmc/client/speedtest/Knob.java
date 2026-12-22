package space.vortexmc.client.speedtest;

/**
 * The video settings the speed test may lower. Every knob is stored as an int "level" where a lower level is
 * cheaper to render: booleans are 1 (on) and 0 (off), enums use their ordinal, entity distance is in quarters
 * (5 = 1.25x), and distances are in chunks.
 *
 * <p>Each knob is labelled with vanilla's own option name, so the speed test shows the same words as the options
 * screen.
 */
public enum Knob {
    ENTITY_SHADOWS("options.entityShadows"),
    BIOME_BLEND("options.biomeBlendRadius"),
    CLOUDS("options.renderClouds"),
    PARTICLES("options.particles"),
    ENTITY_DISTANCE("options.entityDistanceScaling"),
    SIMULATION_DISTANCE("options.simulationDistance"),
    RENDER_DISTANCE("options.renderDistance"),
    AMBIENT_OCCLUSION("options.ao");

    private final String key;

    Knob(String key) {
        this.key = key;
    }

    /** Vanilla translation key of the setting's name, such as {@code options.renderDistance}. */
    public String key() {
        return key;
    }
}
