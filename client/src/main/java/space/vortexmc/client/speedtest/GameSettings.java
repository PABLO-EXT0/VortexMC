package space.vortexmc.client.speedtest;

import java.util.EnumMap;
import java.util.Map;
import net.minecraft.client.CloudStatus;
import net.minecraft.client.Options;
import net.minecraft.client.GraphicsPreset;
import net.minecraft.network.chat.CommonComponents;
import net.minecraft.network.chat.Component;
import net.minecraft.server.level.ParticleStatus;

/** Reads and writes the {@link Knob} levels on the game's {@link Options}. Game side only. */
final class GameSettings {
    static final int ENTITY_DISTANCE_QUARTERS_PER_UNIT = 4;

    private GameSettings() {
    }

    /** Current level of every knob. */
    static Map<Knob, Integer> read(Options options) {
        Map<Knob, Integer> levels = new EnumMap<>(Knob.class);
        levels.put(Knob.ENTITY_SHADOWS, bool(options.entityShadows().get()));
        levels.put(Knob.BIOME_BLEND, options.biomeBlendRadius().get());
        levels.put(Knob.CLOUDS, options.cloudStatus().get().ordinal());
        levels.put(Knob.PARTICLES, options.particles().get().ordinal());
        levels.put(Knob.AMBIENT_OCCLUSION, bool(options.ambientOcclusion().get()));
        levels.put(Knob.ENTITY_DISTANCE, (int) Math.round(options.entityDistanceScaling().get() * ENTITY_DISTANCE_QUARTERS_PER_UNIT));
        levels.put(Knob.SIMULATION_DISTANCE, options.simulationDistance().get());
        levels.put(Knob.RENDER_DISTANCE, options.renderDistance().get());
        return levels;
    }

    /** Sets one knob to a level. Goes through the game's own option callbacks, as the options screen does. */
    static void write(Options options, Knob knob, int level) {
        switch (knob) {
            case ENTITY_SHADOWS -> options.entityShadows().set(level != 0);
            case BIOME_BLEND -> options.biomeBlendRadius().set(level);
            case CLOUDS -> options.cloudStatus().set(CloudStatus.values()[level]);
            case PARTICLES -> options.particles().set(ParticleStatus.values()[level]);
            case AMBIENT_OCCLUSION -> options.ambientOcclusion().set(level != 0);
            case ENTITY_DISTANCE -> options.entityDistanceScaling().set(level / (double) ENTITY_DISTANCE_QUARTERS_PER_UNIT);
            case SIMULATION_DISTANCE -> options.simulationDistance().set(level);
            case RENDER_DISTANCE -> options.renderDistance().set(level);
            default -> throw new IllegalArgumentException("unknown knob " + knob);
        }
    }

    /** Human-readable value of a level, as the options screen would show it. */
    static Component describe(Knob knob, int level) {
        return switch (knob) {
            case ENTITY_SHADOWS, AMBIENT_OCCLUSION -> level != 0 ? CommonComponents.OPTION_ON : CommonComponents.OPTION_OFF;
            case BIOME_BLEND -> Component.translatable("options.biomeBlendRadius." + (level * 2 + 1));
            case CLOUDS -> CloudStatus.values()[level].caption();
            case PARTICLES -> ParticleStatus.values()[level].caption();
            case ENTITY_DISTANCE -> Component.literal((level * 100 / ENTITY_DISTANCE_QUARTERS_PER_UNIT) + "%");
            case SIMULATION_DISTANCE, RENDER_DISTANCE -> Component.translatable("options.chunks", level);
        };
    }

    static Component name(Knob knob) {
        return Component.translatable(knob.key());
    }

    static int bool(boolean value) {
        return value ? 1 : 0;
    }

    static GraphicsPreset preset(Options options) {
        return options.graphicsPreset().get();
    }
}
