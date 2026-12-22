package space.vortexmc.client.hud;

import static org.junit.jupiter.api.Assertions.assertEquals;

import org.junit.jupiter.api.Test;

class HudFacingTest {
    @Test
    void cardinalDirections() {
        assertEquals("N", HudFacing.name(180F));
        assertEquals("S", HudFacing.name(0F));
        assertEquals("E", HudFacing.name(-90F));
        assertEquals("W", HudFacing.name(90F));
    }

    @Test
    void diagonalDirections() {
        assertEquals("NE", HudFacing.name(-135F));
        assertEquals("SE", HudFacing.name(-45F));
        assertEquals("SW", HudFacing.name(45F));
        assertEquals("NW", HudFacing.name(135F));
    }

    @Test
    void unwrappedYawsGiveTheSameDirection() {
        assertEquals("N", HudFacing.name(540F));
        assertEquals("SE", HudFacing.name(-400F));
    }
}
