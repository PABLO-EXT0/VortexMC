package space.vortexmc.client.speedtest;

import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

/**
 * Plans which settings to try, least visible first, given the current levels. Pure: no game classes.
 *
 * <p>A candidate is only planned when it is cheaper than the current level, so nothing is ever raised.
 * Render distance steps down to the next lower value in {@link #RENDER_STEPS} (24, 16, 12, then 8) and never goes
 * under {@link #MIN_DISTANCE}. Ambient occlusion is last: it is the most visible of the candidates.
 */
public final class Candidates {
    public static final int MIN_DISTANCE = 8;

    /** Render distances the test steps down through, highest first. */
    static final int[] RENDER_STEPS = {24, 16, 12, MIN_DISTANCE};

    /** Levels: clouds fast (fancy is 2), particles decreased (all is 0), entity distance 0.5x in quarters. */
    static final int CLOUDS_FAST = 1;
    static final int PARTICLES_DECREASED = 1;
    static final int ENTITY_DISTANCE_MIN = 2;

    private Candidates() {
    }

    /**
     * The ordered list of changes to try. {@code current} must hold a level for every knob; missing knobs are
     * treated as already at their cheapest level and are skipped.
     */
    public static List<Change> plan(Map<Knob, Integer> current) {
        List<Change> out = new ArrayList<>();
        int shadows = level(current, Knob.ENTITY_SHADOWS, 0);
        if (shadows > 0) {
            out.add(new Change(Knob.ENTITY_SHADOWS, shadows, 0));
        }
        int biome = level(current, Knob.BIOME_BLEND, 0);
        if (biome > 0) {
            out.add(new Change(Knob.BIOME_BLEND, biome, 0));
        }
        int clouds = level(current, Knob.CLOUDS, 0);
        if (clouds > CLOUDS_FAST) {
            out.add(new Change(Knob.CLOUDS, clouds, CLOUDS_FAST));
        }
        int particles = level(current, Knob.PARTICLES, PARTICLES_DECREASED);
        if (particles < PARTICLES_DECREASED) {
            out.add(new Change(Knob.PARTICLES, particles, PARTICLES_DECREASED));
        }
        int entityDistance = level(current, Knob.ENTITY_DISTANCE, 0);
        if (entityDistance > ENTITY_DISTANCE_MIN) {
            out.add(new Change(Knob.ENTITY_DISTANCE, entityDistance, ENTITY_DISTANCE_MIN));
        }
        int simulation = level(current, Knob.SIMULATION_DISTANCE, 0);
        if (simulation > MIN_DISTANCE) {
            out.add(new Change(Knob.SIMULATION_DISTANCE, simulation, MIN_DISTANCE));
        }
        int render = level(current, Knob.RENDER_DISTANCE, 0);
        for (int step : RENDER_STEPS) {
            if (step < render) {
                out.add(new Change(Knob.RENDER_DISTANCE, render, step));
                render = step;
            }
        }
        int ao = level(current, Knob.AMBIENT_OCCLUSION, 0);
        if (ao > 0) {
            out.add(new Change(Knob.AMBIENT_OCCLUSION, ao, 0));
        }
        return out;
    }

    /**
     * Collapses a list of applied changes into one change per knob: the first {@code from} and the last
     * {@code to}, in the order the knobs first appear. Used to list what was changed.
     */
    public static List<Change> summarize(List<Change> changes) {
        Map<Knob, Change> byKnob = new LinkedHashMap<>();
        for (Change change : changes) {
            Change first = byKnob.get(change.knob());
            int from = first == null ? change.from() : first.from();
            byKnob.put(change.knob(), new Change(change.knob(), from, change.to()));
        }
        return List.copyOf(byKnob.values());
    }

    private static int level(Map<Knob, Integer> current, Knob knob, int fallback) {
        Integer value = current.get(knob);
        return value == null ? fallback : value;
    }
}
