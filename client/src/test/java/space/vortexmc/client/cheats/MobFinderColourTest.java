package space.vortexmc.client.cheats;

import static org.junit.jupiter.api.Assertions.assertEquals;

import org.junit.jupiter.api.Test;

class MobFinderColourTest {
    @Test
    void hostileMobsAreRedAndOthersGreen() {
        assertEquals(0xFF5A4F, MobFinder.colourFor(true));
        assertEquals(0x6FDC9A, MobFinder.colourFor(false));
    }

    @Test
    void rangeIsSixtyFourBlocks() {
        assertEquals(64.0, MobFinder.RANGE);
    }
}
