package space.vortexmc.client.hud;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.List;
import org.junit.jupiter.api.Test;
import space.vortexmc.client.hud.HudPlacement.Box;

class HudSnapTest {
    private static final int W = 320;
    private static final int H = 240;

    @Test
    void snapsLeftEdgeToScreenMargin() {
        HudSnap.Result r = HudSnap.snap(new Box(2, 100, 50, 15), List.of(), W, H, true);
        assertEquals(HudMetrics.EDGE_MARGIN_PX, r.x());
        assertEquals(100, r.y());
        assertEquals(1, r.guides().size());
        assertTrue(r.guides().get(0).vertical());
    }

    @Test
    void snapsRightEdgeToScreenMargin() {
        HudSnap.Result r = HudSnap.snap(new Box(W - 50 - 2, 100, 50, 15), List.of(), W, H, true);
        assertEquals(W - 50 - HudMetrics.EDGE_MARGIN_PX, r.x());
    }

    @Test
    void snapsCentreToScreenCentreLine() {
        HudSnap.Result r = HudSnap.snap(new Box(137, 100, 50, 15), List.of(), W, H, true);
        assertEquals(135, r.x());
        assertEquals(160, r.x() + 25);
    }

    @Test
    void noSnapOutsideTheThreshold() {
        HudSnap.Result r = HudSnap.snap(new Box(30, 60, 50, 15), List.of(), W, H, true);
        assertEquals(30, r.x());
        assertEquals(60, r.y());
        assertTrue(r.guides().isEmpty());
    }

    @Test
    void snapsToAnotherElementsEdge() {
        Box other = new Box(100, 0, 40, 15);
        HudSnap.Result r = HudSnap.snap(new Box(103, 60, 50, 15), List.of(other), W, H, true);
        assertEquals(100, r.x());
        assertEquals(1, r.guides().size());
        HudSnap.Guide g = r.guides().get(0);
        assertTrue(g.vertical());
        assertEquals(100, g.position());
    }

    @Test
    void snapsVerticallyAndReportsAHorizontalGuide() {
        Box other = new Box(0, 50, 40, 15);
        HudSnap.Result r = HudSnap.snap(new Box(200, 47, 50, 15), List.of(other), W, H, true);
        assertEquals(50, r.y());
        HudSnap.Guide g = r.guides().get(0);
        assertFalse(g.vertical());
        assertEquals(50, g.position());
    }

    @Test
    void screenCentreGuideRunsTheWholeHeight() {
        HudSnap.Result r = HudSnap.snap(new Box(W / 2 - 24 + 3, 60, 50, 15), List.of(), W, H, true);
        assertEquals(1, r.guides().size());
        HudSnap.Guide g = r.guides().get(0);
        assertTrue(g.vertical());
        assertEquals(W / 2, g.position());
        assertEquals(0, g.from());
        assertEquals(H, g.to());
    }

    @Test
    void disabledSnappingOnlyClamps() {
        HudSnap.Result r = HudSnap.snap(new Box(2, 300, 50, 15), List.of(), W, H, false);
        assertEquals(2, r.x());
        assertEquals(H - 15, r.y());
        assertTrue(r.guides().isEmpty());
    }

    @Test
    void resultIsAlwaysOnScreen() {
        HudSnap.Result r = HudSnap.snap(new Box(-30, 260, 50, 15), List.of(), W, H, true);
        assertTrue(r.x() >= 0 && r.x() + 50 <= W);
        assertTrue(r.y() >= 0 && r.y() + 15 <= H);
    }
}
