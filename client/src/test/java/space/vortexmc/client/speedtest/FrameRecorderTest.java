package space.vortexmc.client.speedtest;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import org.junit.jupiter.api.Test;

class FrameRecorderTest {
    @Test
    void windowMeasuresFramesBetweenBeginAndEnd() {
        FrameRecorder recorder = new FrameRecorder(16);
        recorder.frame(5); // ignored: no window open
        assertEquals(0, recorder.count());
        recorder.begin(1_000_000_000L);
        recorder.frame(1_100_000_000L);
        recorder.frame(1_200_000_000L);
        recorder.frame(1_300_000_000L);
        assertTrue(recorder.isActive());
        assertEquals(3, recorder.count());
        Measurement m = recorder.end(1_300_000_000L);
        assertFalse(recorder.isActive());
        assertEquals(3, m.frames());
        assertEquals(10.0, m.averageFps(), 1e-9);
    }

    @Test
    void beginDiscardsEarlierFrames() {
        FrameRecorder recorder = new FrameRecorder(4);
        recorder.begin(0L);
        recorder.frame(10L);
        recorder.begin(100L);
        assertEquals(0, recorder.count());
        recorder.frame(110L);
        assertEquals(1, recorder.count());
    }

    @Test
    void capacityBoundsTheBufferWithoutFailing() {
        FrameRecorder recorder = new FrameRecorder(2);
        recorder.begin(0L);
        recorder.frame(1L);
        recorder.frame(2L);
        recorder.frame(3L);
        assertEquals(2, recorder.count());
    }
}
