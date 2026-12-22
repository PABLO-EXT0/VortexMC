package space.vortexmc.client.hud;

import java.time.LocalDate;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import space.vortexmc.client.ui.VxDraw;
import space.vortexmc.client.ui.VxTheme;

/** Shared drawing for HUD parts: the translucent deep panel and the day's accent. */
public final class HudStyle {
    /** How often the accent is recomputed, so drawing does not create a date object every frame. */
    private static final long ACCENT_CHECK_MILLIS = 1000L;

    private static long lastCheck;
    private static long lastDay = Long.MIN_VALUE;
    private static int accent = VxTheme.forDay(0L).accent();

    private HudStyle() {
    }

    /** The accent of today's wallpaper. */
    public static int accent() {
        long now = System.currentTimeMillis();
        if (now - lastCheck >= ACCENT_CHECK_MILLIS) {
            lastCheck = now;
            long day = LocalDate.now().toEpochDay();
            if (day != lastDay) {
                lastDay = day;
                accent = VxTheme.forDay(day).accent();
            }
        }
        return accent;
    }

    /** Ink colour for text on {@link #accent()}. */
    public static int accentInk() {
        return VxTheme.accentInk(accent());
    }

    /** The translucent deep panel with its hairline edge, at (x, y) with the given size. */
    public static void panel(GuiGraphicsExtractor g, int x, int y, int w, int h, float opacity) {
        VxDraw.panel(g, x, y, w, h, VxDraw.scaleAlpha(VxDraw.withAlpha(VxTheme.DEEP, 0.72F), opacity));
        VxDraw.outline(g, x, y, w, h, VxDraw.scaleAlpha(VxDraw.withAlpha(VxTheme.INK, 0.10F), opacity));
    }

    /** Y of a line of ui-font text, centred in a box of the given height. */
    public static int textY(int boxHeight) {
        return (boxHeight - HudMetrics.LINE_HEIGHT) / 2 + 1;
    }
}
