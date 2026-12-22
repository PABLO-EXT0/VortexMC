package space.vortexmc.client.hud;

import net.minecraft.client.gui.GuiGraphicsExtractor;
import space.vortexmc.client.ui.VxDraw;
import space.vortexmc.client.ui.VxTheme;

/** Shared drawing for HUD parts: the translucent deep panel and the day's accent. */
public final class HudStyle {
    private HudStyle() {
    }

    /** The accent of today's wallpaper. */
    public static int accent() {
        return VxTheme.today().accent();
    }

    /** Ink colour for text on {@link #accent()}. */
    public static int accentInk() {
        return VxTheme.today().accentInk();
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
