package space.vortexmc.client.speedtest;

/**
 * Records frame durations into a preallocated primitive buffer, so the hot frame path never allocates.
 * Times are whatever monotonic clock the caller uses (System.nanoTime in the game).
 */
public final class FrameRecorder {
    private final long[] durations;
    private int count;
    private long startNanos;
    private long lastNanos;
    private boolean active;

    public FrameRecorder(int capacity) {
        if (capacity <= 0) {
            throw new IllegalArgumentException("capacity must be positive");
        }
        this.durations = new long[capacity];
    }

    /** Starts a window at {@code nowNanos}, discarding earlier frames. */
    public void begin(long nowNanos) {
        count = 0;
        startNanos = nowNanos;
        lastNanos = nowNanos;
        active = true;
    }

    /** Records a frame boundary. Frames beyond the buffer capacity are dropped (the window still runs). */
    public void frame(long nowNanos) {
        if (!active) {
            return;
        }
        long duration = nowNanos - lastNanos;
        lastNanos = nowNanos;
        if (count < durations.length) {
            durations[count] = duration;
            count++;
        }
    }

    /** Ends the window at {@code nowNanos} and returns what was measured. */
    public Measurement end(long nowNanos) {
        active = false;
        return Measurement.of(durations, count, nowNanos - startNanos);
    }

    public boolean isActive() {
        return active;
    }

    public int count() {
        return count;
    }
}
