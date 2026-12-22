package space.vortexmc.client.speedtest;

import java.util.Arrays;

/**
 * One measured sweep: how many frames were drawn in a wall-clock window and what frame rate that gives.
 *
 * <p>Average FPS is frames divided by the window's real time. The 1% low is the FPS of the average frame time
 * of the slowest 1% of frames (at least one frame). Pure arithmetic, no game classes.
 */
public record Measurement(int frames, double seconds, double averageFps, double onePercentLowFps) {

    /**
     * Builds a measurement from per-frame durations.
     *
     * @param frameNanos  frame durations in nanoseconds; only the first {@code count} entries are read
     * @param count       number of valid durations
     * @param windowNanos real time the window covered, in nanoseconds
     */
    public static Measurement of(long[] frameNanos, int count, long windowNanos) {
        if (count <= 0 || windowNanos <= 0L) {
            return new Measurement(Math.max(count, 0), Math.max(windowNanos, 0L) / 1e9, 0.0, 0.0);
        }
        double seconds = windowNanos / 1e9;
        double average = count / seconds;

        long[] sorted = Arrays.copyOf(frameNanos, count);
        Arrays.sort(sorted);
        int slowCount = Math.max(1, count / 100);
        double slowSum = 0.0;
        for (int i = count - slowCount; i < count; i++) {
            slowSum += Math.max(1L, sorted[i]);
        }
        double slowMeanNanos = slowSum / slowCount;
        double onePercentLow = 1e9 / slowMeanNanos;
        return new Measurement(count, seconds, average, onePercentLow);
    }
}
