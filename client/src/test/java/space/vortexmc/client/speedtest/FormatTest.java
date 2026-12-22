package space.vortexmc.client.speedtest;

import static org.junit.jupiter.api.Assertions.assertEquals;

import org.junit.jupiter.api.Test;

class FormatTest {
    @Test
    void fpsIsCutNotRounded() {
        assertEquals("10.7", Format.fps(10.7));
        assertEquals("10.6", Format.fps(10.69));
        assertEquals("10.6", Format.fps(10.66));
        assertEquals("0.0", Format.fps(0.04));
        assertEquals("59.9", Format.fps(59.96));
    }

    @Test
    void percentIsCutTowardsZero() {
        assertEquals("+5.0%", Format.percent(5.09));
        assertEquals("+3.0%", Format.percent(3.0));
        assertEquals("-12.7%", Format.percent(-12.76));
        assertEquals("0.0%", Format.percent(0.0));
        assertEquals("0.0%", Format.percent(-0.04));
    }

    @Test
    void gainIsRelativeToBefore() {
        assertEquals(10.0, Format.gainPercent(100.0, 110.0), 1e-9);
        assertEquals(-5.0, Format.gainPercent(100.0, 95.0), 1e-9);
        assertEquals(0.0, Format.gainPercent(0.0, 50.0), 1e-9);
    }
}
