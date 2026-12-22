package space.vortexmc.client.ui;

import java.time.LocalDate;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.GuiPipeline;
import net.minecraft.network.chat.Component;
import net.minecraft.network.chat.FontDescription;
import net.minecraft.network.chat.Style;
import net.minecraft.resources.Identifier;

/**
 * Drawing helpers for Vortex screens. Everything goes through {@link GuiGraphicsExtractor}, using the
 * rounded sprites, the Nunito fonts and the wallpaper of the day.
 *
 * <p>The colour helpers ({@link #withAlpha}, {@link #mix}) are plain math and do not need the game.
 */
public final class VxDraw {
    public static final String NAMESPACE = "vortexclient";
    public static final int UI_LINE_HEIGHT = 9;

    private VxDraw() {
    }

    // ---- sprites ---------------------------------------------------------------------------------

    /** Filled rounded rectangle, tinted with {@code argb}. */
    public static void panel(GuiGraphicsExtractor g, int x, int y, int w, int h, int argb) {
        if (w > 0 && h > 0) {
            g.blitSprite(GuiPipeline.TEXTURED, Assets.PANEL, x, y, w, h, argb);
        }
    }

    /** One pixel rounded border, tinted with {@code argb}. Sits inside the given box. */
    public static void outline(GuiGraphicsExtractor g, int x, int y, int w, int h, int argb) {
        if (w > 0 && h > 0) {
            g.blitSprite(GuiPipeline.TEXTURED, Assets.PANEL_OUTLINE, x, y, w, h, argb);
        }
    }

    /** Fully rounded capsule, tinted with {@code argb}. Round ends are 8 px when the height is 16 or more. */
    public static void pill(GuiGraphicsExtractor g, int x, int y, int w, int h, int argb) {
        if (w > 0 && h > 0) {
            g.blitSprite(GuiPipeline.TEXTURED, Assets.PILL, x, y, w, h, argb);
        }
    }

    /** The swirl mark, tinted with {@code argb}, stretched to the box. */
    public static void swirl(GuiGraphicsExtractor g, int x, int y, int size, int argb) {
        if (size > 0) {
            g.blitSprite(GuiPipeline.TEXTURED, Assets.SWIRL, x, y, size, size, argb);
        }
    }

    // ---- text ------------------------------------------------------------------------------------

    /** Body text in the ui font. Returns nothing; use {@link #width(String)} to measure. */
    public static void text(GuiGraphicsExtractor g, String text, int x, int y, int argb) {
        g.text(minecraft().font, styled(text, Assets.UI_FONT), x, y, argb, false);
    }

    /** Heading text in the title font. */
    public static void title(GuiGraphicsExtractor g, String text, int x, int y, int argb) {
        g.text(minecraft().font, styled(text, Assets.TITLE_FONT), x, y, argb, false);
    }

    /** Width in pixels of {@code text} in the ui font. */
    public static int width(String text) {
        return minecraft().font.width(styled(text, Assets.UI_FONT));
    }

    /** Width in pixels of {@code text} in the title font. */
    public static int titleWidth(String text) {
        return minecraft().font.width(styled(text, Assets.TITLE_FONT));
    }

    /** Body text in the ui font, centred horizontally on {@code centerX}. */
    public static void centered(GuiGraphicsExtractor g, String text, int centerX, int y, int argb) {
        text(g, text, centerX - width(text) / 2, y, argb);
    }

    /** Heading text in the title font, centred horizontally on {@code centerX}. */
    public static void centeredTitle(GuiGraphicsExtractor g, String text, int centerX, int y, int argb) {
        title(g, text, centerX - titleWidth(text) / 2, y, argb);
    }

    // ---- wallpaper -------------------------------------------------------------------------------

    /** Today's wallpaper, cover-fitted to the screen. See {@link #wallpaper(GuiGraphicsExtractor, VxTheme.Wallpaper, int, int, float, float, float)}. */
    public static void wallpaper(GuiGraphicsExtractor g, int screenW, int screenH, float zoom, float driftX, float driftY) {
        wallpaper(g, VxTheme.forDay(LocalDate.now().toEpochDay()), screenW, screenH, zoom, driftX, driftY);
    }

