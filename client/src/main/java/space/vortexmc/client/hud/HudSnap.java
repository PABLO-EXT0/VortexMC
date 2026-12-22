package space.vortexmc.client.hud;

import java.util.ArrayList;
import java.util.List;
import space.vortexmc.client.hud.HudPlacement.Box;

/**
 * Snapping for the HUD editor. A dragged box snaps an edge or its centre to the screen edges (held a small margin
 * in), the screen centre lines, or the edges and centres of the other elements, within {@link HudMetrics#SNAP_PX}.
 * Pure math, no game classes.
 */
public final class HudSnap {
    private HudSnap() {
    }

    /** A guide line to draw while snapped. {@code vertical} lines sit at x = position, horizontal ones at y = position. */
    public record Guide(boolean vertical, int position, int from, int to) {
    }

    /** The snapped top-left corner and the guide lines to draw. */
    public record Result(int x, int y, List<Guide> guides) {
    }

    /**
     * Snaps {@code moving} against {@code others}. With {@code enabled} false the position is only clamped on
     * screen and no guides are returned (the editor passes false while Shift is held).
     */
    public static Result snap(Box moving, List<Box> others, int screenW, int screenH, boolean enabled) {
        if (!enabled) {
            Box c = HudPlacement.clamp(moving, screenW, screenH);
            return new Result(c.x(), c.y(), List.of());
        }
        AxisHit hitX = bestHit(moving.x(), moving.width(), screenW, others, true);
        AxisHit hitY = bestHit(moving.y(), moving.height(), screenH, others, false);
        int snappedX = moving.x() + (hitX == null ? 0 : hitX.delta());
        int snappedY = moving.y() + (hitY == null ? 0 : hitY.delta());
        Box box = HudPlacement.clamp(new Box(snappedX, snappedY, moving.width(), moving.height()), screenW, screenH);

        List<Guide> guides = new ArrayList<>();
        // A screen line runs the whole height or width of the screen; a line to another part spans both parts.
        if (hitX != null) {
            int from = box.y();
            int to = box.bottom();
            if (hitX.other() != null) {
                from = Math.min(from, hitX.other().y());
                to = Math.max(to, hitX.other().bottom());
            } else {
                from = 0;
                to = screenH;
            }
            guides.add(new Guide(true, hitX.value(), from, to));
        }
        if (hitY != null) {
            int from = box.x();
            int to = box.right();
            if (hitY.other() != null) {
                from = Math.min(from, hitY.other().x());
                to = Math.max(to, hitY.other().right());
            } else {
                from = 0;
                to = screenW;
            }
            guides.add(new Guide(false, hitY.value(), from, to));
        }
        return new Result(box.x(), box.y(), List.copyOf(guides));
    }

    /** One axis match: move by {@code delta} so the edge lands on {@code value}; {@code other} is null for a screen line. */
    private record AxisHit(int delta, int value, Box other) {
    }

    private static AxisHit bestHit(int start, int size, int screen, List<Box> others, boolean horizontal) {
        AxisHit best = null;
        int[] edges = {start, start + size / 2, start + size};
        for (int i = 0; i < edges.length; i++) {
            int edge = edges[i];
            int screenTarget = i == 0 ? HudMetrics.EDGE_MARGIN_PX : i == 2 ? screen - HudMetrics.EDGE_MARGIN_PX : screen / 2;
            best = consider(best, edge, screenTarget, null);
            for (Box other : others) {
                int os = horizontal ? other.x() : other.y();
                int ow = horizontal ? other.width() : other.height();
                best = consider(best, edge, os, other);
                best = consider(best, edge, os + ow / 2, other);
                best = consider(best, edge, os + ow, other);
            }
        }
        return best;
    }

    private static AxisHit consider(AxisHit best, int edge, int target, Box other) {
        int delta = target - edge;
        if (Math.abs(delta) > HudMetrics.SNAP_PX) {
            return best;
        }
        if (best == null || Math.abs(delta) < Math.abs(best.delta())) {
            return new AxisHit(delta, target, other);
        }
        return best;
    }
}
