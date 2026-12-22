package space.vortexmc.client.ui;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.time.LocalDate;
import org.junit.jupiter.api.Test;

class VxThemeTest {
    @Test
    void wallpapersCycleByEpochDayModFour() {
        long day = LocalDate.of(2026, 12, 22).toEpochDay();
        assertEquals(VxTheme.forDay(day), VxTheme.forDay(day + 4));
        assertEquals(VxTheme.forDay(day), VxTheme.forDay(day - 8));
        assertEquals(VxTheme.Wallpaper.WINDMILL_DUSK, VxTheme.forDay(0));
        assertEquals(VxTheme.Wallpaper.LAKESIDE, VxTheme.forDay(1));
        assertEquals(VxTheme.Wallpaper.AURORA, VxTheme.forDay(2));
        assertEquals(VxTheme.Wallpaper.TROPICAL_COVE, VxTheme.forDay(3));
    }

    @Test
    void negativeDaysStillMapToAWallpaper() {
        assertEquals(VxTheme.Wallpaper.TROPICAL_COVE, VxTheme.forDay(-1));
        assertEquals(VxTheme.Wallpaper.AURORA, VxTheme.forDay(-2));
        assertEquals(VxTheme.Wallpaper.LAKESIDE, VxTheme.forDay(-3));
        assertEquals(VxTheme.Wallpaper.WINDMILL_DUSK, VxTheme.forDay(-4));
    }

    @Test
    void eachDayHasOpaqueAccentAndFileName() {
        for (VxTheme.Wallpaper wallpaper : VxTheme.Wallpaper.values()) {
            assertEquals(0xFF, wallpaper.accent() >>> 24, wallpaper + " accent must be opaque");
            assertTrue(wallpaper.fileName().matches("[a-z-]+"), wallpaper.fileName());
        }
    }

    @Test
    void accentInkContrastsWithAccent() {
        assertEquals(VxTheme.INK_DARK, VxTheme.accentInk(0xFFFFFFFF), "near black on white");
        assertEquals(VxTheme.INK_DARK, VxTheme.accentInk(0xFFFFB85C), "near black on a light amber");
        assertEquals(VxTheme.INK_LIGHT, VxTheme.accentInk(0xFF000000), "white on black");
        assertEquals(VxTheme.INK_LIGHT, VxTheme.accentInk(0xFF1F3A8A), "white on a dark blue");
        for (VxTheme.Wallpaper wallpaper : VxTheme.Wallpaper.values()) {
            assertEquals(VxTheme.accentInk(wallpaper.accent()), wallpaper.accentInk());
        }
    }

    @Test
    void luminanceOrdersLightAboveDark() {
        assertEquals(1.0, VxTheme.relativeLuminance(0xFFFFFFFF), 1e-9);
        assertEquals(0.0, VxTheme.relativeLuminance(0xFF000000), 1e-9);
        assertTrue(VxTheme.relativeLuminance(0xFF6FB5FF) > VxTheme.relativeLuminance(0xFF1F3A8A));
    }

    @Test
    void todayRechecksTheDateAtMostOncePerMinute() {
        long[] clock = {0L};
        long[] day = {100L};
        VxTheme.TodayCache cache = new VxTheme.TodayCache(() -> clock[0], () -> day[0]);
        assertEquals(VxTheme.forDay(100), cache.get());
        day[0] = 101;
        clock[0] = 59_999L;
        assertEquals(VxTheme.forDay(100), cache.get(), "not rechecked within a minute");
        clock[0] = 60_000L;
        assertEquals(VxTheme.forDay(101), cache.get(), "rechecked after a minute");
    }

    @Test
    void todayDoesNotReadTheDateOnEveryCall() {
        int[] reads = {0};
        long[] clock = {0L};
        VxTheme.TodayCache cache = new VxTheme.TodayCache(() -> clock[0], () -> {
            reads[0]++;
            return 7L;
        });
        for (int i = 0; i < 1000; i++) {
            cache.get();
        }
        assertEquals(1, reads[0]);
        clock[0] = 60_000L;
        cache.get();
        assertEquals(2, reads[0]);
    }
}
