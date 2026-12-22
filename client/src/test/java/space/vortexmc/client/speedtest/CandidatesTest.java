package space.vortexmc.client.speedtest;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.EnumMap;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.Test;

class CandidatesTest {
    private static Map<Knob, Integer> vanilla() {
        Map<Knob, Integer> levels = new EnumMap<>(Knob.class);
        levels.put(Knob.ENTITY_SHADOWS, 1);
        levels.put(Knob.BIOME_BLEND, 2);
        levels.put(Knob.CLOUDS, 2);
        levels.put(Knob.PARTICLES, 0);
        levels.put(Knob.AMBIENT_OCCLUSION, 1);
        levels.put(Knob.ENTITY_DISTANCE, 4);
        levels.put(Knob.SIMULATION_DISTANCE, 12);
        levels.put(Knob.RENDER_DISTANCE, 12);
        return levels;
    }

    @Test
    void defaultsGiveEveryCandidateInLeastVisibleFirstOrder() {
        List<Change> plan = Candidates.plan(vanilla());
        assertEquals(List.of(
            new Change(Knob.ENTITY_SHADOWS, 1, 0),
            new Change(Knob.BIOME_BLEND, 2, 0),
            new Change(Knob.CLOUDS, 2, 1),
            new Change(Knob.PARTICLES, 0, 1),
            new Change(Knob.AMBIENT_OCCLUSION, 1, 0),
            new Change(Knob.ENTITY_DISTANCE, 4, 2),
            new Change(Knob.SIMULATION_DISTANCE, 12, 8),
            new Change(Knob.RENDER_DISTANCE, 12, 10),
            new Change(Knob.RENDER_DISTANCE, 10, 8)
        ), plan);
    }

    @Test
    void settingsAlreadyAtOrBelowTheCandidateAreSkipped() {
        Map<Knob, Integer> levels = vanilla();
        levels.put(Knob.ENTITY_SHADOWS, 0);
        levels.put(Knob.BIOME_BLEND, 0);
        levels.put(Knob.CLOUDS, 1);
        levels.put(Knob.PARTICLES, 1);
        levels.put(Knob.AMBIENT_OCCLUSION, 0);
        levels.put(Knob.ENTITY_DISTANCE, 2);
        levels.put(Knob.SIMULATION_DISTANCE, 8);
        levels.put(Knob.RENDER_DISTANCE, 8);
        assertTrue(Candidates.plan(levels).isEmpty());
    }

    @Test
    void renderDistanceStepsDownAndNeverGoesUnderEight() {
        Map<Knob, Integer> levels = new EnumMap<>(Knob.class);
        levels.put(Knob.RENDER_DISTANCE, 9);
        assertEquals(List.of(new Change(Knob.RENDER_DISTANCE, 9, 8)), Candidates.plan(levels));
        levels.put(Knob.RENDER_DISTANCE, 32);
        List<Change> steps = Candidates.plan(levels);
        assertEquals(12, steps.size());
        assertEquals(new Change(Knob.RENDER_DISTANCE, 32, 30), steps.get(0));
        assertEquals(8, steps.get(steps.size() - 1).to());
        for (Change step : steps) {
            assertTrue(step.to() >= Candidates.MIN_DISTANCE);
            assertTrue(step.to() < step.from());
        }
    }

    @Test
    void missingKnobsAreNotPlanned() {
        assertTrue(Candidates.plan(new EnumMap<>(Knob.class)).isEmpty());
    }

    @Test
    void summarizeKeepsFirstFromAndLastTo() {
        List<Change> applied = List.of(
            new Change(Knob.RENDER_DISTANCE, 12, 10),
            new Change(Knob.ENTITY_SHADOWS, 1, 0),
            new Change(Knob.RENDER_DISTANCE, 10, 8));
        assertEquals(List.of(
            new Change(Knob.RENDER_DISTANCE, 12, 8),
            new Change(Knob.ENTITY_SHADOWS, 1, 0)), Candidates.summarize(applied));
    }
}
