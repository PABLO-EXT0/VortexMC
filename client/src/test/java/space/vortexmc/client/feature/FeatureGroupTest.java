package space.vortexmc.client.feature;

import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import org.junit.jupiter.api.Test;

class FeatureGroupTest {
    @Test
    void everywhereRunsInEveryContext() {
        assertTrue(FeatureGroup.EVERYWHERE.isAvailable(true));
        assertTrue(FeatureGroup.EVERYWHERE.isAvailable(false));
    }

    @Test
    void ownWorldOnlyRunsOnlyInOwnWorld() {
        assertTrue(FeatureGroup.OWN_WORLD_ONLY.isAvailable(true));
        assertFalse(FeatureGroup.OWN_WORLD_ONLY.isAvailable(false));
    }

    @Test
    void soloWorldOnlyRunsOnlyInSoloWorld() {
        assertTrue(FeatureGroup.SOLO_WORLD_ONLY.isAvailable(true));
        assertFalse(FeatureGroup.SOLO_WORLD_ONLY.isAvailable(false));
    }
}
