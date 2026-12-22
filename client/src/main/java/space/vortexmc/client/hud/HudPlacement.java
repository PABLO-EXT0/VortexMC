package space.vortexmc.client.hud;

import space.vortexmc.client.config.HorizontalAnchor;
import space.vortexmc.client.config.HudElementSettings;
import space.vortexmc.client.config.VerticalAnchor;

/**
 * Turns stored placement (anchor + offset + scale) into a screen box, keeps boxes fully on screen, and goes back
 * from a dropped box to an anchor and offset. Offsets always move inward from the anchored edge, so a positive
 * offset is a margin for every anchor. Pure math, no game classes.
 */
public final class HudPlacement {
    private HudPlacement() {
    }

    /** A rectangle in GUI pixels. */
    public record Box(int x, int y, int width, int height) {
        public int right() {
            return x + width;
        }

        public int bottom() {
            return y + height;
        }

        public boolean contains(double px, double py) {
            return px >= x && px < right() && py >= y && py < bottom();
        }
    }

    /** Size of {@code size} pixels at {@code scale}, never below 1. */
    public static int scaled(int size, float scale) {
        return Math.max(1, Math.round(size * scale));
    }

    /**
     * Where an element with the given settings sits on a screen of {@code screenW} by {@code screenH}, already
     * clamped fully on screen.
     */
    public static Box resolve(HudElementSettings settings, int screenW, int screenH, int width, int height) {
        int x = switch (settings.anchorX) {
            case LEFT -> settings.offsetX;
            case CENTER -> (screenW - width) / 2 + settings.offsetX;
            case RIGHT -> screenW - width - settings.offsetX;
        };
        int y = switch (settings.anchorY) {
            case TOP -> settings.offsetY;
            case MIDDLE -> (screenH - height) / 2 + settings.offsetY;
            case BOTTOM -> screenH - height - settings.offsetY;
        };
        return clamp(new Box(x, y, width, height), screenW, screenH);
    }

    /** Moves the box the least distance needed to lie fully on screen. A box larger than the screen is pinned to the top-left. */
    public static Box clamp(Box box, int screenW, int screenH) {
        return new Box(clampAxis(box.x(), box.width(), screenW), clampAxis(box.y(), box.height(), screenH), box.width(), box.height());
    }

    /**
     * Stores the box as anchor and offset in {@code settings}. The anchor is the screen third the box centre is in,
     * so the element keeps its corner or edge when the window is resized. The box is clamped on screen first.
     */
    public static void place(HudElementSettings settings, Box box, int screenW, int screenH) {
        Box c = clamp(box, screenW, screenH);
        HorizontalAnchor ax = horizontalAnchorFor(c.x() + c.width() / 2, screenW);
        VerticalAnchor ay = verticalAnchorFor(c.y() + c.height() / 2, screenH);
        settings.anchorX = ax;
        settings.anchorY = ay;
        settings.offsetX = switch (ax) {
            case LEFT -> c.x();
            case CENTER -> c.x() - (screenW - c.width()) / 2;
            case RIGHT -> screenW - c.width() - c.x();
        };
        settings.offsetY = switch (ay) {
            case TOP -> c.y();
            case MIDDLE -> c.y() - (screenH - c.height()) / 2;
            case BOTTOM -> screenH - c.height() - c.y();
        };
    }

    /** The anchor for a centre point: the left, middle or right third of the screen. */
    public static HorizontalAnchor horizontalAnchorFor(int centerX, int screenW) {
        if (screenW <= 0) {
            return HorizontalAnchor.LEFT;
        }
        int third = clampInt(centerX * 3 / screenW, 0, 2);
        return switch (third) {
            case 0 -> HorizontalAnchor.LEFT;
            case 1 -> HorizontalAnchor.CENTER;
            default -> HorizontalAnchor.RIGHT;
        };
    }

    /** The anchor for a centre point: the top, middle or bottom third of the screen. */
    public static VerticalAnchor verticalAnchorFor(int centerY, int screenH) {
        if (screenH <= 0) {
            return VerticalAnchor.TOP;
        }
        int third = clampInt(centerY * 3 / screenH, 0, 2);
        return switch (third) {
            case 0 -> VerticalAnchor.TOP;
            case 1 -> VerticalAnchor.MIDDLE;
            default -> VerticalAnchor.BOTTOM;
        };
    }

    /** Changes a scale by whole steps of 0.1 and keeps it between the editor limits. */
    public static float stepScale(float current, int steps) {
        int tenths = Math.round(current * 10F) + steps;
        tenths = clampInt(tenths, Math.round(HudMetrics.EDIT_MIN_SCALE * 10F), Math.round(HudMetrics.EDIT_MAX_SCALE * 10F));
        return tenths / 10F;
    }

    private static int clampAxis(int pos, int size, int screen) {
        int max = screen - size;
        if (max < 0) {
            return 0;
        }
        return Math.max(0, Math.min(max, pos));
    }

    private static int clampInt(int value, int lo, int hi) {
        return Math.max(lo, Math.min(hi, value));
    }
}
