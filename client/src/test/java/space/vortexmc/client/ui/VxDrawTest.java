package space.vortexmc.client.ui;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import org.junit.jupiter.api.Test;

class VxDrawTest {
    @Test
    void withAlphaReplacesOnlyAlpha() {
        assertEquals(0x80FDF6EE, VxDraw.withAlpha(0xFFFDF6EE, 128 / 255F));
        assertEquals(0x00FDF6EE, VxDraw.withAlpha(0xFFFDF6EE, 0F));
        assertEquals(0xFFFDF6EE, VxDraw.withAlpha(0x00FDF6EE, 1F));
        assertEquals(0xFFFDF6EE, VxDraw.withAlpha(0xFFFDF6EE, 7F), "alpha is clamped");
        assertEquals(0x00FDF6EE, VxDraw.withAlpha(0xFFFDF6EE, -1F), "alpha is clamped");
    }

    @Test
    void scaleAlphaKeepsColourAndMultipliesAlpha() {
        assertEquals(0x80FDF6EE, VxDraw.scaleAlpha(0xFFFDF6EE, 0.5F));
        assertEquals(0x40FDF6EE, VxDraw.scaleAlpha(0x80FDF6EE, 0.5F));
        assertEquals(0x00FDF6EE, VxDraw.scaleAlpha(0x00FDF6EE, 1F));
        assertEquals(0xFFFDF6EE, VxDraw.scaleAlpha(0xFFFDF6EE, 1F));
    }

    @Test
    void mixBlendsChannelsLinearly() {
        assertEquals(0xFF000000, VxDraw.mix(0xFF000000, 0xFFFFFFFF, 0F));
        assertEquals(0xFFFFFFFF, VxDraw.mix(0xFF000000, 0xFFFFFFFF, 1F));
        assertEquals(0xFF808080, VxDraw.mix(0xFF000000, 0xFFFFFFFF, 0.5F), "127.5 rounds up to 128");
        assertEquals(0x80FF0000, VxDraw.mix(0x00FF0000, 0xFFFF0000, 0.5F), "alpha is blended too");
        assertEquals(0xFFFFFFFF, VxDraw.mix(0xFF000000, 0xFFFFFFFF, 3F), "t is clamped");
    }

    @Test
    void smoothstepEasesBetweenZeroAndOne() {
        assertEquals(0F, VxDraw.smoothstep(0F));
        assertEquals(1F, VxDraw.smoothstep(1F));
        assertEquals(0.5F, VxDraw.smoothstep(0.5F));
        assertTrue(VxDraw.smoothstep(0.25F) < 0.25F);
    }
}
