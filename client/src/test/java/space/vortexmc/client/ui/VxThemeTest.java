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
}
