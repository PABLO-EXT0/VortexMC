package space.vortexmc.client.speedtest;

import java.util.Locale;

/**
 * Number formatting for the speed test's results. Every figure is cut down, never rounded up, so the screen can
 * never show a faster result than was measured. Pure, no game classes.
 */
final class Format {
    private static final double EPSILON = 1e-9;

    private Format() {
    }

    /** FPS to one decimal, rounded down (10.7 shows as 10.7, 10.69 as 10.6). */
    static String fps(double value) {
        return String.format(Locale.ROOT, "%.1f", floorTenths(value));
    }

    /** Signed percent to one decimal, cut towards zero: +5.09 shows as +5.0%, -12.76 as -12.7%. */
    static String percent(double value) {
        double cut = value >= 0 ? floorTenths(value) : -floorTenths(-value);
        if (cut == 0.0) {
            cut = 0.0;
        }
        return (cut > 0 ? "+" : "") + String.format(Locale.ROOT, "%.1f", cut) + "%";
    }

    /** Relative gain of {@code after} over {@code before}, in percent. Zero when {@code before} is not positive. */
    static double gainPercent(double before, double after) {
        return before <= 0.0 ? 0.0 : (after - before) / before * 100.0;
    }

    private static double floorTenths(double value) {
        return Math.floor(value * 10.0 + EPSILON) / 10.0;
    }
}
