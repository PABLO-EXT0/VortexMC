package space.vortexmc.client.hud;

import static org.junit.jupiter.api.Assertions.assertEquals;

import org.junit.jupiter.api.Test;
import space.vortexmc.client.config.HorizontalAnchor;
import space.vortexmc.client.config.HudElementSettings;
import space.vortexmc.client.config.VerticalAnchor;
import space.vortexmc.client.hud.HudPlacement.Box;

class HudPlacementTest {
    private static HudElementSettings at(HorizontalAnchor ax, VerticalAnchor ay, int ox, int oy) {
        return new HudElementSettings(true, ax, ay, ox, oy, 1F);
    }

    @Test
    void leftTopOffsetsMoveInward() {
        Box b = HudPlacement.resolve(at(HorizontalAnchor.LEFT, VerticalAnchor.TOP, 4, 7), 320, 240, 50, 15);
        assertEquals(new Box(4, 7, 50, 15), b);
    }

    @Test
    void rightBottomOffsetsMoveInward() {
        Box b = HudPlacement.resolve(at(HorizontalAnchor.RIGHT, VerticalAnchor.BOTTOM, 4, 4), 320, 240, 50, 15);
        assertEquals(new Box(266, 221, 50, 15), b);
    }

    @Test
    void centreAnchorsCentreOnScreen() {
        Box b = HudPlacement.resolve(at(HorizontalAnchor.CENTER, VerticalAnchor.MIDDLE, 0, 0), 320, 240, 50, 16);
        assertEquals(new Box(135, 112, 50, 16), b);
    }

    @Test
    void cornerStaysInCornerWhenTheWindowResizes() {
        HudElementSettings s = at(HorizontalAnchor.RIGHT, VerticalAnchor.BOTTOM, 4, 4);
        Box small = HudPlacement.resolve(s, 320, 240, 66, 86);
        Box big = HudPlacement.resolve(s, 1920, 1080, 66, 86);
        assertEquals(320 - 4, small.right());
        assertEquals(240 - 4, small.bottom());
        assertEquals(1920 - 4, big.right());
        assertEquals(1080 - 4, big.bottom());
    }

    @Test
    void boxesAreClampedFullyOnScreen() {
        Box b = HudPlacement.resolve(at(HorizontalAnchor.LEFT, VerticalAnchor.TOP, 900, -50), 320, 240, 50, 15);
        assertEquals(new Box(270, 0, 50, 15), b);
    }

    @Test
    void anElementLargerThanTheScreenIsPinnedToTopLeft() {
        Box b = HudPlacement.clamp(new Box(30, 30, 400, 300), 320, 240);
        assertEquals(new Box(0, 0, 400, 300), b);
    }

    @Test
    void anchorIsChosenByScreenThird() {
        assertEquals(HorizontalAnchor.LEFT, HudPlacement.horizontalAnchorFor(105, 320));
        assertEquals(HorizontalAnchor.CENTER, HudPlacement.horizontalAnchorFor(107, 320));
        assertEquals(HorizontalAnchor.CENTER, HudPlacement.horizontalAnchorFor(212, 320));
        assertEquals(HorizontalAnchor.CENTER, HudPlacement.horizontalAnchorFor(213, 320));
        assertEquals(HorizontalAnchor.RIGHT, HudPlacement.horizontalAnchorFor(214, 320));
        assertEquals(VerticalAnchor.TOP, HudPlacement.verticalAnchorFor(79, 240));
        assertEquals(VerticalAnchor.MIDDLE, HudPlacement.verticalAnchorFor(80, 240));
        assertEquals(VerticalAnchor.BOTTOM, HudPlacement.verticalAnchorFor(160, 240));
    }

    @Test
    void placeThenResolveGivesTheSameBox() {
        int[][] cases = {{10, 10}, {140, 100}, {300, 230}, {-20, -5}, {250, 40}};
        for (int[] c : cases) {
            HudElementSettings s = new HudElementSettings();
            Box dropped = new Box(c[0], c[1], 66, 86);
            HudPlacement.place(s, dropped, 320, 240);
            assertEquals(HudPlacement.clamp(dropped, 320, 240), HudPlacement.resolve(s, 320, 240, 66, 86));
        }
    }

    @Test
    void placeThenResolveSurvivesAResize() {
        HudElementSettings s = new HudElementSettings();
        HudPlacement.place(s, new Box(250, 150, 66, 86), 320, 240);
        Box big = HudPlacement.resolve(s, 1280, 720, 66, 86);
        assertEquals(HorizontalAnchor.RIGHT, s.anchorX);
        assertEquals(VerticalAnchor.BOTTOM, s.anchorY);
        assertEquals(1280 - 4, big.right());
        assertEquals(720 - 4, big.bottom());
    }

    @Test
    void scaleStepsInTenthsWithinLimits() {
        assertEquals(1.1F, HudPlacement.stepScale(1F, 1), 1e-6F);
        assertEquals(0.9F, HudPlacement.stepScale(1F, -1), 1e-6F);
        assertEquals(2.0F, HudPlacement.stepScale(1.95F, 1), 1e-6F);
        assertEquals(0.5F, HudPlacement.stepScale(0.5F, -3), 1e-6F);
        assertEquals(1.3F, HudPlacement.stepScale(1.2F, 1), 1e-6F);
    }

    @Test
    void scaledSizeNeverBelowOne() {
        assertEquals(15, HudPlacement.scaled(15, 1F));
        assertEquals(30, HudPlacement.scaled(15, 2F));
        assertEquals(1, HudPlacement.scaled(1, 0.5F));
    }
}
