package space.vortexmc.client.speedtest;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import org.junit.jupiter.api.Test;

class SpeedTestConstantsTest {
    @Test
    void settleWaitsAtLeastOneSecondAndGivesUpAtFifteen() {
        assertEquals(1_000_000_000L, SpeedTestSession.SETTLE_MIN_NANOS);
        assertEquals(1_000_000_000L, SpeedTestSession.SETTLE_QUIET_NANOS);
        assertEquals(15_000_000_000L, SpeedTestSession.SETTLE_MAX_NANOS);
        assertTrue(SpeedTestSession.SETTLE_MIN_NANOS <= SpeedTestSession.SETTLE_MAX_NANOS);
    }

    @Test
    void frameBufferHoldsVeryFastSweeps() {
        assertEquals(32_768, SpeedTestSession.FRAME_CAPACITY);
    }
}