    /**
     * Draws {@code wallpaper} covering the whole screen. The image is scaled to cover the screen, then zoomed by
     * {@code zoom} (values below 1 are treated as 1). {@code driftX} and {@code driftY} move it within the spare
     * room, from -1 (left/top edge) to 1 (right/bottom edge); values outside that range are clamped. Because the
     * image is never smaller than the screen, no edge or gap is ever shown.
     */
    public static void wallpaper(GuiGraphicsExtractor g, VxTheme.Wallpaper wallpaper, int screenW, int screenH, float zoom, float driftX, float driftY) {
        if (screenW <= 0 || screenH <= 0) {
            return;
        }
        final int srcW = 1600;
        final int srcH = 900;
        double scale = Math.max((double) screenW / srcW, (double) screenH / srcH) * Math.max(1.0F, zoom);
        int drawW = (int) Math.ceil(srcW * scale);
        int drawH = (int) Math.ceil(srcH * scale);
        int spareX = drawW - screenW;
        int spareY = drawH - screenH;
        int x = -spareX / 2 + Math.round(clamp(driftX, -1F, 1F) * (spareX / 2F));
        int y = -spareY / 2 + Math.round(clamp(driftY, -1F, 1F) * (spareY / 2F));
        g.blit(GuiPipeline.TEXTURED, Assets.wallpaper(wallpaper), x, y, 0F, 0F, drawW, drawH, srcW, srcH, srcW, srcH);
    }

    // ---- colour math -----------------------------------------------------------------------------

    /** Replaces the alpha of {@code argb} with {@code alpha} (0 to 1). */
    public static int withAlpha(int argb, float alpha) {
        int a = Math.round(clamp(alpha, 0F, 1F) * 255F);
        return (a << 24) | (argb & 0x00FFFFFF);
    }

    /** Multiplies the alpha of {@code argb} by {@code factor} (0 to 1), keeping its colour. */
    public static int scaleAlpha(int argb, float factor) {
        int a = Math.round(clamp(factor, 0F, 1F) * (argb >>> 24));
        return (a << 24) | (argb & 0x00FFFFFF);
    }

    /** Linear blend of two ARGB colours channel by channel. {@code t} = 0 gives {@code a}, 1 gives {@code b}. */
    public static int mix(int a, int b, float t) {
        float k = clamp(t, 0F, 1F);
        int alpha = channel(a >>> 24, b >>> 24, k);
        int red = channel((a >> 16) & 0xFF, (b >> 16) & 0xFF, k);
        int green = channel((a >> 8) & 0xFF, (b >> 8) & 0xFF, k);
        int blue = channel(a & 0xFF, b & 0xFF, k);
        return (alpha << 24) | (red << 16) | (green << 8) | blue;
    }

    /** Smooth ease-in-out curve for a 0 to 1 progress value. */
    public static float smoothstep(float t) {
        float k = clamp(t, 0F, 1F);
        return k * k * (3F - 2F * k);
    }

    static float clamp(float v, float lo, float hi) {
        return Math.max(lo, Math.min(hi, v));
    }

    private static int channel(int from, int to, float t) {
        return Math.round(from + (to - from) * t);
    }

    // ---- internals -------------------------------------------------------------------------------

    private static Minecraft minecraft() {
        return Minecraft.getInstance();
    }

    private static Component styled(String text, Identifier font) {
        return Component.literal(text).withStyle(Style.EMPTY.withFont(new FontDescription.Resource(font)));
    }

    /** Identifiers are created on first use so the pure helpers above never touch the game. */
    static final class Assets {
        static final Identifier PANEL = Identifier.fromNamespaceAndPath(NAMESPACE, "panel");
        static final Identifier PANEL_OUTLINE = Identifier.fromNamespaceAndPath(NAMESPACE, "panel_outline");
        static final Identifier PILL = Identifier.fromNamespaceAndPath(NAMESPACE, "pill");
        static final Identifier SWIRL = Identifier.fromNamespaceAndPath(NAMESPACE, "swirl");
        static final Identifier UI_FONT = Identifier.fromNamespaceAndPath(NAMESPACE, "ui");
        static final Identifier TITLE_FONT = Identifier.fromNamespaceAndPath(NAMESPACE, "title");

        private Assets() {
        }

        static Identifier wallpaper(VxTheme.Wallpaper wallpaper) {
            return Identifier.fromNamespaceAndPath(NAMESPACE, "textures/gui/wallpaper/" + wallpaper.fileName() + ".png");
        }
    }
}
