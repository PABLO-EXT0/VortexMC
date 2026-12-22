package space.vortexmc.client.ui;

import java.time.LocalDate;
import java.util.function.LongSupplier;

/** Today's scenery and the fixed colour tokens of the Vortex look. Pure Java, no game classes. */
public final class VxTheme {
    // Colour tokens from the launcher.
    public static final int DEEP = 0xFF17101C;
    public static final int BASE = 0xFF211827;
    public static final int LIFT = 0xFF2E2235;
    public static final int INK = 0xFFFDF6EE;
    public static final int MUTED = 0xFFC0ADBD;
    public static final int SUCCESS = 0xFF6FDC9A;
    public static final int WARN = 0xFFFFC65C;
    public static final int ERROR = 0xFFFF8F85;

    /** Near black, used as text on light accents. */
    public static final int INK_DARK = 0xFF120D17;
    /** White, used as text on dark accents. */
    public static final int INK_LIGHT = 0xFFFFFFFF;

    private static final double LIGHT_ACCENT_LUMINANCE = 0.32;
    private static final long TODAY_RECHECK_MILLIS = 60_000L;

    private static final TodayCache TODAY = new TodayCache(
        System::currentTimeMillis, () -> LocalDate.now().toEpochDay());

    private VxTheme() {
    }

    /**
     * The wallpaper of today, cached. The date is rechecked at most once a minute, so this is cheap enough to call
     * every frame.
     */
    public static Wallpaper today() {
        return TODAY.get();
    }

    /** Caches the day's wallpaper and rechecks the date at most once per {@link #TODAY_RECHECK_MILLIS}. */
    static final class TodayCache {
        private final LongSupplier clockMillis;
        private final LongSupplier epochDay;
        private long lastCheckMillis;
        private long cachedDay;
        private Wallpaper cached;

        /**
         * @param clockMillis wall clock in milliseconds
         * @param epochDay    today's date as {@code LocalDate.toEpochDay()}
         */
        TodayCache(LongSupplier clockMillis, LongSupplier epochDay) {
            this.clockMillis = clockMillis;
            this.epochDay = epochDay;
        }

        synchronized Wallpaper get() {
            long now = clockMillis.getAsLong();
            if (cached == null || now - lastCheckMillis >= TODAY_RECHECK_MILLIS) {
                lastCheckMillis = now;
                long day = epochDay.getAsLong();
                if (cached == null || day != cachedDay) {
                    cachedDay = day;
                    cached = forDay(day);
                }
            }
            return cached;
        }
    }

    /** The wallpaper of the day with its accent colour. */
    public enum Wallpaper {
        WINDMILL_DUSK("windmill-dusk", 0xFFFFB85C),
        LAKESIDE("lakeside", 0xFF6FB5FF),
        AURORA("aurora", 0xFF5CF2B0),
        TROPICAL_COVE("tropical-cove", 0xFF3FD8C4);

        private final String fileName;
        private final int accent;

        Wallpaper(String fileName, int accent) {
            this.fileName = fileName;
            this.accent = accent;
        }

        /** Name of the wallpaper file under textures/gui/wallpaper, without extension. */
        public String fileName() {
            return fileName;
        }

        /** Opaque ARGB accent colour taken from this wallpaper. */
        public int accent() {
            return accent;
        }

        /** Text colour to put on this wallpaper's accent: near black on a light accent, white on a dark one. */
        public int accentInk() {
            return VxTheme.accentInk(accent);
        }
    }

    /** The wallpaper for a local date given as {@code LocalDate.toEpochDay()}. Cycles every four days. */
    public static Wallpaper forDay(long epochDay) {
        return Wallpaper.values()[(int) Math.floorMod(epochDay, (long) Wallpaper.values().length)];
    }

    /** Ink colour for text on {@code accent}. */
    public static int accentInk(int accent) {
        return relativeLuminance(accent) > LIGHT_ACCENT_LUMINANCE ? INK_DARK : INK_LIGHT;
    }

    /** WCAG relative luminance of the RGB part of an ARGB colour, from 0 to 1. */
    public static double relativeLuminance(int argb) {
        double r = linear((argb >> 16) & 0xFF);
        double g = linear((argb >> 8) & 0xFF);
        double b = linear(argb & 0xFF);
        return 0.2126 * r + 0.7152 * g + 0.0722 * b;
    }

    private static double linear(int channel) {
        double c = channel / 255.0;
        return c <= 0.03928 ? c / 12.92 : Math.pow((c + 0.055) / 1.055, 2.4);
    }
}
