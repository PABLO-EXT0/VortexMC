package space.vortexmc.client.hud;

import static org.junit.jupiter.api.Assertions.assertEquals;

import org.junit.jupiter.api.Test;

class HudEaseTest {
    @Test
    void risesFastAndFallsOverAboutOneHundredTwentyMillis() {
        float p = HudEase.advance(0F, true, 25F);
        assertEquals(0.5F, p, 1e-6F);
        assertEquals(1F, HudEase.advance(p, true, 25F), 1e-6F);
        assertEquals(0.5F, HudEase.advance(1F, false, 60F), 1e-6F);
        assertEquals(0F, HudEase.advance(0.5F, false, 1000F), 1e-6F);
    }

    @Test
    void progressStaysWithinZeroAndOne() {
        assertEquals(1F, HudEase.advance(0.9F, true, 500F), 1e-6F);
        assertEquals(0F, HudEase.advance(0.1F, false, 500F), 1e-6F);
        assertEquals(0F, HudEase.advance(-3F, false, 0F), 1e-6F);
    }

    @Test
    void curveHitsEndsAndMidpoint() {
        assertEquals(0F, HudEase.curve(0F), 1e-6F);
        assertEquals(0.5F, HudEase.curve(0.5F), 1e-6F);
        assertEquals(1F, HudEase.curve(1F), 1e-6F);
    }
}
