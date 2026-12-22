package space.vortexmc.client.speedtest;

import static org.junit.jupiter.api.Assertions.assertEquals;

import org.junit.jupiter.api.Test;

class MeasurementTest {
    private static final double EPS = 1e-9;

    @Test
    void averageIsFramesOverRealTime() {
        long[] frames = {16_000_000L, 16_000_000L, 16_000_000L, 16_000_000L};
        Measurement m = Measurement.of(frames, 4, 2_000_000_000L);
        assertEquals(4, m.frames());
        assertEquals(2.0, m.seconds(), EPS);
        assertEquals(2.0, m.averageFps(), EPS);
    }

    @Test
    void onePercentLowIsTheSlowestPercentAverage() {
        // 200 frames at 10 ms, plus two 100 ms frames: the slowest 1% is 2 frames, mean 100 ms -> 10 FPS.
        long[] frames = new long[202];
        for (int i = 0; i < 200; i++) {
            frames[i] = 10_000_000L;
        }
        frames[200] = 100_000_000L;
        frames[201] = 100_000_000L;
        long window = 200L * 10_000_000L + 200_000_000L;
        Measurement m = Measurement.of(frames, 202, window);
        assertEquals(10.0, m.onePercentLowFps(), EPS);
    }

    @Test
    void onePercentLowUsesAtLeastOneFrameForShortWindows() {
        long[] frames = {10_000_000L, 40_000_000L, 20_000_000L};
        Measurement m = Measurement.of(frames, 3, 70_000_000L);
        assertEquals(25.0, m.onePercentLowFps(), EPS);
    }

    @Test
    void onlyTheFirstCountEntriesAreRead() {
        long[] frames = {10_000_000L, 10_000_000L, 999_999_999L};
        Measurement m = Measurement.of(frames, 2, 20_000_000L);
        assertEquals(2, m.frames());
        assertEquals(100.0, m.averageFps(), EPS);
        assertEquals(100.0, m.onePercentLowFps(), EPS);
    }

    @Test
    void noFramesGivesZero() {
        Measurement m = Measurement.of(new long[4], 0, 4_000_000_000L);
        assertEquals(0, m.frames());
        assertEquals(0.0, m.averageFps(), EPS);
        assertEquals(0.0, m.onePercentLowFps(), EPS);
    }
}
