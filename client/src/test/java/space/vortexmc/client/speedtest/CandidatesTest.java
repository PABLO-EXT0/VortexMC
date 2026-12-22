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
            new Change(Knob.ENTITY_DISTANCE, 4, 2),
            new Change(Knob.SIMULATION_DISTANCE, 12, 8),
            new Change(Knob.RENDER_DISTANCE, 12, 8),
            new Change(Knob.AMBIENT_OCCLUSION, 1, 0)
        ), plan);
    }

    @Test
    void ambientOcclusionIsTheLastCandidate() {
        List<Change> plan = Candidates.plan(vanilla());
        assertEquals(Knob.AMBIENT_OCCLUSION, plan.get(plan.size() - 1).knob());
        assertTrue(Candidates.plan(vanilla()).indexOf(new Change(Knob.AMBIENT_OCCLUSION, 1, 0))
            > Candidates.plan(vanilla()).indexOf(new Change(Knob.RENDER_DISTANCE, 12, 8)));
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
    void renderDistanceStepsToTheNextLowerOfTwentyFourSixteenTwelveEight() {
        Map<Knob, Integer> levels = new EnumMap<>(Knob.class);
        levels.put(Knob.RENDER_DISTANCE, 32);
        assertEquals(List.of(
            new Change(Knob.RENDER_DISTANCE, 32, 24),
            new Change(Knob.RENDER_DISTANCE, 24, 16),
            new Change(Knob.RENDER_DISTANCE, 16, 12),
            new Change(Knob.RENDER_DISTANCE, 12, 8)), Candidates.plan(levels));
    }

    @Test
    void renderDistanceBetweenStepsStartsAtTheNextStepBelow() {
        Map<Knob, Integer> levels = new EnumMap<>(Knob.class);
        levels.put(Knob.RENDER_DISTANCE, 20);
        assertEquals(List.of(
            new Change(Knob.RENDER_DISTANCE, 20, 16),
            new Change(Knob.RENDER_DISTANCE, 16, 12),
            new Change(Knob.RENDER_DISTANCE, 12, 8)), Candidates.plan(levels));
        levels.put(Knob.RENDER_DISTANCE, 10);
        assertEquals(List.of(new Change(Knob.RENDER_DISTANCE, 10, 8)), Candidates.plan(levels));
        levels.put(Knob.RENDER_DISTANCE, 9);
        assertEquals(List.of(new Change(Knob.RENDER_DISTANCE, 9, 8)), Candidates.plan(levels));
    }

    @Test
    void renderDistanceNeverGoesUnderEightOrRises() {
        Map<Knob, Integer> levels = new EnumMap<>(Knob.class);
        levels.put(Knob.RENDER_DISTANCE, 8);
        assertTrue(Candidates.plan(levels).isEmpty());
        levels.put(Knob.RENDER_DISTANCE, 2);
        assertTrue(Candidates.plan(levels).isEmpty());
        levels.put(Knob.RENDER_DISTANCE, 32);
        for (Change step : Candidates.plan(levels)) {
            assertTrue(step.to() >= Candidates.MIN_DISTANCE);
            assertTrue(step.to() < step.from());
        }
    }

    @Test
    void everyKnobUsesVanillaOptionNames() {
        for (Knob knob : Knob.values()) {
            assertTrue(knob.key().startsWith("options."), knob + " should use a vanilla option key");
        }
        assertEquals("options.renderDistance", Knob.RENDER_DISTANCE.key());
        assertEquals("options.ao", Knob.AMBIENT_OCCLUSION.key());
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
